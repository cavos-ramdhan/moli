use super::*;

#[test]
fn document_readiness_events_precede_domcontentloaded_and_window_load() {
    let mut vm = new_storage_test_vm("https://document-readiness-events.test/");

    vm.eval(
        r#"
        globalThis.__documentReadinessEvents = [];
        globalThis.__windowLoadCalled = false;
        document.addEventListener("readystatechange", () => {
          globalThis.__documentReadinessEvents.push(`readystatechange:${document.readyState}`);
          if (document.readyState === "complete") {
            globalThis.__documentReadinessEvents.push(
              `load-before-complete-listener:${globalThis.__windowLoadCalled}`
            );
            window.addEventListener("load", () => {
              globalThis.__documentReadinessEvents.push("late-load-listener");
            }, { once: true });
          }
        });
        document.addEventListener("DOMContentLoaded", () => {
          globalThis.__documentReadinessEvents.push(`DOMContentLoaded:${document.readyState}`);
        });
        window.addEventListener("load", () => {
          globalThis.__windowLoadCalled = true;
          globalThis.__documentReadinessEvents.push(`load:${document.readyState}`);
        }, { once: true });
        "installed";
        "#,
    )
    .expect("document readiness listeners should install");
    let owner = vm
        .current_main_document_task_owner()
        .expect("readiness test requires a current document owner");
    let interactive = vm
        .finish_current_main_document_parsing(owner)
        .expect("parser completion should prepare the interactive transition");

    vm.execute_post_parse_lifecycle_work_best_effort(
        PostParseLifecycleWork::ApplyMainDocumentInteractive(interactive),
    )
    .expect("interactive lifecycle work should dispatch");
    vm.execute_post_parse_lifecycle_work_best_effort(
        PostParseLifecycleWork::DispatchDomContentLoaded { owner },
    )
    .expect("DOMContentLoaded lifecycle work should dispatch");
    vm.execute_post_parse_lifecycle_work_best_effort(PostParseLifecycleWork::DispatchWindowLoad {
        owner,
    })
    .expect("window load lifecycle work should dispatch");

    let events = vm
        .eval("JSON.stringify(globalThis.__documentReadinessEvents)")
        .expect("document readiness event order should evaluate");
    assert_eq!(
        events,
        r#"["readystatechange:interactive","DOMContentLoaded:interactive","readystatechange:complete","load-before-complete-listener:false","load:complete","late-load-listener"]"#
    );
}

#[test]
fn parser_script_network_results_populate_buffered_resource_timing_snapshots() {
    let document_url = Url::parse("https://resource-timing-script.test/").expect("document URL");
    let script_url = Url::parse("https://resource-timing-script.test/app.js").expect("script URL");
    let mut vm = new_storage_test_vm(document_url.as_str());
    let response = Ok(crate::types::NavigationResponse::from_head_and_text_body(
        moli_fetch::ResponseHead {
            status_text: None,
            final_url: script_url.clone(),
            status: 200,
            headers: vec![(
                "Content-Type".to_owned(),
                b"Application/JavaScript; charset=utf-8".to_vec(),
            )],
            request_cookie_report: None,
            cookie_set_reports: Vec::new(),
            redirected: false,
            redirect_chain: Vec::new(),
            from_cache: false,
            cache_state: Default::default(),
            negotiated_http_version: None,
        },
        "void 0;".to_owned(),
    ));

    vm.record_script_subresource_network_result(document_url, script_url, &response);

    let result = vm
        .eval(
            r#"
            (() => {
              const observer = new PerformanceObserver(() => {});
              observer.observe({ type: "resource", buffered: true });
              const records = observer.takeRecords();
              const entry = records[0];
              const json = entry.toJSON();
              const toJSONDescriptor = Object.getOwnPropertyDescriptor(
                PerformanceResourceTiming.prototype,
                "toJSON"
              );
              let fakeToJSONError = "";
              try {
                toJSONDescriptor.value.call(Object.create(PerformanceResourceTiming.prototype));
              } catch (error) {
                fakeToJSONError = error.name;
              }
              const expectedJsonKeys = [
                "id",
                "name",
                "entryType",
                "startTime",
                "duration",
                "navigationId",
                "initiatorType",
                "nextHopProtocol",
                "workerStart",
                "redirectStart",
                "redirectEnd",
                "fetchStart",
                "domainLookupStart",
                "domainLookupEnd",
                "connectStart",
                "connectEnd",
                "secureConnectionStart",
                "requestStart",
                "responseStart",
                "responseEnd",
                "transferSize",
                "encodedBodySize",
                "decodedBodySize",
                "renderBlockingStatus",
                "responseStatus",
                "contentType"
              ];
              return JSON.stringify({
                length: records.length,
                name: entry.name,
                entryType: entry.entryType,
                initiatorType: entry.initiatorType,
                instance: entry instanceof PerformanceResourceTiming,
                responseStatus: entry.responseStatus,
                contentType: entry.contentType,
                renderBlockingStatusValid:
                  entry.renderBlockingStatus === "blocking"
                    || entry.renderBlockingStatus === "non-blocking",
                transferSizePositive: entry.transferSize > entry.encodedBodySize,
                encodedBodySize: entry.encodedBodySize,
                decodedBodySize: entry.decodedBodySize,
                identity:
                  Number.isSafeInteger(entry.id)
                  && entry.id > 0
                  && entry.navigationId ===
                    performance.getEntriesByType("navigation")[0].id,
                jsonOwnKeys: expectedJsonKeys.every(key =>
                  Object.prototype.hasOwnProperty.call(json, key)),
                jsonMatchesEntry: expectedJsonKeys.every(key => json[key] === entry[key]),
                toJSONDescriptor: [
                  toJSONDescriptor.value.name,
                  toJSONDescriptor.value.length,
                  toJSONDescriptor.enumerable,
                  toJSONDescriptor.writable,
                  toJSONDescriptor.configurable
                ].join(":"),
                fakeToJSONError
              });
            })()
            "#,
        )
        .expect("script resource timing snapshot probe should evaluate");

    assert_eq!(
        result,
        r#"{"length":1,"name":"https://resource-timing-script.test/app.js","entryType":"resource","initiatorType":"script","instance":true,"responseStatus":200,"contentType":"text/javascript","renderBlockingStatusValid":true,"transferSizePositive":true,"encodedBodySize":7,"decodedBodySize":7,"identity":true,"jsonOwnKeys":true,"jsonMatchesEntry":true,"toJSONDescriptor":"toJSON:0:true:true:true","fakeToJSONError":"TypeError"}"#
    );
}

#[test]
fn host_event_timestamp_uses_performance_private_time_origin() {
    let mut vm = new_storage_test_vm("https://performance-host-event-time.test/");

    vm.eval(
        r#"
        (() => {
          window.__hostEventTimestampProbe = null;
          document.addEventListener("DOMContentLoaded", event => {
            window.__hostEventTimestampProbe = {
              stamp: event.timeStamp,
              now: performance.now(),
              own: Object.prototype.hasOwnProperty.call(event, "timeStamp")
            };
          });
          Object.defineProperty(performance, "__moliPerformanceTimeOrigin", {
            value: 1,
            configurable: true
          });
          return "ready";
        })()
        "#,
    )
    .expect("host event timestamp setup should evaluate");

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should dispatch with a host event timestamp");

    let result = vm
        .eval(
            r#"
            (() => {
              const probe = window.__hostEventTimestampProbe;
              return JSON.stringify({
                observed: !!probe,
                withinNowRange: probe && probe.stamp >= 0 && probe.stamp <= probe.now,
                safeResolution: probe && Math.round(probe.stamp * 1000) % 5 === 0,
                ownTimeStamp: probe && probe.own
              });
            })()
            "#,
        )
        .expect("host event timestamp probe should evaluate");

    assert_eq!(
        result,
        r#"{"observed":true,"withinNowRange":true,"safeResolution":true,"ownTimeStamp":false}"#
    );
}

#[test]
fn performance_navigation_observer_supports_idle_gap_probe() {
    let mut vm = new_storage_test_vm("https://performance-navigation-idle-gap.test/");
    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should update navigation timing");
    vm.dispatch_window_load_event()
        .expect("load should update navigation timing");

    let result = vm
        .eval(
            r#"
            (() => {
              const observer = new PerformanceObserver(() => {});
              observer.observe({ type: "navigation", buffered: true });
              const records = observer.takeRecords();
              observer.disconnect();
              const idleEvents = records
                .filter((entry) => entry.duration !== 0)
                .map((entry) => ({ start: entry.startTime, end: entry.startTime + entry.duration }));
              function firstIdleGap(events, minIdleGap) {
                const points = [];
                for (const { start, end } of events) {
                  points.push({ t: start, delta: 1 }, { t: end, delta: -1 });
                }
                points.sort((left, right) => left.t === right.t ? left.delta - right.delta : left.t - right.t);
                let depth = 0;
                for (let index = 0; index < points.length; index++) {
                  depth += points[index].delta;
                  if (depth === 0) {
                    const start = points[index].t;
                    const next = points[index + 1];
                    if (!next || next.t - start >= minIdleGap) return start;
                  }
                }
                throw new Error("no idle gap found");
              }
              let idleGapFound = false;
              try {
                idleGapFound = Number.isFinite(firstIdleGap(idleEvents, 100));
              } catch (_) {}
              const navigation = records[0];
              return JSON.stringify({
                supported: PerformanceObserver.supportedEntryTypes.join(","),
                records: records.length,
                entryType: navigation && navigation.entryType,
                finiteTiming: navigation
                  && Number.isFinite(navigation.startTime)
                  && Number.isFinite(navigation.duration),
                nonZeroDuration: navigation && navigation.duration > 0,
                idleGapFound
              });
            })()
            "#,
        )
        .expect("performance navigation idle-gap probe should evaluate");

    assert_eq!(
        result,
        r#"{"supported":"event,first-input,mark,measure,navigation,resource","records":1,"entryType":"navigation","finiteTiming":true,"nonZeroDuration":true,"idleGapFound":true}"#
    );
}

#[test]
fn performance_navigation_timing_updates_at_load_event_end() {
    let mut vm = new_storage_test_vm("https://performance-navigation-load.test/");

    let before = vm
        .eval(
            r#"
            (() => {
              const navigation = performance.getEntriesByType("navigation")[0];
              return JSON.stringify({
                duration: navigation.duration,
                loadEventEnd: navigation.loadEventEnd,
                byName: performance.getEntriesByName(location.href, "navigation").length,
                hasAttributes: [
                  "initiatorType",
                  "nextHopProtocol",
                  "domContentLoadedEventEnd",
                  "loadEventEnd",
                  "redirectCount",
                  "type"
                ].every((name) => name in navigation)
              });
            })()
            "#,
        )
        .expect("initial navigation timing probe should evaluate");
    assert_eq!(
        before,
        r#"{"duration":0,"loadEventEnd":0,"byName":1,"hasAttributes":true}"#
    );

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should update navigation timing");
    vm.dispatch_window_load_event()
        .expect("load should update navigation timing");

    let after = vm
        .eval(
            r#"
            (() => {
              const navigation = performance.getEntriesByType("navigation")[0];
              return JSON.stringify({
                durationMatchesLoadEnd: navigation.duration === navigation.loadEventEnd,
                durationPositive: navigation.duration > 0,
                legacyLoadMatches: Math.abs(
                  (performance.timing.loadEventEnd - performance.timing.navigationStart) -
                  navigation.loadEventEnd
                ) < 1,
                domOrder: navigation.domInteractive > 0
                  && navigation.domContentLoadedEventStart >= navigation.domInteractive
                  && navigation.domContentLoadedEventEnd >= navigation.domContentLoadedEventStart
                  && navigation.domComplete >= navigation.domContentLoadedEventEnd
                  && navigation.loadEventStart >= navigation.domComplete
                  && navigation.loadEventEnd >= navigation.loadEventStart,
              });
            })()
            "#,
        )
        .expect("completed navigation timing probe should evaluate");

    assert_eq!(
        after,
        r#"{"durationMatchesLoadEnd":true,"durationPositive":true,"legacyLoadMatches":true,"domOrder":true}"#
    );
}

#[test]
fn materialized_legacy_performance_timing_uses_integer_milliseconds() {
    const TIME_ORIGIN: f64 = 1_700_000_000_000.75;

    let mut vm = new_storage_test_vm("https://performance-legacy-integer-live.test/");
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _host_ptr| {
        let window = scope.get_current_context().global(scope);
        crate::context_bootstrap::bind_window_performance_seed(
            scope,
            window,
            "navigate",
            TIME_ORIGIN,
        )
    })
    .expect("fractional Performance time origin should bind");

    let before = vm
        .eval(
            r#"
            (() => {
              const timing = performance.timing;
              globalThis.__legacyTimingBeforeLifecycle = timing;
              return JSON.stringify({
                timeOrigin: performance.timeOrigin,
                navigationStart: timing.navigationStart,
                allInteger: Object.values(timing.toJSON()).every(Number.isInteger)
              });
            })()
            "#,
        )
        .expect("initial legacy PerformanceTiming probe should evaluate");
    assert_eq!(
        before,
        r#"{"timeOrigin":1700000000000.75,"navigationStart":1700000000000,"allInteger":true}"#
    );

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should update materialized PerformanceTiming");
    vm.dispatch_window_load_event()
        .expect("load should update materialized PerformanceTiming");

    let after = vm
        .eval(
            r#"
            (() => {
              const timing = performance.timing;
              const navigation = performance.getEntriesByType("navigation")[0];
              const legacyLoadEnd = timing.loadEventEnd - timing.navigationStart;
              return JSON.stringify({
                stable: timing === globalThis.__legacyTimingBeforeLifecycle,
                allInteger: Object.values(timing.toJSON()).every(Number.isInteger),
                legacyLoadEndInteger: Number.isInteger(legacyLoadEnd),
                navigationHighResolution: Number.isFinite(navigation.loadEventEnd)
                  && navigation.loadEventEnd > 0,
                withinIntegerQuantization: Math.abs(
                  legacyLoadEnd - navigation.loadEventEnd
                ) < 1
              });
            })()
            "#,
        )
        .expect("completed materialized legacy PerformanceTiming probe should evaluate");
    assert_eq!(
        after,
        r#"{"stable":true,"allInteger":true,"legacyLoadEndInteger":true,"navigationHighResolution":true,"withinIntegerQuantization":true}"#
    );
}

#[test]
fn lazily_materialized_legacy_performance_timing_uses_integer_milliseconds() {
    const TIME_ORIGIN: f64 = 1_700_000_000_000.75;

    let mut vm = new_storage_test_vm("https://performance-legacy-integer-lazy.test/");
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _host_ptr| {
        let window = scope.get_current_context().global(scope);
        crate::context_bootstrap::bind_window_performance_seed(
            scope,
            window,
            "navigate",
            TIME_ORIGIN,
        )
    })
    .expect("fractional Performance time origin should bind");

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should record pending PerformanceTiming state");
    vm.dispatch_window_load_event()
        .expect("load should record pending PerformanceTiming state");

    let result = vm
        .eval(
            r#"
            (() => {
              const timing = performance.timing;
              const navigation = performance.getEntriesByType("navigation")[0];
              const legacyLoadEnd = timing.loadEventEnd - timing.navigationStart;
              return JSON.stringify({
                timeOrigin: performance.timeOrigin,
                navigationStart: timing.navigationStart,
                allInteger: Object.values(timing.toJSON()).every(Number.isInteger),
                legacyLoadEndInteger: Number.isInteger(legacyLoadEnd),
                navigationHighResolution: Number.isFinite(navigation.loadEventEnd)
                  && navigation.loadEventEnd > 0,
                withinIntegerQuantization: Math.abs(
                  legacyLoadEnd - navigation.loadEventEnd
                ) < 1
              });
            })()
            "#,
        )
        .expect("lazy legacy PerformanceTiming probe should evaluate");
    assert_eq!(
        result,
        r#"{"timeOrigin":1700000000000.75,"navigationStart":1700000000000,"allInteger":true,"legacyLoadEndInteger":true,"navigationHighResolution":true,"withinIntegerQuantization":true}"#
    );
}

#[test]
fn performance_navigation_observer_receives_entry_at_load_event_end() {
    let mut vm = new_storage_test_vm("https://performance-navigation-observer.test/");

    let setup = vm
        .eval(
            r#"
            (() => {
              globalThis.__navigationObserverRecords = [];
              globalThis.__navigationObserver = new PerformanceObserver((list) => {
                globalThis.__navigationObserverListProbe = {
                  instance: list instanceof PerformanceObserverEntryList,
                  tag: Object.prototype.toString.call(list),
                  keys: Object.keys(list).join(","),
                  ownSlots: Object.getOwnPropertyNames(list)
                    .filter(name => name.startsWith("__moliPerformanceEntryList"))
                    .sort(),
                  all: list.getEntries().length,
                  byType: list.getEntriesByType("navigation").length,
                  byName: list.getEntriesByName(location.href, "navigation").length,
                  missing: list.getEntriesByType("mark").length
                };
                for (const entry of list.getEntries()) {
                  globalThis.__navigationObserverRecords.push({
                    entryType: entry.entryType,
                    durationPositive: entry.duration > 0
                  });
                }
              });
              globalThis.__navigationObserver.observe({ entryTypes: ["navigation"] });
              return globalThis.__navigationObserver.takeRecords().length;
            })()
            "#,
        )
        .expect("navigation observer setup should evaluate");
    assert_eq!(setup, "0");

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded should update navigation timing");
    vm.dispatch_window_load_event()
        .expect("load should notify navigation observer");

    let records = vm
        .eval(
            r#"
            (() => {
              const records = globalThis.__navigationObserverRecords;
              return JSON.stringify({
                length: records.length,
                entryType: records[0] && records[0].entryType,
                durationPositive: records[0] && records[0].durationPositive,
                list: globalThis.__navigationObserverListProbe
              });
            })()
            "#,
        )
        .expect("navigation observer records should evaluate");

    assert_eq!(
        records,
        r#"{"length":1,"entryType":"navigation","durationPositive":true,"list":{"instance":true,"tag":"[object PerformanceObserverEntryList]","keys":"","ownSlots":[],"all":1,"byType":1,"byName":1,"missing":0}}"#
    );
}
