use super::*;

#[tokio::test]
async fn details_toggle_events_are_queued_coalesced_and_include_parser_changes() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://details-toggle-events.test/");

    let before = vm
        .eval(
            r#"
            (() => {
              const details = document.createElement("details");
              const parsed = new DOMParser().parseFromString(
                "<details open></details>",
                "text/html"
              ).querySelector("details");
              globalThis.__lmDetailsToggleEvents = [];
              const record = prefix => event => {
                globalThis.__lmDetailsToggleEvents.push([
                  prefix,
                  `${event.oldState}->${event.newState}`,
                  event.isTrusted,
                  event.bubbles,
                  event.cancelable,
                  event.source === null,
                  Object.getPrototypeOf(event) === ToggleEvent.prototype
                ].join(":"));
              };
              details.addEventListener("toggle", record("live"));
              parsed.addEventListener("toggle", record("parser"));
              details.open = true;
              details.removeAttribute("open");
              details.setAttribute("open", "");
              details.open = true;
              const orderFirst = document.createElement("details");
              const orderSecond = document.createElement("details");
              orderFirst.addEventListener("toggle", record("order-first"));
              orderSecond.addEventListener("toggle", record("order-second"));
              orderFirst.open = true;
              orderSecond.open = true;
              orderFirst.open = false;
              return [details.open, parsed.open, __lmDetailsToggleEvents.length].join("|");
            })()
            "#,
        )
        .expect("details toggle event setup should evaluate");

    assert_eq!(before, "true|true|0");
    assert!(
        !vm.has_ready_timeout(),
        "details toggle events must not acquire PageTimer descriptors"
    );
    for expected in 1..=4 {
        assert!(
            vm.run_one_dom_manipulation_task_executor_turn(
                PageDomManipulationTestFamily::ElementToggle,
                &loader,
            )
            .await
            .expect("queued details toggle task should run"),
            "details toggle task {expected} should remain in the production DOM source"
        );
        assert_eq!(
            vm.eval("String(__lmDetailsToggleEvents.length)")
                .expect("details toggle count should evaluate"),
            expected.to_string(),
            "one selected source task must dispatch exactly one toggle event"
        );
    }
    assert!(
        !vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("drained details toggle source should be observable")
    );

    let after = vm
        .eval("__lmDetailsToggleEvents.join('|')")
        .expect("details toggle events should be observable");
    assert_eq!(
        after,
        "parser:closed->open:true:false:false:true:true|live:closed->open:true:false:false:true:true|order-second:closed->open:true:false:false:true:true|order-first:closed->closed:true:false:false:true:true"
    );
}
