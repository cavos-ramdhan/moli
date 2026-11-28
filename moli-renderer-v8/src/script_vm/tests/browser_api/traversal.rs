use super::*;

fn browser_owned_history_seed(url: &str) -> moli_page_types::NavigationHistoryEntrySeed {
    use moli_session_history::{
        JointSessionHistory, SessionHistoryContextId, SessionHistoryEntry, SessionHistoryPosition,
    };

    let mut seed = moli_page_types::initial_navigation_history_seed(false, url);
    let mut history = JointSessionHistory::new(SessionHistoryPosition::new(1, 3).unwrap());
    history.attach(
        SessionHistoryContextId::ROOT,
        None,
        SessionHistoryEntry {
            key: seed.entries[0].key.clone(),
            document: seed.entries[0].document_id.clone(),
        },
    );
    seed.session_history.traversable = Some(Box::new(history));
    seed
}

#[test]
fn noop_history_traversal_preserves_pending_location_navigation() {
    let url = "https://browser-owned-history.test/current";
    for delta in [-999, -1, 1, 999] {
        let mut vm = new_storage_test_vm(url);
        vm.install_navigation_bootstrap_entry(Some(
            moli_page_types::initial_navigation_history_seed(false, url),
        ));
        vm.eval(&format!(
            "location.assign('/location-wins'); history.go({delta}); 'queued'"
        ))
        .unwrap();
        assert!(
            vm.take_pending_top_level_history_traversal().is_none(),
            "out-of-range delta {delta} must not produce a History action"
        );
        assert_eq!(
            vm.take_pending_location_navigation_with_seed()
                .expect("a Noop must preserve the pending Location navigation")
                .url
                .as_str(),
            "https://browser-owned-history.test/location-wins"
        );
    }
}

#[test]
fn top_level_history_back_delegates_to_the_browser_history_controller() {
    let url = "https://browser-owned-history.test/current";
    let mut vm = new_storage_test_vm(url);
    // Previous and next entries exist in joint history but have no local
    // Document projection. They still require the browser's history controller.
    vm.install_navigation_bootstrap_entry(Some(browser_owned_history_seed(url)));
    assert_eq!(
        vm.eval("String(history.length)")
            .expect("browser-owned joint history length"),
        "3"
    );
    vm.eval("history.back(); 'queued'")
        .expect("unknown browser-side back entry should queue");

    assert!(!vm.has_pending_location_navigation());
    assert_eq!(
        vm.take_pending_top_level_history_traversal()
            .expect("browser-owned back traversal request")
            .delta,
        -1
    );

    vm.eval("history.forward(); 'queued'")
        .expect("unknown browser-side forward entry should queue");
    assert_eq!(
        vm.take_pending_top_level_history_traversal()
            .expect("browser-owned forward traversal request")
            .delta,
        1
    );
}

#[test]
fn top_level_navigation_intents_keep_one_last_writer_state() {
    let url = "https://browser-owned-history.test/current";
    let mut vm = new_storage_test_vm(url);
    vm.install_navigation_bootstrap_entry(Some(browser_owned_history_seed(url)));

    vm.eval("history.back(); location.assign('/location-wins'); 'queued'")
        .expect("location navigation should replace the history traversal intent");
    assert!(vm.take_pending_top_level_history_traversal().is_none());
    assert_eq!(
        vm.take_pending_location_navigation_with_seed()
            .expect("location navigation intent")
            .url
            .as_str(),
        "https://browser-owned-history.test/location-wins"
    );

    vm.eval("location.assign('/history-loses-location'); history.forward(); 'queued'")
        .expect("history traversal should replace the location navigation intent");
    assert!(!vm.has_pending_location_navigation());
    assert_eq!(
        vm.take_pending_top_level_history_traversal()
            .expect("history traversal intent")
            .delta,
        1
    );
}

#[tokio::test]
async fn browser_owned_history_traversal_checks_active_source_sandbox() {
    use moli_session_history::{
        JointSessionHistory, SessionHistoryContextId, SessionHistoryEntry, SessionHistoryPosition,
    };

    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let url = "https://browser-owned-history.test/current";
    let restricted = "allow-scripts allow-same-origin";
    let permitted = "allow-scripts allow-same-origin allow-top-navigation";
    for (initial, changed, allowed) in [
        (None, Some(restricted), true),
        (Some(permitted), Some(restricted), true),
        (Some(restricted), None, false),
        (Some(restricted), Some(permitted), false),
    ] {
        let mut vm = new_storage_page_task_executor_test_vm_with_loader(url, &loader);
        let mut seed = moli_page_types::initial_navigation_history_seed(false, url);
        let mut traversable = JointSessionHistory::new(SessionHistoryPosition::new(1, 3).unwrap());
        traversable.attach(
            SessionHistoryContextId::ROOT,
            None,
            SessionHistoryEntry {
                key: seed.entries[0].key.clone(),
                document: seed.entries[0].document_id.clone(),
            },
        );
        seed.session_history.traversable = Some(Box::new(traversable));
        vm.install_navigation_bootstrap_entry(Some(seed));
        let initial = serde_json::to_string(&initial).unwrap();
        let changed = serde_json::to_string(&changed).unwrap();
        vm.eval(&format!(
            r#"
globalThis.frame = document.createElement('iframe');
if ({initial} !== null) frame.setAttribute('sandbox', {initial});
(document.body || document.documentElement || document).appendChild(frame);
frame.contentWindow;
"#
        ))
        .unwrap();
        vm.drain_ready_page_task_executor_turns_for_setup(&loader, 128)
            .await
            .unwrap();
        vm.eval(&format!(
            "if ({changed} === null) frame.removeAttribute('sandbox'); else frame.setAttribute('sandbox', {changed});"
        ))
        .unwrap();
        {
            let mut host = vm._context_host.borrow_mut();
            let model = host.session_histories.get_mut(None);
            // Both destinations exist in browser history but have no renderer ROOT entry.
            for delta in [-1, 1] {
                let step = model.step_by_delta(delta).unwrap();
                assert!(
                    !model
                        .entries_at(step)
                        .unwrap()
                        .contains_key(&SessionHistoryContextId::ROOT)
                );
            }
        }
        for (call, delta) in [
            ("back()", -1),
            ("forward()", 1),
            ("go(-1)", -1),
            ("go(1)", 1),
        ] {
            vm.eval(&format!("frame.contentWindow.history.{call}"))
                .unwrap();
            let pending = vm
                .take_pending_top_level_history_traversal()
                .map(|pending| pending.delta);
            assert_eq!(
                pending,
                allowed.then_some(delta),
                "initial={initial}, changed={changed}, call={call}"
            );
        }
        // A method borrowed from the child still uses its top-level History receiver.
        vm.eval("frame.contentWindow.history.back.call(history)")
            .unwrap();
        assert_eq!(
            vm.take_pending_top_level_history_traversal().unwrap().delta,
            -1
        );
    }
}

#[test]
fn traversal_filter_uses_callback_relevant_realm_and_exact_window_lifetime() {
    let mut vm = new_parsed_test_vm(
        "https://traversal-filter-realm.test/",
        "<!doctype html><html><body><div id='root'><span></span></div></body></html>",
    );

    vm.eval(
        r#"
        (() => {
          const iframe = document.createElement("iframe");
          iframe.srcdoc = "<!doctype html><html><body></body></html>";
          document.body.appendChild(iframe);
          globalThis.__nodeFilterRealmFrame = iframe;
          return "ready";
        })()
        "#,
    )
    .expect("cross-Realm NodeFilter setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const other = globalThis.__nodeFilterRealmFrame.contentWindow;
              const root = document.getElementById("root");
              const missingOperation = new other.Object();
              const missingWalker = document.createTreeWalker(
                root,
                NodeFilter.SHOW_ELEMENT,
                missingOperation
              );
              let relevantTypeError = false;
              try {
                missingWalker.firstChild();
              } catch (error) {
                relevantTypeError =
                  error instanceof other.TypeError && !(error instanceof TypeError);
              }

              globalThis.__nodeFilterExpectedRealm = other;
              globalThis.__nodeFilterCallFacts = [];
              const crossRealmCallable = other.Function(
                "node",
                `"use strict";
                 parent.__nodeFilterCallFacts = [
                   this === undefined,
                   globalThis === parent.__nodeFilterExpectedRealm,
                   node.localName
                 ];
                 return 1;`
              );
              const callableWalker = document.createTreeWalker(
                root,
                NodeFilter.SHOW_ELEMENT,
                crossRealmCallable
              );
              const accepted = callableWalker.firstChild();

              return [
                relevantTypeError,
                missingWalker.currentNode === root,
                accepted && accepted.localName,
                ...globalThis.__nodeFilterCallFacts
              ].join("|");
            })()
            "#,
        )
        .expect("cross-Realm NodeFilter invocation should evaluate");

    assert_eq!(result, "true|true|span|true|true|span");
}

#[test]
fn traversal_filter_from_removed_child_window_throws_before_callback() {
    let mut vm = new_parsed_test_vm(
        "https://traversal-detached-child-filter.test/",
        "<!doctype html><html><body><div></div></body></html>",
    );

    vm.eval(
        r#"
        (() => {
          const iframe = document.createElement("iframe");
          iframe.srcdoc = `<script>
            function createIterator() {
              function filter() {
                iterator.dummyFilterCalled = true;
                return true;
              }
              const iterator = parent.document.createNodeIterator(parent.document.body, NodeFilter.SHOW_ELEMENT, filter);
              iterator.dummyFilterCalled = false;
              return iterator;
            }
          <\/script>`;
          document.body.appendChild(iframe);
          globalThis.__traversalChildFrame = iframe;
          return "ready";
        })()
        "#,
    )
    .expect("detached child filter setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const iframe = globalThis.__traversalChildFrame;
              const iterator = iframe.contentWindow.createIterator();
              iframe.remove();
              let threw = false;
              try {
                iterator.nextNode();
              } catch (error) {
                threw = true;
              }
              return [
                iframe.contentWindow === null,
                threw,
                iterator.dummyFilterCalled
              ].join("|");
            })()
            "#,
        )
        .expect("detached child filter traversal should evaluate");

    assert_eq!(result, "true|true|false");
}

#[tokio::test]
async fn interrupted_intercepted_traversal_rejects_finished_after_commit() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://example.com/base", &loader);

    let setup = vm
        .eval(
            r##"
            (() => {
              globalThis.__lmInterruptedTraversal = { log: [] };
              navigation.navigate("#one");
              navigation.onnavigate = event => event.intercept();
              navigation.oncurrententrychange = event => {
                if (event.navigationType === "traverse") {
                  globalThis.__lmInterruptedTraversal.log.push(`change:${location.hash}`);
                  navigation.navigate("#two");
                }
              };
              const result = navigation.back();
              result.committed.then(
                () => globalThis.__lmInterruptedTraversal.log.push(`committed:${location.hash}`),
                error => globalThis.__lmInterruptedTraversal.log.push(`committed-rejected:${error.name}`)
              );
              result.finished.then(
                () => globalThis.__lmInterruptedTraversal.log.push("finished"),
                error => globalThis.__lmInterruptedTraversal.log.push(`finished-rejected:${error.name}:${location.hash}`)
              );
              return globalThis.__lmInterruptedTraversal.log.join("|");
            })()
            "##,
        )
        .expect("interrupted traversal setup should evaluate");
    assert_eq!(setup, "");

    assert!(
        vm.run_one_history_traversal_executor_turn(&loader)
            .await
            .expect("queued interrupted traversal should run")
    );
    let settled = vm
        .eval("globalThis.__lmInterruptedTraversal.log.join('|')")
        .expect("interrupted traversal settlement should evaluate");
    assert_eq!(
        settled,
        "change:|committed:#two|finished-rejected:AbortError:#two"
    );
}

#[tokio::test]
async fn traversal_intercept_settlement_promise_ignores_prototype_setter_spoof() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://example.com/base", &loader);

    let setup = vm
        .eval(
            r##"
            (() => {
              globalThis.__lmTraversalPrivatePayload = { log: [] };
              const log = globalThis.__lmTraversalPrivatePayload.log;
              const record = name => log.push(`${name}:${location.hash}`);
              Object.defineProperties(Object.prototype, {
                __lmTraversalInterceptActive: { configurable: true, value: false },
                __lmTraversalInterceptUrl: { configurable: true, value: "spoof-url" },
                __lmTraversalInterceptPromise: {
                  configurable: true,
                  get() {
                    record("prototype-promise-get");
                    return undefined;
                  },
                  set() {
                    record("prototype-promise-set");
                  }
                }
              });
              record(`spoof:${Object.prototype.__lmTraversalInterceptActive}:${Object.prototype.__lmTraversalInterceptUrl}`);
              navigation.navigate("#one");
              navigation.onnavigate = event => {
                record(`navigate:${event.navigationType}`);
                if (event.navigationType === "traverse") {
                  event.intercept({
                    handler() {
                      record("handler");
                      return new Promise(resolve => setTimeout(() => {
                        record("handler-timeout");
                        resolve("done");
                      }, 0));
                    }
                  });
                }
              };
              const result = navigation.back();
              result.committed.then(
                entry => log.push(`committed:${location.hash}:${entry.index}`),
                error => log.push(`committed-rejected:${error.name}`)
              );
              result.finished.then(
                entry => log.push(`finished:${location.hash}:${entry.index}`),
                error => log.push(`finished-rejected:${error.name}:${location.hash}`)
              );
              return log.join("|");
            })()
            "##,
        )
        .expect("traversal intercept private payload setup should evaluate");
    assert_eq!(setup, "spoof:false:spoof-url:");

    assert!(
        vm.run_one_history_traversal_executor_turn(&loader)
            .await
            .expect("queued intercepted traversal should run")
    );
    vm.advance_timers_until_deadline_for_test(&loader)
        .await
        .expect("traversal intercept handler timer should drain");
    let settled = vm
        .eval("globalThis.__lmTraversalPrivatePayload.log.join('|')")
        .expect("traversal intercept private payload log should evaluate");
    assert_eq!(
        settled,
        "spoof:false:spoof-url:|navigate:traverse:#one|handler:|committed::0|handler-timeout:|finished::0"
    );
}

#[tokio::test]
async fn closed_history_traversal_route_rejects_navigation_promises_without_timer_fallback() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_test_vm_with_loader("https://example.com/base", &loader);

    vm.eval(r##"history.pushState(null, "", "#one"); "created""##)
        .expect("history route-retirement fixture should create an entry");
    vm.advance_timers_until_deadline_for_test(&loader)
        .await
        .expect("entry-creation fixture timers should drain");
    drop(
        vm._page_task_residence_for_executor_test
            .take()
            .expect("history route-retirement fixture should own one production consumer"),
    );

    vm.eval(
        r#"
globalThis.__lmClosedHistoryRoute = [];
const result = navigation.back();
result.committed.catch(error => __lmClosedHistoryRoute.push("committed:" + error.name));
result.finished.catch(error => __lmClosedHistoryRoute.push("finished:" + error.name));
"queued"
"#,
    )
    .expect("closed history route should reject instead of falling back");
    assert_eq!(
        vm.eval("__lmClosedHistoryRoute.join('|')")
            .expect("closed history route rejections should settle"),
        "committed:AbortError|finished:AbortError"
    );
    assert!(
        !vm.has_ready_timeout(),
        "a closed history source must not recreate the removed timer transport"
    );
}

#[tokio::test]
async fn history_back_calls_from_default_and_isolated_world_preserve_each_step() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    for isolated_calls in [[false, false], [false, true], [true, false], [true, true]] {
        let mut vm =
            new_storage_page_task_executor_test_vm_with_loader("https://example.com/base", &loader);

        vm.eval(
            r##"
history.pushState(null, "", "#one");
history.pushState(null, "", "#two");
globalThis.traversed = [];
addEventListener("popstate", () => traversed.push(location.hash));
"created"
"##,
        )
        .expect("multi-realm history fixture should create entries");
        vm.advance_timers_until_deadline_for_test(&loader)
            .await
            .expect("multi-realm entry-creation timers should drain");
        let isolated_context_id = vm
            .create_isolated_world("history-traversal-owner", false)
            .expect("history traversal isolated world should be created");

        for (script, destinations) in [
            ("history.back(); 'queued'", ["#one", ""]),
            ("history.forward(); 'queued'", ["#one", "#two"]),
        ] {
            for isolated in isolated_calls {
                if isolated {
                    vm.eval_in_isolated_context(isolated_context_id, script)
                } else {
                    vm.eval(script)
                }
                .expect("each realm should queue its own traversal");
            }
            assert!(
                !vm.has_ready_timeout(),
                "neither realm should route history traversal through PageTimer"
            );

            for destination in destinations {
                assert!(
                    vm.run_one_history_traversal_executor_turn(&loader)
                        .await
                        .expect("each queued traversal should run")
                );
                assert_eq!(
                    vm.eval("location.hash")
                        .expect("each queued traversal should preserve its destination"),
                    destination,
                    "isolated calls: {isolated_calls:?}, script: {script}"
                );
            }
            assert!(
                !vm.run_one_history_traversal_executor_turn(&loader)
                    .await
                    .expect("history source should be drained after both traversals")
            );
        }
        assert_eq!(
            vm.eval("traversed.join('|')")
                .expect("each step should dispatch popstate on the owning Window"),
            "#one||#one|#two",
            "isolated calls: {isolated_calls:?}"
        );
    }
}
