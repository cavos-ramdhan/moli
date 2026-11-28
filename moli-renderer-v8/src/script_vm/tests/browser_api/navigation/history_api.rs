use super::*;

#[test]
fn navigation_navigate_file_url_rejects_without_pending_location_navigation() {
    let mut vm = new_storage_test_vm("https://file-navigation.test/page.html");

    let setup = vm
        .eval(
            r#"
globalThis.__fileNavigationRejectLog = [];
const result = navigation.navigate("file://");
result.committed.then(
  () => globalThis.__fileNavigationRejectLog.push("committed:fulfilled"),
  error => globalThis.__fileNavigationRejectLog.push(`committed:${error.name}`)
);
result.finished.then(
  () => globalThis.__fileNavigationRejectLog.push("finished:fulfilled"),
  error => globalThis.__fileNavigationRejectLog.push(`finished:${error.name}`)
);
undefined;
"#,
        )
        .expect("file navigation setup should evaluate");
    assert_eq!(setup, "undefined");

    let settled = vm
        .eval("globalThis.__fileNavigationRejectLog.join('|')")
        .expect("file navigation rejection log should evaluate");
    assert_eq!(settled, "committed:AbortError|finished:AbortError");
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "file URL navigation rejection should not queue a pending location navigation"
    );
}

#[test]
fn navigation_navigate_seed_uses_current_document_referrer_policy() {
    let mut vm = new_storage_test_vm("https://navigation-policy.test/start.html");
    vm.set_response_referrer_policy(Some("no-referrer".to_owned()));

    let result = vm
        .eval(
            r#"
const result = navigation.navigate("/next.html");
result.committed.catch(() => {});
result.finished.catch(() => {});
"queued"
"#,
        )
        .expect("navigation policy setup should evaluate");
    assert_eq!(result, "queued");

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("navigation.navigate should queue pending location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://navigation-policy.test/next.html"
    );
    let seed = pending
        .entry_seed
        .expect("cross-document navigation should carry history entry seed");
    let current_entry = seed
        .entries
        .iter()
        .find(|entry| entry.url == "https://navigation-policy.test/start.html")
        .expect("current document entry should be serialized into navigation seed");
    assert_eq!(
        current_entry.referrer_policy.as_deref(),
        Some("no-referrer"),
        "navigation seed must read the current document policy container"
    );
    let activation_from = seed
        .activation
        .as_ref()
        .and_then(|activation| activation.from.as_ref())
        .expect("same-origin navigation activation should expose from entry");
    assert_eq!(
        activation_from.referrer_policy.as_deref(),
        Some("no-referrer"),
        "activation.from should preserve the current document policy snapshot"
    );
}

#[test]
fn cross_document_pending_navigation_slot_is_not_script_writable() {
    let mut vm = new_storage_test_vm("https://cross-document-pending-slot.test/start.html");

    let setup = vm
        .eval(
            r#"
(() => {
  globalThis.__lmCrossDocumentPendingSlotLog = [];
  const first = navigation.navigate("/first.html");
  first.committed.then(
    () => __lmCrossDocumentPendingSlotLog.push("firstCommitted"),
    error => __lmCrossDocumentPendingSlotLog.push(`firstCommittedRejected:${error.name}`)
  );
  first.finished.then(
    () => __lmCrossDocumentPendingSlotLog.push("firstFinished"),
    error => __lmCrossDocumentPendingSlotLog.push(`firstFinishedRejected:${error.name}`)
  );
  const exposedBefore = "__lmNavigationActiveCrossDocumentPending" in navigation;
  navigation.__lmNavigationActiveCrossDocumentPending = null;
  const second = navigation.navigate("/second.html");
  second.committed.catch(error => __lmCrossDocumentPendingSlotLog.push(`secondCommittedRejected:${error.name}`));
  second.finished.catch(error => __lmCrossDocumentPendingSlotLog.push(`secondFinishedRejected:${error.name}`));
  return JSON.stringify({
    exposedBefore,
    ownCrossDocumentSlots: Object.getOwnPropertyNames(navigation)
      .filter(name => name.startsWith("__lmCrossDocumentPending"))
      .join(","),
    publicSpoof: Object.hasOwn(navigation, "__lmNavigationActiveCrossDocumentPending"),
    log: __lmCrossDocumentPendingSlotLog.join("|")
  });
})()
"#,
        )
        .expect("cross-document pending slot setup should evaluate");

    assert_eq!(
        setup,
        r#"{"exposedBefore":false,"ownCrossDocumentSlots":"","publicSpoof":true,"log":""}"#
    );

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("second cross-document navigation should remain pending");
    assert_eq!(
        pending.url.as_str(),
        "https://cross-document-pending-slot.test/second.html"
    );

    let settled = vm
        .eval("globalThis.__lmCrossDocumentPendingSlotLog.join('|')")
        .expect("cross-document pending slot log should evaluate");
    assert_eq!(
        settled,
        "firstCommittedRejected:AbortError|firstFinishedRejected:AbortError"
    );
}

#[test]
fn location_hash_clear_stays_in_the_current_document() {
    let mut vm = new_storage_test_vm("https://location-hash-clear.test/index.html#start");
    let result = vm
        .eval(
            r#"
            (() => {
              const before = document;
              const events = [];
              navigation.onnavigate = event => events.push([
                event.destination.sameDocument, event.hashChange
              ]);
              location.hash = '';
              return JSON.stringify({
                href: location.href,
                hash: location.hash,
                sameDocument: document === before,
                events
              });
            })()
            "#,
        )
        .expect("clearing a hash should navigate within the existing Document");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result).unwrap(),
        serde_json::json!({
            "href": "https://location-hash-clear.test/index.html#",
            "hash": "",
            "sameDocument": true,
            "events": [[true, true]]
        })
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[test]
fn location_hash_reassignment_compares_the_encoded_fragment() {
    let mut vm = new_storage_test_vm("https://location-same-hash.test/index.html#te%3Cst");
    let result = vm
        .eval(
            r#"
            (() => {
              let events = 0;
              navigation.onnavigate = () => ++events;
              location.hash = 'te<st';
              return JSON.stringify([location.href, events]);
            })()
            "#,
        )
        .expect("reassigning the same encoded hash should be a no-op");
    assert_eq!(
        result,
        r#"["https://location-same-hash.test/index.html#te%3Cst",0]"#
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[test]
fn location_hash_empty_and_absent_fragments_are_equal_for_assignment() {
    for (initial, value) in [("", ""), ("", "#"), ("#", ""), ("#", "#")] {
        let href = format!("https://location-hash-noop.test/index.html{initial}");
        let mut vm = new_storage_test_vm(&href);
        let value = serde_json::to_string(value).unwrap();
        let result = vm
            .eval(&format!(
                r#"
                (() => {{
                  const before = document;
                  const length = history.length;
                  let events = 0;
                  navigation.onnavigate = () => ++events;
                  location.hash = {value};
                  return JSON.stringify({{
                    href: location.href,
                    hash: location.hash,
                    sameDocument: document === before,
                    sameHistory: history.length === length,
                    events
                  }});
                }})()
                "#,
            ))
            .expect("assigning an equivalent empty hash should be a no-op");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&result).unwrap(),
            serde_json::json!({
                "href": href,
                "hash": "",
                "sameDocument": true,
                "sameHistory": true,
                "events": 0
            }),
            "initial fragment {initial:?}, assigned hash {value}"
        );
        assert!(vm.take_pending_location_navigation_with_seed().is_none());
    }
}

#[tokio::test]
async fn clearing_a_srcdoc_hash_preserves_the_child_document_and_origin() {
    let mut vm = new_storage_test_vm("https://srcdoc-hash-clear.test/");
    vm.eval(
        r#"
        (() => {
          const root = document.documentElement ||
            document.appendChild(document.createElement('html'));
          const frame = document.createElement('iframe');
          frame.id = 'hash-clear-srcdoc';
          frame.srcdoc = '<p id="start">child</p>';
          root.appendChild(frame);
        })()
        "#,
    )
    .expect("srcdoc child should be created");
    run_child_navigation_commit_and_host_load_for_test(&mut vm, "srcdoc hash clear").await;
    let result = vm
        .eval(
            r#"
            (() => {
              const hashChild = document.getElementById('hash-clear-srcdoc').contentWindow;
              const initialHref = hashChild.location.href;
              const before = hashChild.document;
              const events = [];
              hashChild.navigation.onnavigate = event => events.push([
                event.destination.sameDocument, event.hashChange
              ]);
              hashChild.location.hash = '#';
              const emptyHashNoOpHref = hashChild.location.href;
              hashChild.location.hash = 'start';
              hashChild.location.hash = '';
              hashChild.location.hash = '';
              hashChild.location.hash = '#';
              return JSON.stringify({
                initialHref,
                emptyHashNoOpHref,
                href: hashChild.location.href,
                sameDocument: hashChild.document === before,
                sameOrigin: hashChild.origin === window.origin,
                events
              });
            })()
            "#,
        )
        .expect("clearing a srcdoc hash must keep the original child accessible");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result).unwrap(),
        serde_json::json!({
            "initialHref": "about:srcdoc",
            "emptyHashNoOpHref": "about:srcdoc",
            "href": "about:srcdoc#",
            "sameDocument": true,
            "sameOrigin": true,
            "events": [[true, true], [true, true]]
        })
    );
    assert!(
        !vm.run_child_frame_task_source_once_for_test(ChildFrameSemanticTurnKind::NavigationCommit)
            .await,
        "hash-only changes must not queue a child document replacement"
    );
}

#[test]
fn empty_location_urls_follow_the_live_entry_document_base() {
    for operation in [
        "location.href = input",
        "location.assign(input)",
        "location.replace(input)",
    ] {
        let mut vm = new_parsed_test_vm(
            "https://navigation-base.test/entry/page.html",
            "<!doctype html><head><base href='/initial/'></head><body></body>",
        );
        vm.eval(&format!(
            r#"
const input = {{toString() {{
  document.querySelector('base').href = '/converted/target.html?q=empty#discard';
  return '';
}}}};
{operation};
"#
        ))
        .unwrap();
        let pending = vm
            .take_pending_location_navigation_with_seed()
            .expect("empty URL resolves to a cross-document navigation");
        assert_eq!(
            pending.url.as_str(),
            "https://navigation-base.test/converted/target.html?q=empty",
            "{operation}"
        );
    }
}

#[test]
fn window_location_assignment_uses_the_href_setter_conversion() {
    for value in ["null", "undefined"] {
        let mut vm = new_storage_test_vm("https://location-forwarding.test/folder/page.html");
        vm.eval(&format!("window.location = {value}; void 0"))
            .unwrap();
        assert_eq!(
            vm.take_pending_location_navigation_with_seed()
                .unwrap()
                .url
                .as_str(),
            format!("https://location-forwarding.test/folder/{value}")
        );
    }
}
