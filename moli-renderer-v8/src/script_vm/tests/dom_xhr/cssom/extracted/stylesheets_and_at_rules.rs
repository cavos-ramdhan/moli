use super::*;

#[test]
fn linked_stylesheet_sheet_getter_uses_captured_request_url() {
    let mut vm = new_storage_test_vm("https://cssom-linked-base.test/page/index.html");
    let stylesheet_url = url::Url::parse("https://cssom-linked-base.test/base/app.css").unwrap();
    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const base = document.createElement('base');
  base.href = 'https://cssom-linked-base.test/base/';
  head.appendChild(base);

  const link = document.createElement('link');
  link.id = 'captured-request-link';
  link.rel = 'stylesheet';
  link.href = 'app.css';
  head.appendChild(link);
  return link.href;
})()
"#,
    )
    .expect("linked stylesheet setup should evaluate");
    let link = cssom_element_handle_by_id(&vm, "captured-request-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        stylesheet_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "body { color: rgb(1, 2, 3); }".to_owned(),
            stylesheet_url.clone(),
        )
        .with_sheet_url(stylesheet_url),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const link = document.getElementById('captured-request-link');
  document.querySelector('base').href = 'https://cssom-linked-base.test/theme/';
  return [
    link.href,
    link.sheet.href,
    link.sheet.cssRules.length,
    link.sheet.cssRules[0].cssText
  ].join('|');
})()
"#,
        )
        .expect("captured linked stylesheet source should evaluate");

    assert_eq!(
        result,
        "https://cssom-linked-base.test/theme/app.css|https://cssom-linked-base.test/base/app.css|1|body { color: rgb(1, 2, 3); }"
    );
}
#[test]
fn linked_stylesheet_resource_parse_is_shared_but_owner_mutation_is_copy_on_write() {
    let mut vm = new_storage_test_vm("https://linked-sheet-copy-on-write.test/page.html");
    let stylesheet_url =
        url::Url::parse("https://linked-sheet-copy-on-write.test/shared.css").unwrap();
    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  for (const id of ['first-link', 'second-link']) {
    const link = document.createElement('link');
    link.id = id;
    link.rel = 'stylesheet';
    link.href = '/shared.css';
    head.appendChild(link);
  }
  const target = document.createElement('div');
  target.className = 'shared-target';
  body.appendChild(target);
})()
"#,
    )
    .expect("linked stylesheet COW setup should evaluate");
    let first = cssom_element_handle_by_id(&vm, "first-link");
    let second = cssom_element_handle_by_id(&vm, "second-link");

    crate::live_stylesheet::reset_live_stylesheet_parse_count_for_test();
    crate::style_engine::reset_author_source_text_parse_count_for_test();
    let prepared = vm
        ._context_host
        .borrow()
        .prepare_linked_stylesheet_resource(
            first,
            ".shared-target { color: rgb(1, 2, 3); margin-left: 2px; }",
            stylesheet_url.clone(),
            stylesheet_url.clone(),
            true,
            None,
        )
        .expect("connected link should prepare a resource source");
    {
        let mut host = vm._context_host.borrow_mut();
        host.install_linked_stylesheet(
            crate::document_runtime::InstallLinkedStylesheet::from_prepared(
                first,
                stylesheet_url.clone(),
                prepared.clone(),
            ),
        );
        host.install_linked_stylesheet(
            crate::document_runtime::InstallLinkedStylesheet::from_prepared(
                second,
                stylesheet_url.clone(),
                prepared,
            ),
        );
    }
    vm.apply_pending_stylesheet_source_css_projections();

    let result = vm
        .eval(
            r#"
(() => {
  const firstLink = document.getElementById('first-link');
  const secondLink = document.getElementById('second-link');
  const target = document.querySelector('.shared-target');
  const firstSheet = firstLink.sheet;
  const secondSheet = secondLink.sheet;
  const firstRule = firstSheet.cssRules[0];
  const secondRule = secondSheet.cssRules[0];
  firstRule.marker = 'first';
  secondRule.marker = 'second';

  firstRule.style.color = 'rgb(4, 5, 6)';
  firstRule.style.marginLeft = '7px';
  const isolated = [
    firstRule.cssText,
    secondRule.cssText,
    firstRule.marker,
    secondRule.marker,
  ];

  secondLink.disabled = true;
  const firstComputed = getComputedStyle(target);
  const firstResult = [firstComputed.color, firstComputed.marginLeft].join('|');
  const detachedSecond = secondSheet.ownerNode === null;
  secondLink.disabled = false;
  const reboundSheet = secondLink.sheet;
  const reboundComputed = getComputedStyle(target);

  return JSON.stringify({
    distinctSheets: firstSheet !== secondSheet,
    distinctRules: firstRule !== secondRule,
    isolated,
    firstResult,
    detachedSecond,
    reboundIsNew: reboundSheet !== secondSheet && reboundSheet.ownerNode === secondLink,
    reboundRule: reboundSheet.cssRules[0].cssText,
    reboundResult: [reboundComputed.color, reboundComputed.marginLeft].join('|'),
  });
})()
"#,
        )
        .expect("linked stylesheet owners should remain isolated after mutation");

    assert_eq!(
        result,
        r#"{"distinctSheets":true,"distinctRules":true,"isolated":[".shared-target { color: rgb(4, 5, 6); margin-left: 7px; }",".shared-target { color: rgb(1, 2, 3); margin-left: 2px; }","first","second"],"firstResult":"rgb(4, 5, 6)|7px","detachedSecond":true,"reboundIsNew":true,"reboundRule":".shared-target { color: rgb(1, 2, 3); margin-left: 2px; }","reboundResult":"rgb(1, 2, 3)|2px"}"#
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_parse_count_for_test(),
        1,
        "one linked response must create one parsed template across owner clients and cache rebinds"
    );
    assert_eq!(
        crate::style_engine::author_source_text_parse_count_for_test(),
        0,
        "linked owner cascade must consume the live parsed stylesheet"
    );
}
#[test]
fn linked_stylesheet_response_replacement_detaches_the_previous_live_wrapper() {
    let mut vm = new_storage_test_vm("https://linked-sheet-replacement.test/page.html");
    let stylesheet_url = url::Url::parse("https://linked-sheet-replacement.test/app.css").unwrap();
    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const link = document.createElement('link');
  link.id = 'replacement-link';
  link.rel = 'stylesheet';
  link.href = '/app.css';
  head.appendChild(link);
  const target = document.createElement('div');
  target.className = 'replacement-target';
  body.appendChild(target);
})()
"#,
    )
    .expect("linked replacement setup should evaluate");
    let link = cssom_element_handle_by_id(&vm, "replacement-link");

    for css_text in [
        ".replacement-target { color: rgb(1, 2, 3); }",
        ".replacement-target { color: rgb(4, 5, 6); }",
    ] {
        let prepared = vm
            ._context_host
            .borrow()
            .prepare_linked_stylesheet_resource(
                link,
                css_text,
                stylesheet_url.clone(),
                stylesheet_url.clone(),
                true,
                None,
            )
            .expect("connected link should prepare replacement resource");
        vm._context_host.borrow_mut().install_linked_stylesheet(
            crate::document_runtime::InstallLinkedStylesheet::from_prepared(
                link,
                stylesheet_url.clone(),
                prepared,
            ),
        );
        vm.apply_pending_stylesheet_source_css_projections();
        if css_text.contains("1, 2, 3") {
            vm.eval(
                r#"
globalThis.__oldLinkedSheet = document.getElementById('replacement-link').sheet;
globalThis.__oldLinkedRule = globalThis.__oldLinkedSheet.cssRules[0];
globalThis.__oldLinkedRule.marker = 'retained';
"#,
            )
            .expect("old linked wrapper should materialize");
        }
    }

    let result = vm
        .eval(
            r#"
(() => {
  const link = document.getElementById('replacement-link');
  const target = document.querySelector('.replacement-target');
  const currentSheet = link.sheet;
  const beforeDetachedMutation = getComputedStyle(target).color;
  globalThis.__oldLinkedRule.style.color = 'rgb(7, 8, 9)';
  const afterDetachedMutation = getComputedStyle(target).color;
  return [
    currentSheet !== globalThis.__oldLinkedSheet,
    globalThis.__oldLinkedSheet.ownerNode === null,
    currentSheet.ownerNode === link,
    globalThis.__oldLinkedRule.marker,
    currentSheet.cssRules[0].cssText,
    beforeDetachedMutation,
    afterDetachedMutation,
  ].join('|');
})()
"#,
        )
        .expect("replacement linked wrapper should own current cascade state");

    assert_eq!(
        result,
        "true|true|true|retained|.replacement-target { color: rgb(4, 5, 6); }|rgb(4, 5, 6)|rgb(4, 5, 6)"
    );
}
#[test]
fn alternate_stylesheet_requires_non_empty_title_for_sheet_and_activation() {
    let mut vm = new_storage_test_vm("https://alternate-stylesheet-title.test/page.html");
    let invalid_url =
        url::Url::parse("https://alternate-stylesheet-title.test/invalid.css").unwrap();
    let valid_url = url::Url::parse("https://alternate-stylesheet-title.test/valid.css").unwrap();

    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));

  const invalid = document.createElement('link');
  invalid.id = 'invalid-alternate';
  invalid.rel = 'alternate stylesheet';
  invalid.title = '';
  invalid.href = '/invalid.css';
  head.appendChild(invalid);
  invalid.disabled = true;
  invalid.disabled = false;

  const valid = document.createElement('link');
  valid.id = 'valid-alternate';
  valid.rel = 'alternate stylesheet';
  valid.title = 'contrast';
  valid.href = '/valid.css';
  head.appendChild(valid);

  const target = document.createElement('div');
  target.className = 'alternate-target';
  body.appendChild(target);
})()
"#,
    )
    .expect("alternate stylesheet title setup should evaluate");

    let invalid = cssom_element_handle_by_id(&vm, "invalid-alternate");
    install_linked_stylesheet_for_test(
        &mut vm,
        invalid,
        invalid_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            ".alternate-target { color: rgb(1, 2, 3); }".to_owned(),
            invalid_url.clone(),
        )
        .with_sheet_url(invalid_url),
    );
    let valid = cssom_element_handle_by_id(&vm, "valid-alternate");
    install_linked_stylesheet_for_test(
        &mut vm,
        valid,
        valid_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            ".alternate-target { background: rgb(4, 5, 6); }".to_owned(),
            valid_url.clone(),
        )
        .with_sheet_url(valid_url),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const invalid = document.getElementById('invalid-alternate');
  const valid = document.getElementById('valid-alternate');
  const target = document.querySelector('.alternate-target');
  const initialColor = getComputedStyle(target).color;
  const validSheet = valid.sheet;
  const invalidInitialNull = invalid.sheet === null;
  valid.title = 'contrast-updated';
  const validSheetPreserved = valid.sheet === validSheet && validSheet.title === 'contrast-updated';

  invalid.title = 'enabled';
  const enabledSheet = invalid.sheet;
  const enabledSheetBound = enabledSheet instanceof CSSStyleSheet && enabledSheet.ownerNode === invalid;
  const enabledColor = getComputedStyle(target).color;

  invalid.title = '';
  return JSON.stringify({
    invalidInitialNull,
    validSheet: validSheet instanceof CSSStyleSheet && validSheet.ownerNode === valid,
    validSheetPreserved,
    initialColor,
    enabledSheet: enabledSheetBound,
    enabledColor,
    clearedSheet: invalid.sheet === null && enabledSheet.ownerNode === null,
    clearedColor: getComputedStyle(target).color
  });
})()
"#,
        )
        .expect("alternate stylesheet title transitions should evaluate");

    assert_eq!(
        result,
        r#"{"invalidInitialNull":true,"validSheet":true,"validSheetPreserved":true,"initialColor":"rgb(0, 0, 0)","enabledSheet":true,"enabledColor":"rgb(1, 2, 3)","clearedSheet":true,"clearedColor":"rgb(0, 0, 0)"}"#
    );
}
#[test]
fn linked_stylesheet_origin_clean_controls_cssom_rule_access() {
    let mut vm = new_storage_test_vm("https://cssom-origin-clean.test/page.html");
    let stylesheet_url = url::Url::parse("https://cdn.cssom-origin-clean.test/app.css").unwrap();
    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const link = document.createElement('link');
  link.id = 'origin-clean-link';
  link.rel = 'stylesheet';
  link.href = 'https://cdn.cssom-origin-clean.test/app.css';
  head.appendChild(link);
  const target = document.createElement('div');
  target.className = 'target';
  body.appendChild(target);
})()
"#,
    )
    .expect("origin-clean linked stylesheet setup should evaluate");
    let link = cssom_element_handle_by_id(&vm, "origin-clean-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        stylesheet_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            ".target { color: rgb(4, 5, 6); }".to_owned(),
            stylesheet_url.clone(),
        )
        .with_sheet_url(stylesheet_url)
        .with_origin_clean(false),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const probe = callback => {
    try {
      callback();
      return 'ok';
    } catch (error) {
      return `${error.name}:${error instanceof DOMException}`;
    }
  };
  const link = document.getElementById('origin-clean-link');
  const target = document.querySelector('.target');
  const sheet = link.sheet;
  return [
    sheet !== null,
    getComputedStyle(target).color,
    probe(() => sheet.cssRules.length),
    probe(() => sheet.insertRule('.x { color: red; }', 0)),
    probe(() => sheet.deleteRule(0))
  ].join('|');
})()
"#,
        )
        .expect("linked stylesheet origin-clean CSSOM probe should evaluate");

    assert_eq!(
        result,
        "true|rgb(4, 5, 6)|SecurityError:true|SecurityError:true|SecurityError:true"
    );
}
#[test]
fn element_stylesheet_cache_ignores_reflection_and_spoofing() {
    let mut vm = new_storage_test_vm("https://stylesheet-cache-private-slot.test/");
    let linked_url =
        url::Url::parse("data:text/css,.linkreal%20%7B%20color%3A%20rgb(4%2C%205%2C%206)%3B%20%7D")
            .unwrap();

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const internal = '__moliStyleSheet';
  const internalNames = object => Object.getOwnPropertyNames(object)
    .filter(name => name.startsWith(internal))
    .sort()
    .join(',');

  const style = document.createElement('style');
  style.textContent = '.real { color: rgb(1, 2, 3); }';
  head.appendChild(style);
  const styleInitialNames = internalNames(style);
  const stylePrototypeSheet = new CSSStyleSheet();
  stylePrototypeSheet.replaceSync('.proto { color: red; }');
  const styleOwnSheet = new CSSStyleSheet();
  styleOwnSheet.replaceSync('.own { color: blue; }');
  Object.getPrototypeOf(style)[internal] = stylePrototypeSheet;
  style[internal] = styleOwnSheet;
  const styleSheet = style.sheet;
  const styleSheetAfter = style.sheet;

  const link = document.createElement('link');
  link.id = 'private-slot-link';
  link.rel = 'stylesheet';
  link.href = 'data:text/css,.linkreal%20%7B%20color%3A%20rgb(4%2C%205%2C%206)%3B%20%7D';
  head.appendChild(link);
  const linkInitialNames = internalNames(link);
  const linkPrototypeSheet = new CSSStyleSheet();
  linkPrototypeSheet.replaceSync('.linkproto { color: red; }');
  const linkOwnSheet = new CSSStyleSheet();
  linkOwnSheet.replaceSync('.linkown { color: blue; }');
  Object.getPrototypeOf(link)[internal] = linkPrototypeSheet;
  link[internal] = linkOwnSheet;

  globalThis.__styleSheetPrivateSlotProbe = {
    internal,
    internalNames,
    style,
    styleInitialNames,
    stylePrototypeSheet,
    styleOwnSheet,
    styleSheet,
    styleSheetAfter,
    link,
    linkInitialNames,
    linkPrototypeSheet,
    linkOwnSheet
  };
})()
"#,
    )
    .expect("element stylesheet cache setup should evaluate");
    let link = cssom_element_handle_by_id(&vm, "private-slot-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        linked_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            ".linkreal { color: rgb(4, 5, 6); }".to_owned(),
            linked_url.clone(),
        )
        .with_sheet_url(linked_url),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const {
    internal,
    internalNames,
    style,
    styleInitialNames,
    stylePrototypeSheet,
    styleOwnSheet,
    styleSheet,
    styleSheetAfter,
    link,
    linkInitialNames,
    linkPrototypeSheet,
    linkOwnSheet
  } = globalThis.__styleSheetPrivateSlotProbe;
  delete globalThis.__styleSheetPrivateSlotProbe;
  const linkSheet = link.sheet;
  link.disabled = true;
  const ownerCleared = linkSheet.ownerNode === null;
  link.disabled = false;
  const replacementLinkSheet = link.sheet;
  const oldOwnerStayedCleared = linkSheet.ownerNode === null;

  return JSON.stringify({
    styleInitialNames,
    styleSpoofedNames: internalNames(style),
    stylePublicSpoof: style[internal] === styleOwnSheet,
    styleReturnedReal: styleSheet !== styleOwnSheet && styleSheet !== stylePrototypeSheet,
    styleStable: styleSheetAfter === styleSheet,
    styleRule: styleSheet.cssRules[0].cssText,
    linkInitialNames,
    linkSpoofedNames: internalNames(link),
    linkPublicSpoof: link[internal] === linkOwnSheet,
    linkReturnedReal: linkSheet !== linkOwnSheet && linkSheet !== linkPrototypeSheet,
    linkUnavailableWhileReloading: link.sheet === null,
    linkReplacementCreated: replacementLinkSheet !== linkSheet && replacementLinkSheet.ownerNode === link,
    linkRule: linkSheet.cssRules[0].cssText,
    ownerCleared,
    oldOwnerStayedCleared
  });
})()
"#,
        )
        .expect("element stylesheet cache should ignore public spoofing");

    assert_eq!(
        result,
        r#"{"styleInitialNames":"","styleSpoofedNames":"__moliStyleSheet","stylePublicSpoof":true,"styleReturnedReal":true,"styleStable":true,"styleRule":".real { color: rgb(1, 2, 3); }","linkInitialNames":"","linkSpoofedNames":"__moliStyleSheet","linkPublicSpoof":true,"linkReturnedReal":true,"linkUnavailableWhileReloading":false,"linkReplacementCreated":true,"linkRule":".linkreal { color: rgb(4, 5, 6); }","ownerCleared":true,"oldOwnerStayedCleared":true}"#
    );
}

#[test]
fn constructed_stylesheet_replacement_retires_rule_wrappers_without_rebinding() {
    let mut vm = new_storage_test_vm("https://css-constructed-replace-rule-identity.test/");

    crate::context_bootstrap::css_stylesheet_runtime::reset_detached_rule_mutation_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  const sheet = new CSSStyleSheet();
  const source = '@media screen { .same { color: red; } }';
  sheet.replaceSync(source);
  const oldMedia = sheet.cssRules[0];
  const oldRule = oldMedia.cssRules[0];
  oldMedia.expando = 'media';
  oldRule.expando = 'rule';

  sheet.replaceSync(source);
  oldRule.style.color = 'blue';
  oldMedia.insertRule('.old-only { color: green; }');

  return JSON.stringify({
    sameMedia: oldMedia === sheet.cssRules[0],
    sameRule: oldRule === sheet.cssRules[0].cssRules[0],
    mediaParent: oldMedia.parentStyleSheet === sheet,
    ruleParent: oldRule.parentStyleSheet === sheet,
    parentRule: oldRule.parentRule === oldMedia,
    oldLength: oldMedia.cssRules.length,
    oldText: oldMedia.cssText,
    currentText: sheet.cssRules[0].cssText,
    mediaExpando: oldMedia.expando,
    ruleExpando: oldRule.expando,
  });
})()
"#,
        )
        .expect("replaceSync should retire the previous native rule tree");

    assert_eq!(
        result,
        r#"{"sameMedia":false,"sameRule":false,"mediaParent":true,"ruleParent":true,"parentRule":true,"oldLength":2,"oldText":"@media screen {\n  .old-only { color: green; }\n  .same { color: blue; }\n}","currentText":"@media screen {\n  .same { color: red; }\n}","mediaExpando":"media","ruleExpando":"rule"}"#
    );
    assert_eq!(
        crate::context_bootstrap::css_stylesheet_runtime::detached_rule_mutation_count_for_test(),
        1
    );
}

#[test]
fn unadopted_constructed_stylesheet_mutations_do_not_resync_document_stylesheets() {
    let mut vm = new_storage_test_vm("https://unadopted-constructed-sheet-sync.test/");
    let document = vm.document_handle_for_test();

    let generation_before = vm.computed_style_cache_generation_for_document_for_test(document);
    let result = vm
        .eval(
            r#"
(() => {
  const untouched = document.adoptedStyleSheets.length;
  const sheet = new CSSStyleSheet();
  sheet.replaceSync('body { color: rgb(1, 2, 3); }');
  sheet.insertRule('main { color: rgb(4, 5, 6); }', sheet.cssRules.length);
  sheet.disabled = true;
  sheet.disabled = false;
  return `${untouched}|${document.adoptedStyleSheets.length}|${sheet.cssRules.length}`;
})()
"#,
        )
        .expect("unadopted constructed stylesheet mutations should evaluate");

    assert_eq!(result, "0|0|2");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before
    );
}
#[test]
fn adopted_constructed_stylesheet_noop_syncs_preserve_style_generation() {
    let mut vm = new_storage_test_vm("https://adopted-constructed-sheet-noop-sync.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.id = 'target';
  const sheet = new CSSStyleSheet();
  sheet.replaceSync('#target { color: rgb(1, 2, 3); }');
  document.adoptedStyleSheets = [sheet];
  globalThis.__noopSyncSheet = sheet;
  globalThis.__noopSyncStyle = getComputedStyle(target);
  return globalThis.__noopSyncStyle.color;
})()
"#,
        )
        .expect("adopted constructed stylesheet setup should evaluate");
    assert_eq!(initial, "rgb(1, 2, 3)");
    let generation_after_setup = vm.computed_style_cache_generation_for_document_for_test(document);

    let result = vm
        .eval(
            r#"
(() => {
  globalThis.__noopSyncSheet.disabled = false;
  const first = globalThis.__noopSyncStyle.color;
  globalThis.__noopSyncSheet.disabled = false;
  const second = globalThis.__noopSyncStyle.color;
  return `${first}|${second}|${globalThis.__noopSyncSheet.disabled}`;
})()
"#,
        )
        .expect("adopted constructed stylesheet no-op sync should evaluate");

    assert_eq!(result, "rgb(1, 2, 3)|rgb(1, 2, 3)|false");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_after_setup
    );
}

#[test]
fn css_media_rules_and_stylesheet_media_use_renderer_viewport_surface() {
    let mut vm = new_storage_test_vm("https://css-media-rule-viewport-surface.test/");
    vm.set_viewport_surface(Some(crate::protocol_types::ViewportSurface {
        inner_width: 800,
        inner_height: 600,
        outer_width: 800,
        outer_height: 600,
        device_pixel_ratio: 1.0,
        screen_width: 1920,
        screen_height: 1080,
        screen_avail_width: 1920,
        screen_avail_height: 1040,

        ..Default::default()
    }))
    .expect("viewport surface should update");

    let result = vm
        .eval(
            r#"
(() => {
  const style = document.createElement('style');
  style.textContent = `
    #target { color: rgb(10, 20, 30); }
    @media (width: 800px) and (device-width: 1920px) {
      #target { color: rgb(1, 2, 3); }
    }
    @media (width: 800px) and (device-width: 800px) {
      #target { color: rgb(4, 5, 6); }
    }
  `;
  const target = document.createElement('div');
  target.id = 'target';
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  head.appendChild(style);
  body.appendChild(target);
  const mediaRules = Array.from(style.sheet.cssRules)
    .filter(rule => rule instanceof CSSMediaRule)
    .map(rule => rule.matches)
    .join('|');
  return JSON.stringify({
    mediaRules,
    color: getComputedStyle(target).color
  });
})()
"#,
        )
        .expect("CSS media viewport surface probe should evaluate");

    assert_eq!(
        result,
        r#"{"mediaRules":"true|false","color":"rgb(1, 2, 3)"}"#
    );
}

#[test]
fn link_disabled_controls_stylesheet_exposure_and_explicit_enable_state() {
    let mut vm = new_storage_test_vm("https://link-disabled-stylesheet.test/");
    let linked_url =
        url::Url::parse("data:text/css,html%20%7B%20background:%20green%20%7D").unwrap();
    let alternate_url =
        url::Url::parse("data:text/css,html%20%7B%20background:%20rgb(1,%202,%203)%20%7D").unwrap();

    let initial = vm
        .eval(
            r#"
(() => {
  function background() {
    return getComputedStyle(document.documentElement).backgroundColor;
  }
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const link = document.createElement('link');
  link.id = 'disabled-link';
  link.rel = 'stylesheet';
  link.type = 'text/css; charset=utf-8';
  link.href = 'data:text/css,html%20%7B%20background:%20green%20%7D';
  link.disabled = true;
  head.appendChild(link);

  return [
    link.disabled,
    link.hasAttribute('disabled'),
    document.styleSheets.length,
    link.sheet === null,
    background()
  ].join(',');
})()
"#,
        )
        .expect("disabled linked stylesheet setup should evaluate");

    vm.eval("document.getElementById('disabled-link').disabled = false")
        .expect("enabling linked stylesheet should evaluate");
    let link = cssom_element_handle_by_id(&vm, "disabled-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        linked_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "html { background: green }".to_owned(),
            linked_url.clone(),
        )
        .with_sheet_url(linked_url),
    );

    let enabled_and_disabled_again = vm
        .eval(
            r#"
(() => {
  function background() {
    return getComputedStyle(document.documentElement).backgroundColor;
  }
  const link = document.getElementById('disabled-link');

  const sheet = document.styleSheets[0];
  const enabled = [
    link.disabled,
    link.hasAttribute('disabled'),
    document.styleSheets.length,
    sheet.ownerNode === link,
    sheet.cssRules.length,
    background()
  ].join(',');

  link.disabled = true;
  const disabledAgain = [
    link.disabled,
    link.hasAttribute('disabled'),
    document.styleSheets.length,
    sheet.ownerNode === null,
    sheet.disabled,
    background()
  ].join(',');
  link.remove();

  const alternate = document.createElement('link');
  alternate.id = 'alternate-link';
  alternate.rel = 'alternate stylesheet';
  alternate.title = 'alt';
  alternate.href = 'data:text/css,html%20%7B%20background:%20rgb(1,%202,%203)%20%7D';
  alternate.disabled = true;
  alternate.disabled = false;
  globalThis.__alternateLink = alternate;
  const clone = alternate.cloneNode(false);
  clone.id = 'alternate-clone';
  document.head.appendChild(clone);
  return [enabled, disabledAgain].join('|');
})()
"#,
        )
        .expect("link disabled stylesheet state should evaluate");

    let clone = cssom_element_handle_by_id(&vm, "alternate-clone");
    install_linked_stylesheet_for_test(
        &mut vm,
        clone,
        alternate_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "html { background: rgb(1, 2, 3) }".to_owned(),
            alternate_url.clone(),
        )
        .with_sheet_url(alternate_url.clone()),
    );
    let clone_background = vm
        .eval(
            r#"
(() => {
  const result = getComputedStyle(document.documentElement).backgroundColor;
  document.getElementById('alternate-clone').remove();
  document.head.appendChild(globalThis.__alternateLink);
  delete globalThis.__alternateLink;
  return result;
})()
"#,
        )
        .expect("alternate clone stylesheet should evaluate");

    let alternate = cssom_element_handle_by_id(&vm, "alternate-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        alternate,
        alternate_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "html { background: rgb(1, 2, 3) }".to_owned(),
            alternate_url.clone(),
        )
        .with_sheet_url(alternate_url),
    );
    let alternate_background = vm
        .eval("getComputedStyle(document.documentElement).backgroundColor")
        .expect("alternate stylesheet should evaluate");

    let result =
        format!("{initial}|{enabled_and_disabled_again}|{clone_background}|{alternate_background}");

    assert_eq!(
        result,
        "true,true,0,true,rgba(0, 0, 0, 0)|false,false,1,true,1,rgb(0, 128, 0)|true,true,0,true,false,rgba(0, 0, 0, 0)|rgba(0, 0, 0, 0)|rgb(1, 2, 3)"
    );
}
#[test]
fn cached_linked_stylesheet_rebinds_synchronously_across_rel_and_shadow_scope() {
    let mut vm = new_storage_test_vm("https://link-rel-cache.test/");
    let stylesheet_url = url::Url::parse("https://link-rel-cache.test/shared.css").unwrap();

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const link = document.createElement('link');
  link.id = 'light-link';
  link.rel = 'stylesheet';
  link.href = '/shared.css';
  head.appendChild(link);
  const target = document.createElement('div');
  target.id = 'light-target';
  target.className = 'green';
  body.appendChild(target);
})()
"#,
    )
    .expect("linked stylesheet cache fixture should evaluate");
    let link = cssom_element_handle_by_id(&vm, "light-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        stylesheet_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            ".green { color: green }".to_owned(),
            stylesheet_url.clone(),
        )
        .with_sheet_url(stylesheet_url),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const color = element => getComputedStyle(element).color;
  const lightLink = document.getElementById('light-link');
  const lightTarget = document.getElementById('light-target');
  const initialLightSheet = lightLink.sheet;
  const values = [color(lightTarget)];
  lightLink.rel = 'no-stylesheet';
  values.push(color(lightTarget));
  values.push(initialLightSheet.ownerNode === null);
  lightLink.rel = 'stylesheet';
  values.push(lightLink.sheet !== initialLightSheet && lightLink.sheet.ownerNode === lightLink);
  values.push(color(lightTarget));

  const host = document.body.appendChild(document.createElement('div'));
  const shadow = host.attachShadow({mode: 'open'});
  const shadowLink = document.createElement('link');
  shadowLink.rel = 'stylesheet';
  shadowLink.href = '/shared.css';
  const shadowTarget = document.createElement('div');
  shadowTarget.className = 'green';
  shadow.append(shadowLink, shadowTarget);
  values.push(color(shadowTarget));
  shadowLink.rel = 'no-stylesheet';
  values.push(color(shadowTarget));
  shadowLink.rel = 'stylesheet';
  values.push(color(shadowTarget));
  shadowLink.removeAttribute('rel');
  values.push(color(shadowTarget));
  return values.join('|');
})()
"#,
        )
        .expect("cached linked stylesheet rel transitions should evaluate");

    assert_eq!(
        result,
        "rgb(0, 128, 0)|rgb(0, 0, 0)|true|true|rgb(0, 128, 0)|rgb(0, 128, 0)|rgb(0, 0, 0)|rgb(0, 128, 0)|rgb(0, 0, 0)"
    );
}

#[test]
fn css_page_rule_selector_resets_preserve_native_rules_and_wrappers() {
    let mut vm = new_parsed_test_vm(
        "https://css-page-selector-reset.test/",
        "<!doctype html><html><head></head><body></body></html>",
    );
    assert_eq!(
        vm.eval(include_str!("css_page_selector_resets.js"))
            .unwrap(),
        r#"{"cases":114,"failures":[]}"#
    );
}

#[test]
fn css_rule_side_entry_mutation_preserves_live_stylesheet_authority() {
    let mut vm = new_storage_test_vm("https://css-rule-side-entry-native-authority.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.className = 'subject';
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
    .subject {
      color: rgb(1, 2, 3);
      & .child { color: blue; }
      font-size: 11px;
    }
    @keyframes pulse { from { opacity: 0; } }
  `);
  document.adoptedStyleSheets = [sheet];
  globalThis.__sideEntrySheet = sheet;
  globalThis.__sideEntryRule = sheet.cssRules[0];
  globalThis.__sideEntryNestedDeclarations = sheet.cssRules[0].cssRules[1];
  globalThis.__sideEntryKeyframe = sheet.cssRules[1].cssRules[0];
  globalThis.__sideEntryTarget = target;
})()
"#,
    )
    .expect("side-entry native authority fixture should initialize");

    crate::live_stylesheet::reset_live_stylesheet_parse_count_for_test();
    crate::live_stylesheet::reset_live_stylesheet_css_text_projection_count_for_test();
    crate::style_engine::reset_author_source_text_parse_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  const sheet = globalThis.__sideEntrySheet;
  const rule = globalThis.__sideEntryRule;
  const nestedDeclarations = globalThis.__sideEntryNestedDeclarations;
  const keyframe = globalThis.__sideEntryKeyframe;
  rule.style.setProperty('-webkit-text-fill-color', 'red');
  rule.style.setProperty('margin-left', '7px');
  nestedDeclarations.style.setProperty('-webkit-text-fill-color', 'green');
  nestedDeclarations.style.setProperty('margin-right', '9px');
  keyframe.style.setProperty('-webkit-text-fill-color', 'blue');
  keyframe.style.setProperty('opacity', '0.5');
  const computed = getComputedStyle(globalThis.__sideEntryTarget);
  return [
    document.adoptedStyleSheets[0] === sheet,
    sheet.cssRules[0] === rule,
    rule.style.getPropertyValue('-webkit-text-fill-color'),
    rule.style.marginLeft,
    nestedDeclarations.style.getPropertyValue('-webkit-text-fill-color'),
    nestedDeclarations.style.marginRight,
    keyframe.style.getPropertyValue('-webkit-text-fill-color'),
    keyframe.style.opacity,
    computed.color,
    computed.marginLeft,
    computed.marginRight,
  ].join('|');
})()
"#,
        )
        .expect("side-entry mutation should evaluate");

    assert_eq!(
        result,
        "true|true|red|7px|green|9px|blue|0.5|rgb(1, 2, 3)|7px|9px"
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_parse_count_for_test(),
        0,
        "a supplemental CSSOM side entry must not replace the native stylesheet"
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_css_text_projection_count_for_test(),
        0,
        "a supplemental CSSOM side entry must not serialize the whole stylesheet"
    );
    assert_eq!(
        crate::style_engine::author_source_text_parse_count_for_test(),
        0,
        "the adopted Stylist must keep consuming the same parsed stylesheet"
    );
}
#[test]
fn svg_style_uses_the_shared_owner_live_stylesheet_pipeline() {
    let mut vm = new_storage_test_vm("https://svg-live-stylesheet.test/");

    let initial = vm
        .eval(
            r#"
(() => {
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.className = 'svg-owned-target';
  const svg = document.createElementNS(SVG_NS, 'svg');
  const style = document.createElementNS(SVG_NS, 'style');
  style.textContent = '.svg-owned-target { margin-left: 13px; }';
  svg.appendChild(style);
  body.appendChild(svg);
  globalThis.__svgLiveStyle = style;
  globalThis.__svgLiveFirstSheet = style.sheet;
  globalThis.__svgLiveTarget = target;
  return [
    style.sheet instanceof CSSStyleSheet,
    style.sheet === globalThis.__svgLiveFirstSheet,
    getComputedStyle(target).marginLeft,
  ].join('|');
})()
"#,
        )
        .expect("SVG style should install through the owner stylesheet pipeline");
    assert_eq!(initial, "true|true|13px");

    crate::live_stylesheet::reset_live_stylesheet_parse_count_for_test();
    crate::live_stylesheet::reset_live_stylesheet_css_text_projection_count_for_test();
    crate::style_engine::reset_author_source_text_parse_count_for_test();
    let mutated = vm
        .eval(
            r#"
(() => {
  const style = globalThis.__svgLiveStyle;
  const firstSheet = globalThis.__svgLiveFirstSheet;
  const target = globalThis.__svgLiveTarget;
  style.textContent = '.svg-owned-target { margin-left: 17px; }';
  const replacement = style.sheet;
  replacement.insertRule(
    '.svg-owned-target { margin-right: 19px; }',
    replacement.cssRules.length,
  );
  return [
    replacement instanceof CSSStyleSheet,
    replacement !== firstSheet,
    replacement === style.sheet,
    replacement.cssRules.length,
    getComputedStyle(target).marginLeft,
    getComputedStyle(target).marginRight,
  ].join('|');
})()
"#,
        )
        .expect("SVG style text and CSSOM mutation should remain live");

    assert_eq!(mutated, "true|true|true|2|17px|19px");
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_parse_count_for_test(),
        1,
        "changing SVG style text should parse one replacement live stylesheet"
    );
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_css_text_projection_count_for_test(),
        0,
        "SVG CSSOM mutation must not serialize the live stylesheet"
    );
    assert_eq!(
        crate::style_engine::author_source_text_parse_count_for_test(),
        0,
        "the Stylist must consume the SVG owner's parsed live stylesheet"
    );
}
