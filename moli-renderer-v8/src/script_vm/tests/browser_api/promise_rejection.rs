use super::*;

#[test]
fn universal_isolated_world_rejection_uses_its_registry_backed_realm() {
    let mut vm = new_storage_test_vm("https://isolated-promise-rejection.test/");
    let context_id = vm
        .create_isolated_world("promise-rejection-universal", true)
        .expect("universal isolated world should be created");

    vm.eval_in_isolated_context(
        context_id,
        r#"
globalThis.__isolatedPromiseRejections = [];
addEventListener("unhandledrejection", event => {
  __isolatedPromiseRejections.push(String(event.reason));
  event.preventDefault();
});
Promise.reject("isolated-owned");
"queued"
"#,
    )
    .expect("isolated rejection setup should evaluate");
    vm.eval_in_isolated_context(context_id, "0")
        .expect("isolated rejection checkpoint should evaluate");

    assert_eq!(
        vm.eval_in_isolated_context(context_id, "JSON.stringify(__isolatedPromiseRejections)",)
            .expect("isolated rejection result should evaluate"),
        r#"["isolated-owned"]"#,
        "strict binding must restore the isolated realm and its Universal registry policy"
    );
}
