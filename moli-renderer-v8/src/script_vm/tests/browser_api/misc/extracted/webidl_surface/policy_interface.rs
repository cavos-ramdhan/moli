use super::*;

#[test]
fn trusted_type_policy_constructor_materializes_with_its_lazy_realm_state() {
    let mut vm = new_storage_html_test_vm("https://trusted-policy-interface-lazy.test/");
    vm.with_default_context_scope(|scope, _| {
        assert!(!crate::context_bootstrap::trusted_types_lazy_state_materialized(scope));
        Ok(())
    })
    .unwrap();
    assert_eq!(vm.eval("typeof TrustedTypePolicy").unwrap(), "function");
    vm.with_default_context_scope(|scope, _| {
        assert!(crate::context_bootstrap::trusted_types_lazy_state_materialized(scope));
        Ok(())
    })
    .unwrap();
    assert_eq!(vm.eval("Object.getPrototypeOf(trustedTypes.createPolicy('lazy-policy', {})) === TrustedTypePolicy.prototype").unwrap(), "true");
}
