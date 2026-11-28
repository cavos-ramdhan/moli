use super::new_html_fixture;

#[test]
fn notification_constructor_converts_complete_options_before_materialization() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/notification-options-dictionary.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
