use super::new_html_fixture;

#[test]
fn font_face_event_converts_interfaces_during_iteration_before_freezing_the_snapshot() {
    let mut vm = new_html_fixture();
    assert_eq!(
        vm.eval_json(include_str!("fixtures/font-face-event-dictionary.js"))
            .unwrap(),
        "true"
    );
    // Keep the existing native getter's array identity while migrating input.
    assert_eq!(vm.eval_json("(() => {const event=new FontFaceSetLoadEvent('audit'); return event.fontfaces===event.fontfaces;})()").unwrap(), "true");
    vm.close().unwrap();
}
