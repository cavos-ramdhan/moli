use super::*;

#[test]
fn dom_content_loaded_page_task_drains_pending_style_invalidations_after_listener() {
    let mut vm = new_storage_test_vm("https://dcl-style-invalidation-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(30, 40, 50); }';
  head.appendChild(style);
  globalThis.__dclDrainTarget = document.createElement('div');
  body.appendChild(globalThis.__dclDrainTarget);
  document.addEventListener('DOMContentLoaded', () => {
    globalThis.__dclDrainTarget.className = 'active';
  });
  return getComputedStyle(globalThis.__dclDrainTarget).color;
})()
"#,
        )
        .expect("DOMContentLoaded style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let owner = vm
        .current_main_document_task_owner()
        .expect("style invalidation test requires a current document owner");
    let interactive = vm
        .finish_current_main_document_parsing(owner)
        .expect("parser completion should prepare the interactive transition");
    let _ = vm
        .execute_post_parse_lifecycle_work_best_effort(
            PostParseLifecycleWork::ApplyMainDocumentInteractive(interactive),
        )
        .expect("interactive page task should dispatch");
    let _ = vm
        .execute_post_parse_lifecycle_work_best_effort(
            PostParseLifecycleWork::DispatchDomContentLoaded { owner },
        )
        .expect("DOMContentLoaded page task should dispatch");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let resolved = vm
        .eval(
            r#"
(() => {
  const color = getComputedStyle(globalThis.__dclDrainTarget).color;
  delete globalThis.__dclDrainTarget;
  return color;
})()
"#,
        )
        .expect("DOMContentLoaded drained style should resolve");

    assert_eq!(resolved, "rgb(30, 40, 50)");
}

#[cfg(feature = "devtools")]
#[test]
fn style_element_text_mutations_cache_owner_stylesheet_text() {
    let mut vm = new_storage_test_vm("https://style-text-cache.test/");

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const sheet = document.createElement('style');
  sheet.id = 'sheet';
  sheet.textContent = '#item { color: rgb(1, 2, 3); }';
  head.append(sheet);
  const item = document.createElement('div');
  item.id = 'item';
  body.append(item);
  return getComputedStyle(item).color;
})()
"#,
        )
        .expect("initial style text should evaluate");
    assert_eq!(setup, "rgb(1, 2, 3)");

    let style = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("sheet")
        .expect("style handle");
    let cached = vm._context_host.borrow().owner_style_sheet_text(style);
    assert_eq!(cached.as_deref(), Some("#item { color: rgb(1, 2, 3); }"));

    let after_append = vm
        .eval(
            r#"
(() => {
  const sheet = document.getElementById('sheet');
  sheet.appendChild(document.createTextNode(' #item { background-color: rgb(4, 5, 6); }'));
  const item = document.getElementById('item');
  return [
    getComputedStyle(item).color,
    getComputedStyle(item).backgroundColor
  ].join('|');
})()
"#,
        )
        .expect("appended style text should evaluate");
    assert_eq!(after_append, "rgb(1, 2, 3)|rgb(4, 5, 6)");

    let cached = vm._context_host.borrow().owner_style_sheet_text(style);
    assert_eq!(
        cached.as_deref(),
        Some("#item { color: rgb(1, 2, 3); } #item { background-color: rgb(4, 5, 6); }")
    );
}

#[test]
fn focus_selector_invalidation_preserves_unrelated_cache_entries() {
    let mut vm = new_storage_test_vm("https://focus-style-cache-targeted.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#inside { color: rgb(4, 5, 6); }',
    '#target:focus #inside { color: rgb(7, 8, 9); }'
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const target = document.createElement('div');
  target.id = 'target';
  target.tabIndex = 0;
  const inside = document.createElement('span');
  inside.id = 'inside';
  target.appendChild(inside);
  body.append(outside, target);
  globalThis.__focusTargetedTarget = target;
  globalThis.__focusTargetedInsideStyle = getComputedStyle(inside);
  return [
    getComputedStyle(outside).color,
    globalThis.__focusTargetedInsideStyle.color
  ].join('|');
})()
"#,
        )
        .expect("focus targeted style setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    let generation_before_focus =
        vm.computed_style_cache_generation_for_document_for_test(document);
    let cache_count_before_focus =
        vm.computed_style_cache_entry_count_for_document_for_test(document);
    assert!(cache_count_before_focus >= 2);

    let focused = vm
        .eval(
            r#"
(() => {
  globalThis.__focusTargetedTarget.focus();
  return String(document.activeElement === globalThis.__focusTargetedTarget);
})()
"#,
        )
        .expect("focus targeted mutation should evaluate");

    assert_eq!(focused, "true");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_focus,
        "targeted focus invalidation should preserve the retained style generation"
    );
    let cache_count_after_focus =
        vm.computed_style_cache_entry_count_for_document_for_test(document);
    assert!(
        cache_count_after_focus > 0,
        "focus selector without sibling/focus-within should preserve unrelated cache entries"
    );

    let color = vm
        .eval(
            r#"
(() => {
  const color = globalThis.__focusTargetedInsideStyle.color;
  delete globalThis.__focusTargetedTarget;
  delete globalThis.__focusTargetedInsideStyle;
  return color;
})()
"#,
        )
        .expect("focus targeted style read should evaluate");

    assert_eq!(color, "rgb(7, 8, 9)");
}
#[test]
fn has_focus_selector_change_retains_style_system() {
    let mut vm = new_storage_test_vm("https://has-focus-style-cache-targeted.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    'body:has(#target:focus) #outside { color: rgb(7, 8, 9); }'
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const target = document.createElement('button');
  target.id = 'target';
  body.append(outside, target);
  globalThis.__hasFocusTarget = target;
  globalThis.__hasFocusOutsideStyle = getComputedStyle(outside);
  return globalThis.__hasFocusOutsideStyle.color;
})()
"#,
        )
        .expect("has focus selector setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)");
    let generation_before_focus =
        vm.computed_style_cache_generation_for_document_for_test(document);

    let focused = vm
        .eval(
            r#"
(() => {
  globalThis.__hasFocusTarget.focus();
  const color = globalThis.__hasFocusOutsideStyle.color;
  delete globalThis.__hasFocusTarget;
  delete globalThis.__hasFocusOutsideStyle;
  return color;
})()
"#,
        )
        .expect("has focus selector mutation should evaluate");

    assert_eq!(focused, "rgb(7, 8, 9)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_focus,
        ":has(:focus) invalidation should preserve the retained style generation"
    );
}
#[test]
fn attribute_selector_invalidation_preserves_unaffected_subtree_cache() {
    let mut vm = new_storage_test_vm("https://attribute-style-targeted-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#target[data-state="active"] { color: rgb(4, 5, 6); }',
    '#target[data-state="active"] ~ #later { color: rgb(7, 8, 9); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const mutationRoot = document.createElement('section');
  const target = document.createElement('div');
  target.id = 'target';
  const later = document.createElement('div');
  later.id = 'later';
  mutationRoot.append(target, later);
  body.append(outsideRoot, mutationRoot);

  globalThis.__attributeTarget = target;
  globalThis.__attributeLater = later;
  globalThis.__attributeOutside = outside;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(target).color,
    getComputedStyle(later).color,
  ].join('|');
})()
"#,
        )
        .expect("attribute selector targeted cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(0, 0, 0)|rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let mutated = vm
        .eval("globalThis.__attributeTarget.setAttribute('data-state', 'active'); 'mutated'")
        .expect("attribute selector targeted cache mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let outside_after_mutation = vm
        .eval("getComputedStyle(globalThis.__attributeOutside).color")
        .expect("unaffected attribute selector cache read should evaluate");

    assert_eq!(outside_after_mutation, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1,
        "unaffected cache entries should remain directly reusable after targeted invalidation"
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__attributeOutside).color,
  getComputedStyle(globalThis.__attributeTarget).color,
  getComputedStyle(globalThis.__attributeLater).color,
].join('|')
"#,
        )
        .expect("attribute selector targeted cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}
#[test]
fn non_sibling_attribute_invalidation_preserves_same_parent_sibling_cache() {
    let mut vm = new_storage_test_vm("https://attribute-style-non-sibling-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#target[data-state="active"] { color: rgb(4, 5, 6); }',
    '#kept { color: rgb(7, 8, 9); }',
    '#target[data-state="active"] .child { color: rgb(10, 11, 12); }',
  ].join('\n');
  head.appendChild(style);

  const mutationRoot = document.createElement('section');
  const target = document.createElement('div');
  target.id = 'target';
  const child = document.createElement('span');
  child.className = 'child';
  target.appendChild(child);
  const kept = document.createElement('div');
  kept.id = 'kept';
  mutationRoot.append(target, kept);
  body.appendChild(mutationRoot);

  globalThis.__nonSiblingAttributeTarget = target;
  globalThis.__nonSiblingAttributeChild = child;
  globalThis.__nonSiblingAttributeKept = kept;
  return [
    getComputedStyle(target).color,
    getComputedStyle(child).color,
    getComputedStyle(kept).color,
  ].join('|');
})()
"#,
        )
        .expect("non-sibling attribute targeted cache setup should evaluate");

    assert_eq!(setup, "rgb(0, 0, 0)|rgb(0, 0, 0)|rgb(7, 8, 9)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let mutated = vm
        .eval("globalThis.__nonSiblingAttributeTarget.setAttribute('data-state', 'active'); 'mutated'")
        .expect("non-sibling attribute targeted cache mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__nonSiblingAttributeTarget).color,
  getComputedStyle(globalThis.__nonSiblingAttributeChild).color,
  getComputedStyle(globalThis.__nonSiblingAttributeKept).color,
].join('|')
"#,
        )
        .expect("non-sibling attribute targeted cache read should evaluate");

    assert_eq!(after, "rgb(4, 5, 6)|rgb(10, 11, 12)|rgb(7, 8, 9)");
}
#[test]
fn sibling_attribute_invalidation_preserves_previous_sibling_cache() {
    let mut vm = new_storage_test_vm("https://attribute-style-sibling-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#previous { color: rgb(4, 5, 6); }',
    '#target { color: rgb(7, 8, 9); }',
    '#later { color: rgb(10, 11, 12); }',
    '#target[data-state="active"] + #later { color: rgb(13, 14, 15); }',
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const mutationRoot = document.createElement('section');
  const previous = document.createElement('div');
  previous.id = 'previous';
  const target = document.createElement('div');
  target.id = 'target';
  const later = document.createElement('div');
  later.id = 'later';
  mutationRoot.append(previous, target, later);
  body.append(outside, mutationRoot);

  globalThis.__siblingAttributeOutside = outside;
  globalThis.__siblingAttributePrevious = previous;
  globalThis.__siblingAttributeTarget = target;
  globalThis.__siblingAttributeLater = later;
  globalThis.__siblingAttributeLaterStyle = getComputedStyle(later);
  return [
    getComputedStyle(outside).color,
    getComputedStyle(previous).color,
    getComputedStyle(target).color,
    globalThis.__siblingAttributeLaterStyle.color,
  ].join('|');
})()
"#,
        )
        .expect("sibling attribute cache setup should evaluate");

    assert_eq!(
        setup,
        "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)|rgb(10, 11, 12)"
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        4
    );

    let mutated = vm
        .eval("globalThis.__siblingAttributeTarget.setAttribute('data-state', 'active'); 'mutated'")
        .expect("sibling attribute mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__siblingAttributeOutside).color,
  getComputedStyle(globalThis.__siblingAttributePrevious).color,
  getComputedStyle(globalThis.__siblingAttributeTarget).color,
  globalThis.__siblingAttributeLaterStyle.color,
].join('|')
"#,
        )
        .expect("sibling attribute cache read should evaluate");

    assert_eq!(
        after,
        "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)|rgb(13, 14, 15)"
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        4,
        "reading the invalidated sibling style should repopulate its computed cache entry"
    );
}
#[test]
fn class_and_id_attribute_invalidation_preserves_unaffected_subtree_cache() {
    let mut vm = new_storage_test_vm("https://class-id-style-targeted-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '.active { color: rgb(4, 5, 6); }',
    '#renamed { color: rgb(7, 8, 9); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const mutationRoot = document.createElement('section');
  const classTarget = document.createElement('div');
  const idTarget = document.createElement('div');
  mutationRoot.append(classTarget, idTarget);
  body.append(outsideRoot, mutationRoot);

  globalThis.__classIdOutside = outside;
  globalThis.__classTarget = classTarget;
  globalThis.__idTarget = idTarget;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(classTarget).color,
    getComputedStyle(idTarget).color,
  ].join('|');
})()
"#,
        )
        .expect("class/id targeted cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(0, 0, 0)|rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let mutated = vm
        .eval(
            r#"
(() => {
  globalThis.__classTarget.setAttribute('class', 'active');
  globalThis.__idTarget.setAttribute('id', 'renamed');
  return 'mutated';
})()
"#,
        )
        .expect("class/id targeted cache mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__classIdOutside).color,
  getComputedStyle(globalThis.__classTarget).color,
  getComputedStyle(globalThis.__idTarget).color,
].join('|')
"#,
        )
        .expect("class/id targeted cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}
#[test]
fn has_selector_attribute_mutation_invalidates_ancestor_dependent_styles() {
    let mut vm = new_storage_test_vm("https://has-attribute-style-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    'body:has(#target[data-state="active"]) #outside { color: rgb(9, 8, 7); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const mutationRoot = document.createElement('section');
  const target = document.createElement('div');
  target.id = 'target';
  mutationRoot.appendChild(target);
  body.append(outsideRoot, mutationRoot);

  globalThis.__hasAttributeTarget = target;
  globalThis.__hasAttributeOutside = outside;
  return getComputedStyle(outside).color;
})()
"#,
        )
        .expect("has selector attribute mutation setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let mutated = vm
        .eval("globalThis.__hasAttributeTarget.setAttribute('data-state', 'active'); 'mutated'")
        .expect("has selector attribute mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let after = vm
        .eval("getComputedStyle(globalThis.__hasAttributeOutside).color")
        .expect("has selector attribute mutation read should evaluate");

    assert_eq!(after, "rgb(9, 8, 7)");
}
#[test]
fn detached_style_has_selector_does_not_force_full_attribute_invalidation() {
    let mut vm = new_storage_test_vm("https://detached-style-has-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#target[data-state="active"] { color: rgb(4, 5, 6); }',
  ].join('\n');
  head.appendChild(style);

  const detachedStyle = document.createElement('style');
  detachedStyle.textContent =
    'body:has(#target[data-state="active"]) #outside { color: rgb(9, 8, 7); }';
  globalThis.__detachedHasStyle = detachedStyle;

  const detachedDocument = document.implementation.createHTMLDocument('');
  const detachedDocumentStyle = detachedDocument.createElement('style');
  detachedDocumentStyle.textContent =
    'body:has(#target[data-state="active"]) #outside { color: rgb(6, 6, 6); }';
  detachedDocument.head.appendChild(detachedDocumentStyle);
  globalThis.__detachedHasDocument = detachedDocument;

  const outside = document.createElement('div');
  outside.id = 'outside';
  const target = document.createElement('div');
  target.id = 'target';
  body.append(outside, target);

  globalThis.__detachedHasOutside = outside;
  globalThis.__detachedHasTarget = target;
  return getComputedStyle(outside).color;
})()
"#,
        )
        .expect("detached style has selector setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let mutated = vm
        .eval("globalThis.__detachedHasTarget.setAttribute('data-state', 'active'); 'mutated'")
        .expect("detached style has selector attribute mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval("getComputedStyle(globalThis.__detachedHasOutside).color")
        .expect("detached style has selector cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)");
}
#[test]
fn character_data_invalidation_preserves_unaffected_subtree_cache() {
    let mut vm = new_storage_test_vm("https://character-data-style-targeted-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#target { color: rgb(4, 5, 6); }',
    '#later { color: rgb(7, 8, 9); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const mutationRoot = document.createElement('section');
  const target = document.createElement('div');
  target.id = 'target';
  const text = document.createTextNode('before');
  target.appendChild(text);
  const later = document.createElement('div');
  later.id = 'later';
  mutationRoot.append(target, later);
  body.append(outsideRoot, mutationRoot);

  globalThis.__characterDataText = text;
  globalThis.__characterDataOutside = outside;
  globalThis.__characterDataTarget = target;
  globalThis.__characterDataLater = later;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(target).color,
    getComputedStyle(later).color,
  ].join('|');
})()
"#,
        )
        .expect("character data targeted cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let mutated = vm
        .eval("globalThis.__characterDataText.data = 'after'; 'mutated'")
        .expect("character data targeted cache mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__characterDataOutside).color,
  getComputedStyle(globalThis.__characterDataTarget).color,
  getComputedStyle(globalThis.__characterDataLater).color,
].join('|')
"#,
        )
        .expect("character data targeted cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}

#[test]
fn unrelated_sibling_combinator_character_data_invalidation_preserves_later_cache() {
    let mut vm = new_storage_test_vm("https://character-data-sibling-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#previous { color: rgb(2, 3, 4); }',
    '#target { color: rgb(4, 5, 6); }',
    '#target + #later { color: rgb(7, 8, 9); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const mutationRoot = document.createElement('section');
  const previous = document.createElement('div');
  previous.id = 'previous';
  const target = document.createElement('div');
  target.id = 'target';
  const text = document.createTextNode('before');
  target.appendChild(text);
  const later = document.createElement('div');
  later.id = 'later';
  mutationRoot.append(previous, target, later);
  body.append(outsideRoot, mutationRoot);

  globalThis.__characterDataSiblingText = text;
  globalThis.__characterDataSiblingOutside = outside;
  globalThis.__characterDataSiblingPrevious = previous;
  globalThis.__characterDataSiblingTarget = target;
  globalThis.__characterDataSiblingLater = later;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(previous).color,
    getComputedStyle(target).color,
    getComputedStyle(later).color,
  ].join('|');
})()
"#,
        )
        .expect("character data sibling cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(2, 3, 4)|rgb(4, 5, 6)|rgb(7, 8, 9)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        4
    );

    let mutated = vm
        .eval("globalThis.__characterDataSiblingText.data = 'after'; 'mutated'")
        .expect("character data sibling cache mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        4
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__characterDataSiblingOutside).color,
  getComputedStyle(globalThis.__characterDataSiblingPrevious).color,
  getComputedStyle(globalThis.__characterDataSiblingTarget).color,
  getComputedStyle(globalThis.__characterDataSiblingLater).color,
].join('|')
"#,
        )
        .expect("character data sibling cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(2, 3, 4)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}
#[test]
fn structural_sibling_character_data_invalidation_refreshes_later_cache() {
    let mut vm = new_storage_test_vm("https://character-data-structural-sibling-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#target { color: rgb(4, 5, 6); }',
    '#later { color: rgb(7, 8, 9); }',
    '#target:empty + #later { color: rgb(9, 8, 7); }',
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const target = document.createElement('div');
  target.id = 'target';
  const text = document.createTextNode('');
  target.appendChild(text);
  const later = document.createElement('div');
  later.id = 'later';
  body.append(outside, target, later);

  globalThis.__structuralCharacterDataText = text;
  globalThis.__structuralCharacterDataOutside = outside;
  globalThis.__structuralCharacterDataTarget = target;
  globalThis.__structuralCharacterDataLater = later;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(target).color,
    getComputedStyle(later).color,
  ].join('|');
})()
"#,
        )
        .expect("structural character data sibling setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(9, 8, 7)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let mutated = vm
        .eval("globalThis.__structuralCharacterDataText.data = 'after'; 'mutated'")
        .expect("structural character data sibling mutation should evaluate");

    assert_eq!(mutated, "mutated");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__structuralCharacterDataOutside).color,
  getComputedStyle(globalThis.__structuralCharacterDataTarget).color,
  getComputedStyle(globalThis.__structuralCharacterDataLater).color,
].join('|')
"#,
        )
        .expect("structural character data sibling read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}

#[test]
fn manual_slot_assignment_invalidates_host_subtree_style_cache() {
    let mut vm = new_storage_test_vm("https://manual-slot-style-targeted-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#assigned { color: rgb(4, 5, 6); }',
  ].join('\n');
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const host = document.createElement('div');
  const assigned = document.createElement('span');
  assigned.id = 'assigned';
  host.appendChild(assigned);
  const shadow = host.attachShadow({ mode: 'open', slotAssignment: 'manual' });
  const slotA = document.createElement('slot');
  const slotB = document.createElement('slot');
  shadow.append(slotA, slotB);
  slotA.assign(assigned);
  body.append(outsideRoot, host);

  globalThis.__manualSlotAssigned = assigned;
  globalThis.__manualSlotB = slotB;
  globalThis.__manualSlotOutside = outside;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(assigned).color,
  ].join('|');
})()
"#,
        )
        .expect("manual slot targeted cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        2
    );

    let reassigned = vm
        .eval("globalThis.__manualSlotB.assign(globalThis.__manualSlotAssigned); 'assigned'")
        .expect("manual slot reassignment should evaluate");

    assert_eq!(reassigned, "assigned");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__manualSlotOutside).color,
  getComputedStyle(globalThis.__manualSlotAssigned).color,
].join('|')
"#,
        )
        .expect("manual slot targeted cache read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)");
}

#[test]
fn fragment_change_without_target_selectors_preserves_style_generation() {
    let mut vm = new_parsed_test_vm(
        "https://fragment-style-cache-no-target-selector.test/#old",
        r#"
        <html>
          <head>
            <style>
              .probe { color: rgb(1, 2, 3); }
            </style>
          </head>
          <body>
            <div id="old" class="probe"></div>
            <div id="new" class="probe"></div>
          </body>
        </html>
        "#,
    );
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const oldTarget = document.getElementById('old');
  const newTarget = document.getElementById('new');
  globalThis.__fragmentNoTargetOldStyle = getComputedStyle(oldTarget);
  globalThis.__fragmentNoTargetNewStyle = getComputedStyle(newTarget);
  return [
    oldTarget.matches(':target'),
    newTarget.matches(':target'),
    globalThis.__fragmentNoTargetOldStyle.color,
    globalThis.__fragmentNoTargetNewStyle.color
  ].join('|');
})()
"#,
        )
        .expect("fragment no-target selector setup should evaluate");

    assert_eq!(setup, "true|false|rgb(1, 2, 3)|rgb(1, 2, 3)");
    let generation_before_fragment =
        vm.computed_style_cache_generation_for_document_for_test(document);
    let rebuilds_before_fragment =
        vm.retained_style_system_rebuild_count_for_document_for_test(document);

    let replaced = vm
        .eval(
            r#"
(() => {
  const oldTarget = document.getElementById('old');
  const newTarget = document.getElementById('new');
  history.replaceState(null, '', '#new');
  const result = [
    oldTarget.matches(':target'),
    newTarget.matches(':target'),
    globalThis.__fragmentNoTargetOldStyle.color,
    globalThis.__fragmentNoTargetNewStyle.color
  ].join('|');
  delete globalThis.__fragmentNoTargetOldStyle;
  delete globalThis.__fragmentNoTargetNewStyle;
  return result;
})()
"#,
        )
        .expect("fragment no-target selector mutation should evaluate");

    assert_eq!(replaced, "false|true|rgb(1, 2, 3)|rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_fragment,
        "fragment-only changes without author :target selectors should not clear style cache"
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        rebuilds_before_fragment,
        "fragment-only changes should not rebuild Stylo when the style key is otherwise stable"
    );
}
#[test]
fn target_selector_invalidation_preserves_unrelated_cache_entries() {
    let mut vm = new_parsed_test_vm(
        "https://target-style-cache-targeted.test/#old",
        r#"
        <html>
          <head>
            <style>
              #outside { color: rgb(1, 2, 3); }
              #inside { color: rgb(4, 5, 6); }
              #old:target #inside { color: rgb(7, 8, 9); }
            </style>
          </head>
          <body>
            <div id="outside"></div>
            <div id="old"><span id="inside"></span></div>
            <div id="new"></div>
          </body>
        </html>
        "#,
    );
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const outside = document.getElementById('outside');
  const inside = document.getElementById('inside');
  globalThis.__targetTargetedInsideStyle = getComputedStyle(inside);
  return [
    getComputedStyle(outside).color,
    globalThis.__targetTargetedInsideStyle.color
  ].join('|');
})()
"#,
        )
        .expect("target targeted style setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(7, 8, 9)");
    let generation_before_fragment =
        vm.computed_style_cache_generation_for_document_for_test(document);
    let cache_count_before_fragment =
        vm.computed_style_cache_entry_count_for_document_for_test(document);
    assert!(cache_count_before_fragment >= 2);

    let replaced = vm
        .eval(
            r#"
(() => {
  history.replaceState(null, '', '#new');
  return globalThis.__targetTargetedInsideStyle.color;
})()
"#,
        )
        .expect("target targeted fragment mutation should evaluate");

    assert_eq!(replaced, "rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_fragment,
        "targeted :target invalidation should preserve the retained style generation"
    );
    let cache_count_after_fragment =
        vm.computed_style_cache_entry_count_for_document_for_test(document);
    assert!(
        cache_count_after_fragment > 0,
        ":target selector without sibling/:has should preserve unrelated cache entries"
    );

    let cleanup = vm
        .eval(
            r#"
(() => {
  delete globalThis.__targetTargetedInsideStyle;
  return 'ok';
})()
"#,
        )
        .expect("target targeted cleanup should evaluate");

    assert_eq!(cleanup, "ok");
}
#[test]
fn has_target_selector_fragment_change_retains_style_system() {
    let mut vm = new_parsed_test_vm(
        "https://has-target-style-cache-targeted.test/#old",
        r#"
        <html>
          <head>
            <style>
              #outside { color: rgb(1, 2, 3); }
              body:has(#old:target) #outside { color: rgb(7, 8, 9); }
            </style>
          </head>
          <body>
            <div id="outside"></div>
            <div id="old"></div>
            <div id="new"></div>
          </body>
        </html>
        "#,
    );
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const outside = document.getElementById('outside');
  globalThis.__hasTargetOutsideStyle = getComputedStyle(outside);
  return globalThis.__hasTargetOutsideStyle.color;
})()
"#,
        )
        .expect("has target selector setup should evaluate");

    assert_eq!(setup, "rgb(7, 8, 9)");
    let generation_before_fragment =
        vm.computed_style_cache_generation_for_document_for_test(document);

    let replaced = vm
        .eval(
            r#"
(() => {
  history.replaceState(null, '', '#new');
  const result = globalThis.__hasTargetOutsideStyle.color;
  delete globalThis.__hasTargetOutsideStyle;
  return result;
})()
"#,
        )
        .expect("has target selector mutation should evaluate");

    assert_eq!(replaced, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_fragment,
        ":has(:target) invalidation should preserve the retained style generation"
    );
}
#[test]
fn child_list_style_invalidation_preserves_unaffected_computed_cache_entries() {
    let mut vm = new_storage_test_vm("https://targeted-child-list-style-cache.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outside { color: rgb(1, 2, 3); } #removed { color: rgb(4, 5, 6); }';
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  const removed = document.createElement('span');
  removed.id = 'removed';
  container.appendChild(removed);
  body.append(outside, container);
  globalThis.__targetedStyleRemoved = removed;
  return [getComputedStyle(outside).color, getComputedStyle(removed).color].join('|');
})()
"#,
        )
        .expect("targeted child-list style cache setup should evaluate");

    assert_eq!(result, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        2
    );

    let remove_result = vm
        .eval(
            r#"
(() => {
  globalThis.__targetedStyleRemoved.remove();
  delete globalThis.__targetedStyleRemoved;
  return 'removed';
})()
"#,
        )
        .expect("targeted child-list style cache removal should evaluate");

    assert_eq!(remove_result, "removed");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}
#[test]
fn child_list_style_invalidation_ignores_unrelated_mutation_observer_state() {
    let mut vm = new_storage_test_vm("https://targeted-child-list-observer-cache.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outside { color: rgb(1, 2, 3); } #removed { color: rgb(4, 5, 6); }';
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const container = document.createElement('section');
  const removed = document.createElement('span');
  removed.id = 'removed';
  container.appendChild(removed);
  body.append(outsideRoot, container);

  const observer = new MutationObserver(() => {});
  observer.observe(body, { childList: true, subtree: true });

  globalThis.__targetedObserver = observer;
  globalThis.__targetedObserverRemoved = removed;
  return [getComputedStyle(outside).color, getComputedStyle(removed).color].join('|');
})()
"#,
        )
        .expect("targeted child-list observer cache setup should evaluate");

    assert_eq!(result, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        2
    );

    let remove_result = vm
        .eval(
            r#"
(() => {
  globalThis.__targetedObserverRemoved.remove();
  delete globalThis.__targetedObserverRemoved;
  return 'removed';
})()
"#,
        )
        .expect("targeted child-list observer removal should evaluate");

    assert_eq!(remove_result, "removed");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}
#[test]
fn non_structural_child_list_invalidation_preserves_parent_descendant_cache() {
    let mut vm = new_storage_test_vm("https://non-structural-child-list-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#container { color: rgb(4, 5, 6); }',
    '#kept { color: rgb(7, 8, 9); }',
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  container.id = 'container';
  const kept = document.createElement('span');
  kept.id = 'kept';
  container.appendChild(kept);
  body.append(outside, container);

  globalThis.__nonStructuralContainer = container;
  globalThis.__nonStructuralOutside = outside;
  globalThis.__nonStructuralKept = kept;
  return [
    getComputedStyle(outside).color,
    getComputedStyle(container).color,
    getComputedStyle(kept).color,
  ].join('|');
})()
"#,
        )
        .expect("non-structural child-list cache setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let appended = vm
        .eval(
            r#"
(() => {
  globalThis.__nonStructuralContainer.appendChild(document.createElement('em'));
  return 'appended';
})()
"#,
        )
        .expect("non-structural child-list append should evaluate");

    assert_eq!(appended, "appended");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__nonStructuralOutside).color,
  getComputedStyle(globalThis.__nonStructuralContainer).color,
  getComputedStyle(globalThis.__nonStructuralKept).color,
].join('|')
"#,
        )
        .expect("non-structural child-list cached values should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(7, 8, 9)");
}
#[test]
fn sibling_combinator_child_list_invalidation_refreshes_existing_sibling() {
    let mut vm = new_storage_test_vm("https://sibling-child-list-cache.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#outside { color: rgb(1, 2, 3); }',
    '#previous { color: rgb(2, 3, 4); }',
    '#second { color: rgb(255, 0, 0); }',
    '#inserted + #second { color: rgb(0, 128, 0); }',
  ].join('\n');
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  const previous = document.createElement('span');
  previous.id = 'previous';
  const second = document.createElement('span');
  second.id = 'second';
  container.append(previous, second);
  body.append(outside, container);

  globalThis.__siblingContainer = container;
  globalThis.__siblingOutside = outside;
  globalThis.__siblingPrevious = previous;
  globalThis.__siblingSecond = second;
  globalThis.__siblingHeldStyle = getComputedStyle(second);
  return [
    getComputedStyle(outside).color,
    getComputedStyle(previous).color,
    globalThis.__siblingHeldStyle.color,
  ].join('|');
})()
"#,
        )
        .expect("sibling combinator child-list setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(2, 3, 4)|rgb(255, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        3
    );

    let inserted = vm
        .eval(
            r#"
(() => {
  const inserted = document.createElement('span');
  inserted.id = 'inserted';
  globalThis.__siblingContainer.insertBefore(inserted, globalThis.__siblingSecond);
  return 'inserted';
})()
"#,
        )
        .expect("sibling combinator child-list mutation should evaluate");

    assert_eq!(inserted, "inserted");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        2
    );

    let after = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__siblingOutside).color,
  getComputedStyle(globalThis.__siblingPrevious).color,
  globalThis.__siblingHeldStyle.color,
].join('|')
"#,
        )
        .expect("sibling combinator child-list cached read should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(2, 3, 4)|rgb(0, 128, 0)");
}

#[test]
fn targeted_child_list_style_invalidation_retains_stylist() {
    let mut vm = new_storage_test_vm("https://targeted-child-list-retained-stylist.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outside { color: rgb(1, 2, 3); } #removed { color: rgb(4, 5, 6); }';
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  const removed = document.createElement('span');
  removed.id = 'removed';
  container.appendChild(removed);
  body.append(outside, container);
  globalThis.__retainedStylistOutside = outside;
  globalThis.__retainedStylistRemoved = removed;
  return [getComputedStyle(outside).color, getComputedStyle(removed).color].join('|');
})()
"#,
        )
        .expect("retained Stylist setup should evaluate");

    assert_eq!(result, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        1
    );

    let remove_result = vm
        .eval(
            r#"
(() => {
  globalThis.__retainedStylistRemoved.remove();
  delete globalThis.__retainedStylistRemoved;
  return getComputedStyle(globalThis.__retainedStylistOutside).color;
})()
"#,
        )
        .expect("retained Stylist removal should evaluate");

    assert_eq!(remove_result, "rgb(1, 2, 3)");
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        1
    );
}

#[test]
fn uppercase_has_selector_child_list_mutation_invalidates_ancestor_dependent_styles() {
    let mut vm = new_storage_test_vm("https://uppercase-has-selector-child-list-style.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outside { color: rgb(255, 0, 0); } body:HAS(#marker) #outside { color: rgb(0, 128, 0); }';
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  body.append(outside, container);
  globalThis.__uppercaseHasOutside = outside;
  globalThis.__uppercaseHasContainer = container;
  return getComputedStyle(outside).color;
})()
"#,
        )
        .expect("uppercase :HAS child-list style setup should evaluate");

    assert_eq!(result, "rgb(255, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let added = vm
        .eval(
            r#"
(() => {
  const marker = document.createElement('span');
  marker.id = 'marker';
  globalThis.__uppercaseHasContainer.appendChild(marker);
  return 'added';
})()
"#,
        )
        .expect("uppercase :HAS marker append should evaluate");

    assert_eq!(added, "added");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let updated = vm
        .eval("getComputedStyle(globalThis.__uppercaseHasOutside).color")
        .expect("uppercase :HAS updated color should evaluate");

    assert_eq!(updated, "rgb(0, 128, 0)");
}
#[test]
fn escaped_has_selector_child_list_mutation_invalidates_ancestor_dependent_styles() {
    let mut vm = new_storage_test_vm("https://escaped-has-selector-child-list-style.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = String.raw`#outside { color: rgb(255, 0, 0); } body:h\61s(#marker) #outside { color: rgb(0, 128, 0); }`;
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const container = document.createElement('section');
  body.append(outside, container);
  globalThis.__escapedHasOutside = outside;
  globalThis.__escapedHasContainer = container;
  return getComputedStyle(outside).color;
})()
"#,
        )
        .expect("escaped :has child-list style setup should evaluate");

    assert_eq!(result, "rgb(255, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let added = vm
        .eval(
            r#"
(() => {
  const marker = document.createElement('span');
  marker.id = 'marker';
  globalThis.__escapedHasContainer.appendChild(marker);
  return 'added';
})()
"#,
        )
        .expect("escaped :has marker append should evaluate");

    assert_eq!(added, "added");
    vm._context_host
        .borrow()
        .drain_pending_style_invalidations_for_document_for_test(document);
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let updated = vm
        .eval("getComputedStyle(globalThis.__escapedHasOutside).color")
        .expect("escaped :has updated color should evaluate");

    assert_eq!(updated, "rgb(0, 128, 0)");
}
#[test]
fn quoted_has_text_does_not_force_full_child_list_style_invalidation() {
    let mut vm = new_storage_test_vm("https://quoted-has-style-cache.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = String.raw`
    /* :has(#marker) should not force full invalidation. */
    #outside { color: rgb(1, 2, 3); }
    #unused::before { content: ":has(#marker)"; }
  `;
  head.appendChild(style);

  const outsideRoot = document.createElement('section');
  const outside = document.createElement('div');
  outside.id = 'outside';
  outsideRoot.appendChild(outside);

  const container = document.createElement('section');
  const marker = document.createElement('span');
  marker.id = 'marker';
  body.append(outsideRoot, container);
  globalThis.__quotedHasContainer = container;
  globalThis.__quotedHasMarker = marker;
  return getComputedStyle(outside).color;
})()
"#,
        )
        .expect("quoted :has style cache setup should evaluate");

    assert_eq!(result, "rgb(1, 2, 3)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let added = vm
        .eval(
            r#"
(() => {
  globalThis.__quotedHasContainer.appendChild(globalThis.__quotedHasMarker);
  return 'added';
})()
"#,
        )
        .expect("quoted :has marker append should evaluate");

    assert_eq!(added, "added");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}
#[test]
fn manual_slot_assignment_suppresses_fallback_layout() {
    let mut vm = new_storage_test_vm("https://html-slot-manual-layout.test/");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const textFallbackHost = document.createElement('div');
  textFallbackHost.id = 'text-fallback-host';
  const elementFallbackHost = document.createElement('div');
  elementFallbackHost.id = 'element-fallback-host';
  textFallbackHost.appendChild(document.createElement('span'));
  elementFallbackHost.appendChild(document.createElement('span'));
  document.body.append(textFallbackHost, elementFallbackHost);

  const textFallbackShadow = textFallbackHost.attachShadow({
    mode: 'open',
    slotAssignment: 'manual'
  });
  textFallbackShadow.innerHTML = '<slot>fallback</slot>';

  const elementFallbackShadow = elementFallbackHost.attachShadow({
    mode: 'open',
    slotAssignment: 'manual'
  });
  elementFallbackShadow.innerHTML = '<slot><span>fallback</span></slot>';
  return 'installed';
})()
"#,
    )
    .expect("manual slot fallback fixture should initialize");
    refresh_layout_for_test(&mut vm);

    let assigned = vm
        .eval(
            r#"
(() => {
  const textFallbackHost = document.getElementById('text-fallback-host');
  const elementFallbackHost = document.getElementById('element-fallback-host');
  const textFallbackSlot = textFallbackHost.shadowRoot.firstChild;
  const elementFallbackSlot = elementFallbackHost.shadowRoot.firstChild;
  const textFallbackBefore = textFallbackHost.offsetHeight;
  const elementFallbackBefore = elementFallbackHost.offsetHeight;
  textFallbackSlot.assign(textFallbackHost.firstChild);
  elementFallbackSlot.assign(elementFallbackHost.firstChild);

  return [
    textFallbackBefore > 0,
    textFallbackSlot.assignedNodes()[0] === textFallbackHost.firstChild,
    elementFallbackBefore > 0,
    elementFallbackSlot.assignedNodes()[0] === elementFallbackHost.firstChild
  ].join('|');
})()
"#,
        )
        .expect("manual slot assignment should suppress fallback layout");
    assert_eq!(assigned, "true|true|true|true");
    refresh_layout_for_test(&mut vm);
    let heights = vm
        .eval(
            "[document.getElementById('text-fallback-host').offsetHeight, document.getElementById('element-fallback-host').offsetHeight].join('|')",
        )
        .expect("assigned manual slot geometry should evaluate after refresh");

    assert_eq!(heights, "0|0");
}
