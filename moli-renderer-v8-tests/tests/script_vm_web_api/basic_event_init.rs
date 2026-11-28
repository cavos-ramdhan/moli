use super::new_html_fixture;

#[test]
fn event_and_ui_subclass_dictionaries_convert_before_initializing_state() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/event-dictionary-conversion.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
