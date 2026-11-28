use super::new_html_fixture;

#[test]
fn value_event_dictionaries_convert_inherited_members_before_payload_state() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/value-event-dictionary.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
