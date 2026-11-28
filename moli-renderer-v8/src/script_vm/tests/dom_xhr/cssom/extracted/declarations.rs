use super::*;

#[test]
fn computed_background_images_preserve_url_lists_and_stylesheet_bases() {
    let mut vm = new_storage_html_test_vm("https://background-image-urls.test/page/index.html");
    vm.eval(
        r#"
document.body.innerHTML = '<div id="target"></div>';
for (const name of ['--main-url', '--main-func', '--alt-url', '--alt-func']) {
  CSS.registerProperty({name, syntax: '<url> | none', inherits: false, initialValue: 'none'});
}
for (const name of ['main', 'alt']) {
  const link = document.createElement('link');
  link.id = name;
  link.rel = 'stylesheet';
  link.href = '/' + name + '/style.css';
  document.head.appendChild(link);
}
"#,
    )
    .expect("background image stylesheet setup should evaluate");
    for (id, css) in [
        (
            "main",
            r#"#target {
              --main-url: url(foo.png);
              --main-func: url("foo.png");
              --unreg-main: url(foo.png);
              --multi-url: var(--main-url), var(--alt-url);
              --multi-func: var(--main-func), var(--alt-func);
            }"#,
        ),
        (
            "alt",
            r#"#target {
              --alt-url: url(foo.png);
              --alt-func: url("foo.png");
              --unreg-alt: url(foo.png);
            }"#,
        ),
    ] {
        let sheet_url = url::Url::parse(&format!(
            "https://background-image-urls.test/{id}/style.css"
        ))
        .unwrap();
        let owner = cssom_element_handle_by_id(&vm, id);
        install_linked_stylesheet_for_test(
            &mut vm,
            owner,
            sheet_url.clone(),
            crate::style_engine::StyloStylesheetSource::new(css.to_owned(), sheet_url.clone())
                .with_sheet_url(sheet_url),
        );
    }
    let result = vm.eval(r#"
(() => {
  const target = document.getElementById('target');
  const style = target.style;
  const computed = getComputedStyle(target);
  const url = path => 'url("https://background-image-urls.test/' + path + '")';
  const gradient = 'linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))';
  const images = 'image-set(' + url('page/b.svg') + ' 1dppx, ' + url('page/c.svg') + ' 2dppx)';
  const data = 'url("data:image/png;base64,AA==")';
  const registered = url('main/foo.png') + ', ' + url('alt/foo.png');
  const cases = [
    ['none', 'none', 'none'],
    ['single URL token', 'url(icon.svg)', url('page/icon.svg')],
    ['single URL function', 'url("icon.svg")', url('page/icon.svg')],
    ['single absolute URL', 'url(https://images.test/icon.svg)', 'url("https://images.test/icon.svg")'],
    ['multiple URL tokens', 'url(a.svg), url(b.svg)', url('page/a.svg') + ', ' + url('page/b.svg')],
    ['multiple URL functions', `url("a.svg"), url('b.svg')`, url('page/a.svg') + ', ' + url('page/b.svg')],
    ['URL then none', 'url(a.svg), none', url('page/a.svg') + ', none'],
    ['none then URL', 'none, url(b.svg)', 'none, ' + url('page/b.svg')],
    ['URL then gradient', 'url(a.svg), linear-gradient(red, blue)', url('page/a.svg') + ', ' + gradient],
    ['gradient then URL', 'linear-gradient(red, blue), url(b.svg)', gradient + ', ' + url('page/b.svg')],
    ['URL then image-set', 'url(a.svg), image-set(url(b.svg) 1x, url(c.svg) 2x)', url('page/a.svg') + ', ' + images],
    ['image-set', 'image-set(url(b.svg) 1x, url(c.svg) 2x)', images],
    ['URL then data URL', 'url(a.svg), ' + data, url('page/a.svg') + ', ' + data],
    ['data URL then URL', data + ', url(b.svg)', data + ', ' + url('page/b.svg')],
    ['quoted delimiters', 'url("a,b).svg"), url("c,d.svg")', url('page/a,b).svg') + ', ' + url('page/c,d.svg')],
    ['escaped delimiter', String.raw`url("a\,b.svg"), url(c.svg)`, url('page/a,b.svg') + ', ' + url('page/c.svg')],
    ['registered URL token', 'var(--main-url)', url('main/foo.png')],
    ['registered URL function', 'var(--alt-func)', url('alt/foo.png')],
    ['registered URL list', 'var(--main-url), var(--alt-url)', registered],
    ['registered function list', 'var(--main-func), var(--alt-func)', registered],
    ['unregistered wrapper URL list', 'var(--multi-url)', registered],
    ['unregistered wrapper function list', 'var(--multi-func)', registered],
    ['unregistered URLs', 'var(--unreg-main), var(--unreg-alt)', url('page/foo.png') + ', ' + url('page/foo.png')],
    ['nested registered URLs', 'image-set(var(--main-url) 1x, var(--alt-url) 2x)', 'image-set(' + url('main/foo.png') + ' 1dppx, ' + url('alt/foo.png') + ' 2dppx)']
  ];
  let checks = 0;
  const failures = [];
  const equal = (actual, expected, label) => {
    checks++;
    if (actual !== expected) failures.push({label, actual, expected});
  };
  for (const [label, value, expected] of cases) {
    style.backgroundImage = '';
    style.backgroundImage = value;
    equal(style.backgroundImage !== '', true, label + ': accepted');
    equal(computed.backgroundImage, expected, label + ': computed');
  }
  equal(computed.getPropertyValue('--main-url'), url('main/foo.png'), 'registered main URL');
  equal(computed.getPropertyValue('--alt-url'), url('alt/foo.png'), 'registered alt URL');
  style.backgroundImage = 'var(--multi-url)';
  equal(computed.backgroundImage, registered, 'before base mutation');
  const base = document.createElement('base');
  base.href = '/changed/';
  document.head.appendChild(base);
  equal(computed.backgroundImage, registered, 'registered bases survive document base mutation');
  style.backgroundImage = 'var(--unreg-main), var(--unreg-alt)';
  const changed = url('changed/foo.png') + ', ' + url('changed/foo.png');
  equal(computed.backgroundImage, changed, 'unregistered URLs use the inline declaration base');
  base.remove();
  equal(computed.backgroundImage, changed, 'inline declaration retains its captured base');
  return JSON.stringify({checks, failures});
})()
"#).expect("computed background image URL probe should evaluate");
    let result: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(result["checks"], 54, "{result}");
    assert_eq!(result["failures"], serde_json::json!([]), "{result}");
}

#[test]
fn inline_style_base_side_table_tracks_style_attribute_lifecycle() {
    let mut vm = new_storage_test_vm("https://inline-style-base-lifecycle.test/cssom/page.html");
    let document = vm.document_handle_for_test();
    let initial_base_count = vm.inline_style_base_url_count_for_document_for_test(document);

    let loop_result = vm
        .eval(
            r#"
(() => {
  const body = document.body || document.documentElement || document.appendChild(document.createElement('body'));
  for (let i = 0; i < 25; i++) {
    const elem = document.createElement('div');
    void elem.style;
    body.appendChild(elem);
    getComputedStyle(elem).color;
    elem.remove();
  }
  return 'done';
})()
"#,
        )
        .expect("empty inline style lifecycle probe should evaluate");

    assert_eq!(loop_result, "done");
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(document),
        initial_base_count
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let set_result = vm
        .eval(
            r#"
(() => {
  const body = document.body || document.documentElement || document.appendChild(document.createElement('body'));
  globalThis.__inlineStyleLifecycleTarget = document.createElement('div');
  body.appendChild(globalThis.__inlineStyleLifecycleTarget);
  globalThis.__inlineStyleLifecycleTarget.setAttribute('style', 'background-image: url(./);');
  void globalThis.__inlineStyleLifecycleTarget.style;
  return getComputedStyle(globalThis.__inlineStyleLifecycleTarget).backgroundImage;
})()
"#,
        )
        .expect("inline style base side table setup should evaluate");

    assert_eq!(
        set_result,
        "url(\"https://inline-style-base-lifecycle.test/cssom/\")"
    );
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(document),
        initial_base_count + 1
    );

    let remove_result = vm
        .eval(
            r#"
(() => {
  globalThis.__inlineStyleLifecycleTarget.removeAttribute('style');
  const value = getComputedStyle(globalThis.__inlineStyleLifecycleTarget).backgroundImage;
  globalThis.__inlineStyleLifecycleTarget.remove();
  delete globalThis.__inlineStyleLifecycleTarget;
  return value;
})()
"#,
        )
        .expect("inline style base side table cleanup should evaluate");

    assert_eq!(remove_result, "none");
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(document),
        initial_base_count
    );
}
#[test]
fn inline_style_base_side_table_moves_with_adopted_element_owner_document() {
    let mut vm = new_storage_test_vm("https://inline-style-adopt.test/cssom/page.html");
    let document = vm.document_handle_for_test();
    let initial_base_count = vm.inline_style_base_url_count_for_document_for_test(document);

    let setup_result = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const target = document.createElement('div');
  target.id = 'inline-style-adopt-target';
  body.appendChild(target);
  target.style.backgroundImage = 'url(./asset.png)';
  const before = getComputedStyle(target).backgroundImage;
  const base = document.createElement('base');
  base.href = '/';
  head.appendChild(base);

  globalThis.__inlineStyleAdoptDocument = document.implementation.createHTMLDocument('');
  globalThis.__inlineStyleAdoptTarget = target;
  globalThis.__inlineStyleAdoptDocument.adoptNode(target);
  globalThis.__inlineStyleAdoptDocument.body.appendChild(target);
  return JSON.stringify({
    before,
    ownerIsDetached: target.ownerDocument === globalThis.__inlineStyleAdoptDocument
  });
})()
"#,
        )
        .expect("inline style metadata adoption setup should evaluate");

    assert_eq!(
        setup_result,
        r#"{"before":"url(\"https://inline-style-adopt.test/cssom/asset.png\")","ownerIsDetached":true}"#
    );
    let detached_document =
        cssom_owner_document_handle_for_element_id(&vm, "inline-style-adopt-target");
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(document),
        initial_base_count,
        "active document world must release adopted inline metadata"
    );
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(detached_document),
        1
    );

    let return_result = vm
        .eval(
            r#"
(() => {
  document.body.appendChild(globalThis.__inlineStyleAdoptTarget);
  const after = getComputedStyle(globalThis.__inlineStyleAdoptTarget).backgroundImage;
  const ownerIsActive = globalThis.__inlineStyleAdoptTarget.ownerDocument === document;
  delete globalThis.__inlineStyleAdoptTarget;
  delete globalThis.__inlineStyleAdoptDocument;
  return JSON.stringify({ after, ownerIsActive });
})()
"#,
        )
        .expect("inline style metadata adoption return should evaluate");

    assert_eq!(
        return_result,
        r#"{"after":"url(\"https://inline-style-adopt.test/cssom/asset.png\")","ownerIsActive":true}"#
    );
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(detached_document),
        0,
        "detached document world must release returned inline metadata"
    );
    assert_eq!(
        vm.inline_style_base_url_count_for_document_for_test(document),
        initial_base_count + 1
    );
}

#[tokio::test]
async fn committed_child_xml_inline_style_has_associated_sheet() {
    let mut vm = new_storage_test_vm("https://child-xml-inline-style.test/page.html");

    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.id = 'child-xml-inline-style';
  const markup = `<html xmlns="http://www.w3.org/1999/xhtml">
    <head><style></style></head>
    <body><div id="target" foo="BAR"></div></body>
  </html>`;
  frame.src = 'data:application/xhtml+xml,' + encodeURIComponent(markup);
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("child XML inline style setup should evaluate");
    run_child_navigation_commit_and_host_load_for_test(
        &mut vm,
        "child XML inline style document should commit",
    )
    .await;

    let child_handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handles_in_document_order()[0];
    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .find(|realm| {
            vm.child_frame_realm_store
                .get(&realm.context_id)
                .is_some_and(|record| record.child_handle == child_handle)
        })
        .map(|realm| realm.context_id)
        .expect("committed child XML document should have a default realm");
    assert_eq!(
        vm.eval_in_child_default_context(
            child_context_id,
            r#"
(() => {
  const style = document.getElementsByTagName('style')[0];
  const target = document.getElementById('target');
  const initialSheet = style.sheet;
  const initialRuleCount = initialSheet === null ? -1 : initialSheet.cssRules.length;
  style.textContent = "[foo='bar' i] { visibility: hidden; }";
  return [
    document.contentType,
    initialSheet !== null,
    initialRuleCount,
    style.sheet === initialSheet,
    initialSheet.ownerNode === null,
    style.sheet === null ? -1 : style.sheet.cssRules.length,
    getComputedStyle(target).visibility
  ].join('|');
})()
"#,
        )
        .expect("child XML inline stylesheet should evaluate"),
        "application/xhtml+xml|true|0|false|true|1|hidden"
    );
}

#[test]
fn removing_all_clears_detached_and_rule_declarations() {
    let mut vm = new_parsed_test_vm(
        "https://css-all-removal.test/",
        "<!doctype html><body><iframe id=child></iframe>",
    );
    assert_eq!(vm.eval(include_str!("css_all_removal.js")).unwrap(), "true");
}

#[test]
fn inline_style_sheet_getter_does_not_reparse_unchanged_cssom_source() {
    let mut vm = new_storage_test_vm("https://inline-sheet-getter-cache.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const style = document.createElement('style');
  style.textContent = Array.from(
    { length: 128 },
    (_, index) => `.initial-${index} { color: rgb(${index % 255}, 0, 0); }`
  ).join('\n');
  head.appendChild(style);

  const sheet = style.sheet;
  globalThis.__inlineGetterStyle = style;
  globalThis.__inlineGetterSheet = sheet;
  globalThis.__inlineGetterOwnerText = style.textContent;
  globalThis.__inlineGetterFirstRule = sheet.cssRules[0];
  globalThis.__inlineGetterMiddleRule = sheet.cssRules[64];
})()
"#,
    )
    .expect("inline stylesheet should materialize");

    crate::context_bootstrap::css_stylesheet_runtime::reset_css_style_sheet_rule_sync_count_for_test();
    crate::live_stylesheet::reset_live_stylesheet_css_text_projection_count_for_test();
    crate::style_engine::reset_author_source_text_parse_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  const style = globalThis.__inlineGetterStyle;
  const sheet = globalThis.__inlineGetterSheet;
  for (let index = 0; index < 64; index += 1) {
    const current = style.sheet;
    if (current !== sheet) throw new Error('sheet identity changed');
    current.insertRule(`.inserted-${index} { margin: ${index}px; }`, current.cssRules.length);
  }
  const body = document.body || document.documentElement.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.className = 'inserted-63';
  return [
    sheet.cssRules.length,
    sheet.cssRules[0] === globalThis.__inlineGetterFirstRule,
    sheet.cssRules[64] === globalThis.__inlineGetterMiddleRule,
    sheet.cssRules[191].cssText,
    style.textContent === globalThis.__inlineGetterOwnerText,
    getComputedStyle(target).marginLeft,
  ].join('|');
})()
"#,
        )
        .expect("repeated inline sheet access and insertion should evaluate");

    assert_eq!(
        result,
        "192|true|true|.inserted-63 { margin: 63px; }|true|63px"
    );
    assert_eq!(
        crate::context_bootstrap::css_stylesheet_runtime::css_style_sheet_rule_sync_count_for_test(
        ),
        0,
        "reading the cached inline sheet must not reparse its unchanged CSSOM source"
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_css_text_projection_count_for_test(),
        0,
        "inline CSSOM mutation must not serialize the live sheet for the Stylist"
    );
    assert_eq!(
        crate::style_engine::author_source_text_parse_count_for_test(),
        0,
        "the Stylist must consume the owner CSSOM's live parsed stylesheet"
    );
}
#[test]
fn identical_inline_stylesheets_copy_on_write_without_losing_cssom_identity() {
    let mut vm = new_storage_test_vm("https://inline-sheet-copy-on-write.test/");

    crate::live_stylesheet::reset_live_stylesheet_parse_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.className = 'target nested';
  const css = [
    '.target { color: rgb(1, 2, 3); }',
    '@media screen { .nested { margin-left: 2px; } }',
  ].join('\n');

  const firstOwner = document.createElement('style');
  const secondOwner = document.createElement('style');
  firstOwner.textContent = css;
  secondOwner.textContent = css;
  head.append(firstOwner, secondOwner);

  const firstSheet = firstOwner.sheet;
  const secondSheet = secondOwner.sheet;
  const firstStyleRule = firstSheet.cssRules[0];
  const firstNestedRule = firstSheet.cssRules[1].cssRules[0];
  const secondStyleRule = secondSheet.cssRules[0];
  const secondNestedRule = secondSheet.cssRules[1].cssRules[0];
  firstStyleRule.marker = 'first-style';
  firstNestedRule.marker = 'first-nested';
  secondStyleRule.marker = 'second-style';
  secondNestedRule.marker = 'second-nested';

  firstStyleRule.style.color = 'rgb(4, 5, 6)';
  firstNestedRule.style.marginLeft = '7px';
  firstSheet.insertRule('.first-only { padding-left: 9px; }', firstSheet.cssRules.length);

  secondSheet.disabled = true;
  const firstComputed = getComputedStyle(target);
  const firstResult = [firstComputed.color, firstComputed.marginLeft].join('|');
  firstSheet.disabled = true;
  secondSheet.disabled = false;
  const secondComputed = getComputedStyle(target);
  const secondResult = [secondComputed.color, secondComputed.marginLeft].join('|');

  return JSON.stringify({
    firstResult,
    secondResult,
    firstRuleIdentity:
      firstSheet.cssRules[0] === firstStyleRule &&
      firstStyleRule.marker === 'first-style' &&
      firstSheet.cssRules[1].cssRules[0] === firstNestedRule &&
      firstNestedRule.marker === 'first-nested',
    secondRuleIdentity:
      secondSheet.cssRules[0] === secondStyleRule &&
      secondStyleRule.marker === 'second-style' &&
      secondSheet.cssRules[1].cssRules[0] === secondNestedRule &&
      secondNestedRule.marker === 'second-nested',
    firstLength: firstSheet.cssRules.length,
    secondLength: secondSheet.cssRules.length,
    secondCssText: Array.from(secondSheet.cssRules, rule => rule.cssText).join(' '),
    ownerInputsUnchanged:
      firstOwner.textContent === css && secondOwner.textContent === css,
  });
})()
"#,
        )
        .expect("identical inline stylesheets should copy on first CSSOM mutation");

    assert_eq!(
        result,
        r#"{"firstResult":"rgb(4, 5, 6)|7px","secondResult":"rgb(1, 2, 3)|2px","firstRuleIdentity":true,"secondRuleIdentity":true,"firstLength":3,"secondLength":2,"secondCssText":".target { color: rgb(1, 2, 3); } @media screen {\n  .nested { margin-left: 2px; }\n}","ownerInputsUnchanged":true}"#
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_parse_count_for_test(),
        1,
        "identical inline owners in one author-lock domain should share their initial parse"
    );
}
