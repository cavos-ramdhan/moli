use super::*;

#[test]
fn webidl_callback_execution_preserves_api_exception_policies() {
    let mut vm = new_storage_test_vm("https://webidl-callback-execution.test/");
    let source = format!(
        "({}).then(result => globalThis.__callbackExecutionResult = result, error => globalThis.__callbackExecutionResult = {{ error: String(error) }});",
        include_str!("../../../tests/fixtures/webidl-callback-execution.js"),
    );
    vm.eval(&source)
        .expect("queue shared callback policy probe");
    assert_eq!(
        vm.eval("JSON.stringify(__callbackExecutionResult)")
            .unwrap(),
        r#"{"policyThrow":true,"policyConversionThrow":true,"streamThrow":true,"streamConversionThrow":true,"notifications":["microtask"]}"#,
    );
}

#[test]
fn window_queue_microtask_separates_target_and_callback_realms() {
    let mut vm = new_storage_test_vm("https://queue-microtask-realms.test/");
    vm.eval(
        r#"
(() => {
  const root =
    document.documentElement ||
    document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__queueMicrotaskFrame = frame;
  globalThis.__queueMicrotaskRealmEvents = [];
})()
"#,
    )
    .expect("queueMicrotask child Realm setup should evaluate");
    materialize_single_child_default_realm_for_test(&mut vm, "queueMicrotask child Realm setup");

    vm.eval(
        r#"
(() => {
  const child = __queueMicrotaskFrame.contentWindow;
  child.onerror = child.Function(
    "message",
    "source",
    "line",
    "column",
    "error",
    `parent.__queueMicrotaskRealmEvents.push(
       "child-error:" + (error && error.message)
     );
     return true;`
  );
  onerror = () => {
    __queueMicrotaskRealmEvents.push("wrong-parent-error");
    return true;
  };

  const parentCallback = function() {
    "use strict";
    __queueMicrotaskRealmEvents.push(
      `parent-callback:${globalThis === window}:${this === undefined}:${arguments.length}`
    );
  };
  const childThrow = child.Function(
    `"use strict";
     parent.__queueMicrotaskRealmEvents.push(
       "child-callback:" + (globalThis === parent.__queueMicrotaskFrame.contentWindow)
     );
     throw new Error("child-microtask");
    `
  );

  child.queueMicrotask(parentCallback);
  queueMicrotask(childThrow);
})()
"#,
    )
    .expect("cross-Realm queueMicrotask callbacks should queue");

    assert_eq!(
        vm.eval("JSON.stringify(__queueMicrotaskRealmEvents)")
            .expect("cross-Realm queueMicrotask callbacks should settle"),
        r#"["parent-callback:true:true:0","child-callback:true","child-error:child-microtask"]"#
    );

    vm.eval(
        r#"
(() => {
  const frame = __queueMicrotaskFrame;
  const child = frame.contentWindow;
  const retiredCallback = child.Function(
    `parent.__queueMicrotaskRealmEvents.push("retired-callback-ran");`
  );
  queueMicrotask(retiredCallback);
  child.queueMicrotask(() => {
    __queueMicrotaskRealmEvents.push("live-callback-after-target-retirement");
  });
  frame.remove();
})()
"#,
    )
    .expect("queueMicrotask retirement callbacks should queue");

    assert_eq!(
        vm.eval("JSON.stringify(__queueMicrotaskRealmEvents)")
            .expect("queueMicrotask retirement callbacks should settle"),
        r#"["parent-callback:true:true:0","child-callback:true","child-error:child-microtask","live-callback-after-target-retirement"]"#
    );
}
