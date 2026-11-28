use super::*;

#[test]
fn loaded_font_face_promise_can_be_observed_after_native_completion() {
    let mut vm = new_storage_test_vm("https://font-promises.test/");
    let data = fixture_font_url().split_once(',').unwrap().1.to_owned();
    vm.eval(&format!(
        r#"
globalThis.face = new FontFace('Binary', Uint8Array.from(atob('{data}'), c => c.charCodeAt(0)));
globalThis.result = [];
face.loaded.then(value => result.push(value === face, face.load() === face.loaded));
"#
    ))
    .unwrap();
    assert_eq!(vm.eval("JSON.stringify(result)").unwrap(), "[true,true]");
}
