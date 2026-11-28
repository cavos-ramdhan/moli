use super::*;

#[test]
fn document_clone_preserves_inherited_about_base_url_for_relative_base_elements() {
    let mut vm = new_parsed_test_vm(
        "https://document-clone-about-base.test/path/page.html",
        "<!doctype html><head><base href='https://inherited.test/dir/page.html'></head><body><iframe id='source'></iframe>",
    );
    materialize_single_child_default_realm_for_test(&mut vm, "about base URL clone source");
    let result = vm
        .eval(
            r#"
(() => {
  const source = document.getElementById('source').contentDocument;
  const sourceBase = source.createElement('base');
  sourceBase.href = 'https://cdn.example/assets/';
  source.head.appendChild(sourceBase);
  const results = [];
  for (const deep of [false, true]) {
    const clone = source.cloneNode(deep);
    const initialBase = clone.baseURI;
    if (deep) clone.querySelector('base').remove();
    const base = clone.createElement('base');
    base.href = 'fonts/';
    (clone.head || clone).appendChild(base);
    const relativeBase = clone.baseURI;
    const anchor = clone.createElement('a');
    anchor.href = 'icon.svg';
    const anchorURL = anchor.href;
    const repeated = clone.cloneNode(false);
    const repeatedBase = repeated.createElement('base');
    repeatedBase.href = 'images/';
    repeated.appendChild(repeatedBase);
    const repeatedRelativeBase = repeated.baseURI;
    repeatedBase.remove();
    base.remove();
    results.push([source.URL, initialBase, relativeBase, anchorURL,
      repeatedRelativeBase, repeated.baseURI, clone.baseURI]);
  }
  return JSON.stringify(results);
})()
"#,
        )
        .expect(
            "about base URL and computed override should survive document cloning independently",
        );
    let row = r#"["about:blank","https://cdn.example/assets/","https://inherited.test/dir/fonts/","https://inherited.test/dir/fonts/icon.svg","https://inherited.test/dir/images/","https://inherited.test/dir/fonts/","https://cdn.example/assets/"]"#;
    assert_eq!(result, format!("[{row},{row}]"));
}
