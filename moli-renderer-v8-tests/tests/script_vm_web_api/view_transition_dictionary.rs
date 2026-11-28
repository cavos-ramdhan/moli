use super::new_html_fixture;

#[test]
fn view_transition_dictionary_conversion_precedes_active_transition_mutation() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/view-transition-options.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
