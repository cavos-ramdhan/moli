use super::new_html_fixture;

#[test]
fn navigation_event_dictionaries_validate_required_native_payloads_before_state() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/navigation-event-dictionary.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
