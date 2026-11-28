use super::*;

#[test]
fn css_computed_map_enumeration_uses_native_declarations_across_all_iterators() {
    let mut vm = new_parsed_test_vm(
        "https://computed-map-enumeration.test/",
        "<!doctype html><body><iframe id=child></iframe>",
    );
    assert_eq!(
        vm.eval(include_str!("css_computed_map_enumeration.js"))
            .unwrap(),
        "true"
    );
}
