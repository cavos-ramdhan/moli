use super::*;

#[test]
fn event_prototype_attributes_use_native_interface_brands_and_private_state() {
    let mut vm = new_storage_html_test_vm("https://event-prototype-webidl.test/");
    vm.eval_json("document.body.innerHTML = '<iframe id=child></iframe>';")
        .unwrap();
    let result = vm
        .eval_json(include_str!("event_prototype_attributes.js"))
        .unwrap();
    assert_eq!(
        result,
        "true",
        "{}",
        vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row=>!row.passed))")
            .unwrap()
    );
    vm.close().unwrap();
}
