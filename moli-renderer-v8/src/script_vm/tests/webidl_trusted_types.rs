use super::*;

#[tokio::test]
async fn trusted_type_policy_callbacks_use_and_retire_with_the_exact_callback_realm() {
    let mut vm = new_storage_test_vm("https://trusted-types-callback-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__trustedTypesCallbackFrame = frame;
})()
"#,
    )
    .expect("Trusted Types callback child Realm setup should evaluate");
    assert_initial_about_blank_child_completed_synchronously_for_test(
        &mut vm,
        "Trusted Types callback child Realm setup",
    )
    .await;
    let _ = materialize_single_child_default_realm_for_test(
        &mut vm,
        "Trusted Types callback child Realm setup",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const frame = __trustedTypesCallbackFrame;
  const child = frame.contentWindow;
  child.__trustedTypesCallbackMarker = "child";
  child.__trustedTypesCallbackCalls = 0;
  const callback = child.Function(`
    return function(input) {
      "use strict";
      globalThis.__trustedTypesCallbackCalls += 1;
      const receiver = this === undefined;
      return {
        toString() {
          return [
            globalThis.__trustedTypesCallbackMarker,
            receiver,
            input
          ].join(":");
        }
      };
    };
  `)();
  const policy = trustedTypes.createPolicy("cross-realm", {
    createHTML: callback
  });
  const before = String(policy.createHTML("before"));

  const marker = new child.Error("callback-realm-error");
  const throwing = trustedTypes.createPolicy("cross-realm-throw", {
    createHTML: child.Function("marker", `
      return function() {
        "use strict";
        throw marker;
      };
    `)(marker)
  });
  let thrownIdentity = false;
  let thrownRealm = false;
  try {
    throwing.createHTML("throw");
  } catch (error) {
    thrownIdentity = error === marker;
    thrownRealm = error instanceof child.Error;
  }

  frame.remove();
  let retiredError = "none";
  try {
    policy.createHTML("after");
  } catch (error) {
    retiredError = error && error.name;
  }
  return JSON.stringify({
    before,
    thrownIdentity,
    thrownRealm,
    retiredError,
    callbackCalls: child.__trustedTypesCallbackCalls,
    detached: frame.contentWindow === null
  });
})()
"#,
        )
        .expect("Trusted Types callback Realm/retirement probe should evaluate");

    assert_eq!(
        result,
        r#"{"before":"child:true:before","thrownIdentity":true,"thrownRealm":true,"retiredError":"Error","callbackCalls":1,"detached":true}"#
    );
}
