use super::*;

#[test]
fn network_document_cookie_rejects_opaque_origin_after_value_conversion() {
    for opaque in [false, true] {
        let mut vm = new_storage_test_vm("https://opaque-cookie.test/document");
        if opaque {
            vm.set_main_navigation_policy_container(
                crate::document_runtime::DocumentPolicyContainer {
                    response_content_security_policies: vec!["sandbox allow-scripts".into()],
                    ..Default::default()
                },
            );
        }
        let result = vm
            .eval(
                r#"JSON.stringify((() => {
            const probe = operation => {
                try { operation(); return ['allowed', true]; }
                catch (error) { return [error.name, error instanceof DOMException]; }
            };
            let converted = 0;
            const read = probe(() => document.cookie);
            const write = probe(() => {
                document.cookie = {toString() { ++converted; return 'opaque_cookie_probe=1'; }};
            });
            return {origin, read, write, converted};
        })())"#,
            )
            .unwrap();
        let outcome = if opaque { "SecurityError" } else { "allowed" };
        let expected = serde_json::json!({
            "origin":if opaque {"null"} else {"https://opaque-cookie.test"},
            "read":[outcome,true], "write":[outcome,true], "converted":1,
        });
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&result).unwrap(),
            expected
        );
    }
}
