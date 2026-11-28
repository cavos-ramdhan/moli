use super::new_html_fixture;

#[test]
fn rtc_constructor_dictionaries_convert_once_and_preserve_v8_strings() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/rtc-constructor-dictionaries.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}
