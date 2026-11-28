use super::*;

#[test]
fn legacy_window_objects_preserve_association_brand_and_replaceability() {
    let mut vm = new_parsed_test_vm(
        "https://legacy-window.test/",
        "<!doctype html><body></body>",
    );
    let result = vm
        .eval_json(include_str!("window_legacy_objects.js"))
        .expect("legacy Window objects should preserve native identity and Web IDL semantics");
    assert_eq!(result, "true");
    vm.close().unwrap();
}
