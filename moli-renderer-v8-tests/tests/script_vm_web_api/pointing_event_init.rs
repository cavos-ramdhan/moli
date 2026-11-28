use super::new_html_fixture;

#[test]
fn pointing_events_convert_inherited_dictionaries_and_interface_sequences_once() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/pointing-event-dictionaries.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
