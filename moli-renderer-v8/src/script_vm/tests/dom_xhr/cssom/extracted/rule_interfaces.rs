use super::*;

#[test]
fn css_font_palette_values_rules_preserve_native_values_and_lifecycle() {
    let mut vm = new_parsed_test_vm(
        "https://css-font-palette-values.test/",
        "<!doctype html><body><iframe id=child></iframe>",
    );
    assert_eq!(
        vm.eval(include_str!("css_font_palette_values.js")).unwrap(),
        "true"
    );
}

#[test]
fn css_font_palette_values_getters_validate_native_receivers_across_realms() {
    let mut vm = new_parsed_test_vm(
        "https://css-font-palette-receivers.test/",
        "<!doctype html><body><iframe id=child></iframe>",
    );
    assert_eq!(
        vm.eval(include_str!("css_font_palette_receivers.js"))
            .unwrap(),
        "true"
    );
}

#[test]
fn attached_rule_sync_writes_snapshot_only_when_the_rule_detaches() {
    crate::context_bootstrap::css_stylesheet_runtime::reset_detached_css_rule_snapshot_write_count_for_test();
    let mut vm = new_storage_test_vm("https://css-attached-rule-snapshot.test/");

    let attached_text = vm
        .eval(
            r#"
globalThis.__snapshotSheet = new CSSStyleSheet();
__snapshotSheet.replaceSync('.before { color: red; }');
globalThis.__snapshotRule = __snapshotSheet.cssRules[0];
__snapshotRule.selectorText = '.after';
__snapshotRule.style.color = 'blue';
__snapshotRule.cssText = 'not a valid style rule';
__snapshotRule.cssText;
"#,
        )
        .expect("attached CSS rule mutation should evaluate");
    assert_eq!(attached_text, ".after { color: blue; }");
    assert_eq!(
        crate::context_bootstrap::css_stylesheet_runtime::detached_css_rule_snapshot_write_count_for_test(),
        0,
        "attached synchronization must not retain a full cssText snapshot"
    );

    let detached_text = vm
        .eval("__snapshotSheet.deleteRule(0); __snapshotRule.cssText;")
        .expect("detaching the CSS rule should freeze its current native state");
    assert_eq!(detached_text, ".after { color: blue; }");
    assert_eq!(
        crate::context_bootstrap::css_stylesheet_runtime::detached_css_rule_snapshot_write_count_for_test(),
        1,
        "detach should freeze exactly one snapshot for the retained wrapper"
    );

    let writes_before_detached_mutation =
        crate::context_bootstrap::css_stylesheet_runtime::detached_css_rule_snapshot_write_count_for_test();
    let mutated_text = vm
        .eval("__snapshotRule.style.color = 'green'; __snapshotRule.cssText;")
        .expect("detached CSS rule should remain independently mutable");
    assert_eq!(mutated_text, ".after { color: green; }");
    assert!(
        crate::context_bootstrap::css_stylesheet_runtime::detached_css_rule_snapshot_write_count_for_test()
            > writes_before_detached_mutation
    );
}

#[test]
fn cssom_rule_mutation_refreshes_computed_style_without_generation_bump() {
    let mut vm = new_storage_test_vm("https://cssom-rule-source-revision.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const target = body.appendChild(document.createElement('div'));
  target.id = 'target';
  globalThis.__sourceRevisionSheet = new CSSStyleSheet();
  globalThis.__sourceRevisionSheet.replaceSync('#target { color: rgb(1, 2, 3); }');
  document.adoptedStyleSheets = [globalThis.__sourceRevisionSheet];
  globalThis.__sourceRevisionStyle = getComputedStyle(target);
  return globalThis.__sourceRevisionStyle.color;
})()
"#,
        )
        .expect("CSSOM source revision setup should evaluate");
    assert_eq!(initial, "rgb(1, 2, 3)");
    let generation_after_setup = vm.computed_style_cache_generation_for_document_for_test(document);

    let same = vm
        .eval(
            r#"
(() => {
  const rule = globalThis.__sourceRevisionSheet.cssRules[0];
  rule.style.setProperty('color', 'rgb(1, 2, 3)');
  return globalThis.__sourceRevisionStyle.color;
})()
"#,
        )
        .expect("CSSOM no-op rule mutation should evaluate");
    assert_eq!(same, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_after_setup
    );

    let changed = vm
        .eval(
            r#"
(() => {
  const rule = globalThis.__sourceRevisionSheet.cssRules[0];
  rule.style.setProperty('color', 'rgb(4, 5, 6)');
  return globalThis.__sourceRevisionStyle.color;
})()
"#,
        )
        .expect("CSSOM changed rule mutation should evaluate");
    assert_eq!(changed, "rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_after_setup
    );
}

#[cfg(feature = "devtools")]
#[test]
fn css_rule_list_serialization_uses_rule_owned_pdb_block() {
    let mut vm = new_storage_test_vm("https://rule-list-pdb-serialization.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const style = document.createElement('style');
  style.id = 'pdb-sheet';
  head.appendChild(style);
  const sheet = style.sheet;
  sheet.insertRule('div { place-content: center start; }', 0);

  return sheet.cssRules[0].cssText;
})()
"#,
        )
        .expect("CSS rule list serialization should use rule-owned PDB block");

    assert_eq!(result, "div { place-content: center start; }");

    let style = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("pdb-sheet")
        .expect("style handle");
    let cached = vm._context_host.borrow().owner_style_sheet_text(style);
    assert_eq!(cached.as_deref(), Some(""));
    assert!(
        vm._context_host
            .borrow()
            .owner_live_stylesheet(style)
            .is_some_and(|stylesheet| {
                crate::style_engine::StyloStylesheetSource::from_live_stylesheet(&stylesheet)
                    .serialized_css_text()
                    .contains("place-content: center start")
            })
    );
}
#[cfg(feature = "devtools")]
#[test]
fn css_rule_mixed_style_serialization_uses_rule_owned_pdb_segment() {
    let mut vm = new_storage_test_vm("https://rule-mixed-pdb-serialization.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const style = document.createElement('style');
  style.id = 'mixed-pdb-sheet';
  head.appendChild(style);
  const sheet = style.sheet;
  sheet.insertRule('div {}', 0);
  const rule = sheet.cssRules[0];
  rule.style.cssText = '--before: one; width: 0; --middle: two; height: 0; --after: three;';

  return [
    rule.style.cssText,
    rule.cssText
  ].join('|');
})()
"#,
        )
        .expect("mixed CSS rule style serialization should use rule-owned PDB block segment");

    assert_eq!(
        result,
        "--before: one; width: 0px; --middle: two; height: 0px; --after: three;|div { --before: one; width: 0px; --middle: two; height: 0px; --after: three; }"
    );

    let style = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("mixed-pdb-sheet")
        .expect("style handle");
    let cached = vm._context_host.borrow().owner_style_sheet_text(style);
    assert_eq!(cached.as_deref(), Some(""));
    assert!(
        vm._context_host
            .borrow()
            .owner_live_stylesheet(style)
            .is_some_and(|stylesheet| {
                crate::style_engine::StyloStylesheetSource::from_live_stylesheet(&stylesheet)
                    .serialized_css_text()
                    .contains("--after: three")
            })
    );
}
#[test]
fn css_rule_mixed_style_mutation_snapshots_side_entries_once() {
    let mut vm = new_storage_test_vm("https://rule-mixed-pdb-snapshot.test/");

    vm.eval(
        r#"
(() => {
  const sheet = new CSSStyleSheet();
  sheet.insertRule('.subject {}');
  const rule = sheet.cssRules[0];
  for (let index = 0; index < 64; index += 1) {
    rule.style.setProperty(`--token-${index}`, String(index));
  }
  rule.style.setProperty('padding', '1px 2px');
  globalThis.__mixedSnapshotRule = rule;
})()
"#,
    )
    .expect("mixed CSS rule snapshot fixture should initialize");

    crate::detached_css_style::reset_raw_style_entries_snapshot_count_for_test();
    vm.eval("globalThis.__mixedSnapshotRule.style.setProperty('margin-left', '3px')")
        .expect("mixed CSS rule mutation should evaluate");
    let snapshot_count = crate::detached_css_style::raw_style_entries_snapshot_count_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const rule = globalThis.__mixedSnapshotRule;
  return [
    rule.style.getPropertyValue('--token-63'),
    rule.style.getPropertyValue('padding'),
    rule.style.getPropertyValue('margin-left'),
    rule.cssText.includes('--token-63: 63;')
  ].join('|');
})()
"#,
        )
        .expect("mixed CSS rule mutation should evaluate");

    assert_eq!(result, "63|1px 2px|3px|true");
    assert!(
        snapshot_count <= 3,
        "a mixed CSS rule mutation must reuse one side-entry snapshot per serialization; got {snapshot_count} snapshots"
    );
}
