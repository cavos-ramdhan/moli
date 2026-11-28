use super::*;

#[test]
fn document_node_factories_use_owner_realm_intrinsics_without_compatibility_prototypes() {
    let mut vm = new_parsed_test_vm(
        "https://document-node-factory-realms.test/",
        "<!doctype html><iframe id=child></iframe>",
    );
    let result = vm
        .eval_json(include_str!("fixtures/document-node-factory-realms.js"))
        .expect("Document node factory matrix should complete");
    assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "880");
    assert_eq!(
        result,
        "true",
        "{}",
        vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
            .unwrap(),
    );
    vm.close().unwrap();
}
