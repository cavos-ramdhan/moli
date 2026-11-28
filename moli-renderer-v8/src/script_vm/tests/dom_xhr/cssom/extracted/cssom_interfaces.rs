use super::*;

#[test]
fn cached_import_bearing_link_creates_a_fresh_native_graph_for_each_owner() {
    let mut vm = new_storage_test_vm("https://link-import-cache.test/");
    let stylesheet_url = url::Url::parse("https://link-import-cache.test/shared.css").unwrap();

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  for (const id of ['first-import-link', 'cached-import-link']) {
    const link = document.createElement('link');
    link.id = id;
    link.rel = 'stylesheet';
    link.href = '/shared.css';
    head.appendChild(link);
  }
})()
"#,
    )
    .expect("import-bearing linked stylesheet cache fixture should evaluate");
    let first = cssom_element_handle_by_id(&vm, "first-import-link");
    let cached = cssom_element_handle_by_id(&vm, "cached-import-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        first,
        stylesheet_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "@import './child.css'; .root { color: green; }".to_owned(),
            stylesheet_url.clone(),
        )
        .with_sheet_url(stylesheet_url.clone()),
    );
    assert!(
        vm._context_host
            .borrow_mut()
            .install_cached_linked_stylesheet_for_owner(cached, &stylesheet_url),
        "the second owner should rebind from the URL resource cache"
    );
    vm.apply_pending_stylesheet_source_css_projections();

    let result = vm
        .eval(
            r#"
(() => {
  const first = document.querySelector('#first-import-link').sheet;
  const cached = document.querySelector('#cached-import-link').sheet;
  return [
    first !== null,
    cached !== null,
    first !== cached,
    first.cssRules.length,
    cached.cssRules.length,
    first.cssRules[0] instanceof CSSImportRule,
    cached.cssRules[0] instanceof CSSImportRule,
    first.cssRules[0] !== cached.cssRules[0],
    first.cssRules[0].styleSheet === null,
    cached.cssRules[0].styleSheet === null
  ].join('|');
})()
"#,
        )
        .expect("cached import-bearing stylesheet should retain its native rules");

    assert_eq!(result, "true|true|true|2|2|true|true|true|true|true");
}

#[cfg(feature = "devtools")]
#[test]
fn inline_cssom_mutation_keeps_owner_text_as_input_only() {
    let mut vm = new_storage_test_vm("https://inline-sheet-owner-input.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.id = 'target';
  const style = document.createElement('style');
  style.id = 'owner-input';
  style.textContent = '#target { color: rgb(1, 2, 3); }';
  head.appendChild(style);
  const sheet = style.sheet;
  sheet.cssRules[0].style.color = 'rgb(4, 5, 6)';
  sheet.insertRule('#target { background-color: rgb(7, 8, 9); }');
  return [
    style.textContent,
    sheet.cssRules.length,
    getComputedStyle(target).color,
    getComputedStyle(target).backgroundColor,
  ].join('|');
})()
"#,
        )
        .expect("inline CSSOM mutation should preserve owner input text");

    assert_eq!(
        result,
        "#target { color: rgb(1, 2, 3); }|2|rgb(4, 5, 6)|rgb(7, 8, 9)"
    );
    let owner = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("owner-input")
        .expect("style owner");
    assert_eq!(
        vm._context_host
            .borrow()
            .owner_style_sheet_text(owner)
            .as_deref(),
        Some("#target { color: rgb(1, 2, 3); }")
    );
    assert!(
        vm._context_host
            .borrow()
            .owner_live_stylesheet(owner)
            .is_some_and(|stylesheet| {
                crate::style_engine::StyloStylesheetSource::from_live_stylesheet(&stylesheet)
                    .serialized_css_text()
                    .contains("background-color")
            })
    );
}
