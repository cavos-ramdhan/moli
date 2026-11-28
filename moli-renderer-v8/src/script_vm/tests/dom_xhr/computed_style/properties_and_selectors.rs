use super::*;

#[test]
fn computed_style_index_enumeration_does_not_rematerialize_world_per_standard_property() {
    let mut vm = new_storage_test_vm("https://computed-style-index-cost.test/");
    vm.eval(
        r#"
const target = document.createElement('div');
target.id = 'target';
(document.body || document.documentElement || document).appendChild(target);
globalThis.__computedStyleForIndexCost = getComputedStyle(target);
"#,
    )
    .expect("computed-style fixture should initialize");
    let update_materializations_before = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();

    let length = vm
        .eval("String(__computedStyleForIndexCost.length)")
        .expect("computed style length should be readable");
    let after_length = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    vm.eval("String(__computedStyleForIndexCost[0])")
        .expect("first indexed computed property should be readable");
    let after_index = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    vm.eval("String(__computedStyleForIndexCost.item(0))")
        .expect("first computed style item should be readable");
    let after_item = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    vm.eval("String(0 in __computedStyleForIndexCost)")
        .expect("first computed style index should be queryable");
    let after_query = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let count = vm
        .eval("String(Array.from(__computedStyleForIndexCost).length)")
        .expect("computed properties should be enumerable")
        .parse::<u64>()
        .expect("computed property count");

    let update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test()
        .saturating_sub(update_materializations_before);
    assert!(count >= 266, "unexpectedly narrow computed style: {count}");
    assert_eq!(
        after_length.saturating_sub(update_materializations_before),
        1
    );
    assert_eq!(after_index.saturating_sub(after_length), 0);
    assert_eq!(after_item.saturating_sub(after_index), 0);
    assert_eq!(after_query.saturating_sub(after_item), 0);
    assert!(
        update_materializations <= 8,
        "indexed enumeration materialized {update_materializations} style-world updates for {count} properties; \
         length={length}, deltas length/index/item/query={}/{}/{}/{}",
        after_length.saturating_sub(update_materializations_before),
        after_index.saturating_sub(after_length),
        after_item.saturating_sub(after_index),
        after_query.saturating_sub(after_item),
    );
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_computed_style_bulk_read_prepares_dirty_world_once_and_reuses_clean_world() {
    let mut vm = new_storage_test_vm("https://computed-style-inspector-bulk.test/");
    vm.eval(
        r#"
const style = document.createElement('style');
style.textContent = `#target {
  animation-timeline: auto;
  animation-range-start: entry 10%;
  animation-range-end: exit 20%;
  background-position-x: 25%;
  column-span: all;
  column-width: 12px;
  font-variant-alternates: historical-forms;
  font-variant-emoji: emoji;
  font-variant-position: super;
  grid-auto-columns: 17px;
  object-fit: cover;
  overflow-wrap: anywhere;
  pointer-events: none;
  white-space-collapse: preserve;
  zoom: 125%;
}`;
(document.head || document.documentElement || document).appendChild(style);
const target = document.createElement('div');
target.id = 'target';
target.style.setProperty('--inspector-token', 'present');
(document.body || document.documentElement || document).appendChild(target);
const unrelatedHost = document.createElement('div');
(document.body || document.documentElement || document).appendChild(unrelatedHost);
unrelatedHost.attachShadow({ mode: 'open' }).innerHTML =
  '<style>:host { color: rgb(1, 2, 3); }</style><span>unrelated</span>';
"#,
    )
    .expect("inspector computed-style fixture should initialize");
    let target = element_handle_by_id(&vm, "target");
    let update_materializations_before = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let property_reads_before = vm
        ._context_host
        .borrow()
        .stylo_computed_style_property_reads_for_test();

    let properties = vm
        .computed_style_properties_for_inspector_handle(target)
        .expect("computed-style observation succeeds")
        .expect("live element should resolve");

    let update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test()
        .saturating_sub(update_materializations_before);
    let property_reads = vm
        ._context_host
        .borrow()
        .stylo_computed_style_property_reads_for_test()
        .saturating_sub(property_reads_before);
    assert_eq!(
        update_materializations, 1,
        "one inspector bulk read must materialize one style-world update"
    );
    assert!(properties.len() >= 267);
    assert!(
        property_reads.saturating_mul(4) < properties.len() as u64,
        "bulk serialization re-entered Stylo {property_reads} times for {} projected properties",
        properties.len(),
    );
    let properties = properties
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();
    for (name, expected) in [
        ("animation-timeline", "auto"),
        ("animation-range-start", "entry 10%"),
        ("animation-range-end", "exit 20%"),
        ("background-position-x", "25%"),
        ("column-span", "all"),
        ("column-width", "12px"),
        ("font-variant-alternates", "historical-forms"),
        ("font-variant-emoji", "emoji"),
        ("font-variant-position", "super"),
        ("grid-auto-columns", "17px"),
        ("object-fit", "cover"),
        ("overflow-wrap", "anywhere"),
        ("pointer-events", "none"),
        ("white-space-collapse", "preserve"),
        ("zoom", "1.25"),
        ("--inspector-token", "present"),
    ] {
        assert_eq!(properties.get(name).map(String::as_str), Some(expected));
    }

    let clean_update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let clean_full_snapshots = vm
        ._context_host
        .borrow()
        .style_world_full_snapshots_for_test();
    let clean_properties = vm
        .computed_style_properties_for_inspector_handle(target)
        .expect("computed-style observation succeeds")
        .expect("a clean retained world should remain readable");
    assert_eq!(clean_properties.len(), properties.len());
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        clean_update_materializations,
        "a clean inspector bulk read must not materialize a style-world update"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_full_snapshots_for_test(),
        clean_full_snapshots,
        "a clean inspector bulk read must not materialize a full style-world snapshot"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_computed_style_bulk_read_handles_large_inherited_custom_property_sets() {
    const CUSTOM_PROPERTY_COUNT: usize = 512;
    let mut vm = new_storage_test_vm("https://computed-style-inspector-many-custom.test/");
    vm.eval(&format!(
        r#"
CSS.registerProperty({{
  name: '--non-inherited-bulk',
  syntax: '*',
  inherits: false,
  initialValue: 'registered-initial'
}});
const style = document.createElement('style');
style.textContent = `:root {{${{Array.from(
  {{ length: {CUSTOM_PROPERTY_COUNT} }},
  (_, index) => `--bulk-${{String(index).padStart(4, '0')}}: value-${{index}};`
).join('')}}--removed-bulk: ancestor;}}
#target {{ --removed-bulk: initial; --non-inherited-bulk: registered-local; }}`;
(document.head || document.documentElement || document).appendChild(style);
const target = document.createElement('div');
target.id = 'target';
(document.body || document.documentElement || document).appendChild(target);
"#,
    ))
    .expect("large custom-property fixture should initialize");
    let target = element_handle_by_id(&vm, "target");

    for observation in 0..2 {
        let properties = vm
            .computed_style_properties_for_inspector_handle(target)
            .expect("computed-style observation succeeds")
            .expect("live element should resolve");
        assert_eq!(
            properties
                .iter()
                .filter(|(name, _)| name.starts_with("--bulk-"))
                .count(),
            CUSTOM_PROPERTY_COUNT,
            "observation {observation} lost custom properties",
        );
        let properties = properties
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        for (name, expected) in [
            ("--bulk-0000", "value-0"),
            ("--bulk-0256", "value-256"),
            ("--bulk-0511", "value-511"),
            ("--non-inherited-bulk", "registered-local"),
        ] {
            assert_eq!(
                properties.get(name).map(String::as_str),
                Some(expected),
                "observation {observation} returned the wrong value for {name}",
            );
        }
        assert!(
            !properties.contains_key("--removed-bulk"),
            "observation {observation} exposed a tombstoned inherited value",
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_computed_style_bulk_read_uses_child_document_scope_and_viewport() {
    let mut vm = new_storage_test_vm("https://computed-style-inspector-child.test/");
    vm.eval(
        r#"
const frame = document.createElement('iframe');
frame.id = 'inspector-child-frame';
frame.style.width = '200px';
frame.style.height = '100px';
(document.body || document.documentElement || document).appendChild(frame);
const childDocument = frame.contentWindow.document;
childDocument.open();
childDocument.write(`
  <style>
    #inspector-child-target {
      color: rgb(255, 0, 0);
      pointer-events: auto;
      width: 10px;
    }
    @media (width: 200px) {
      #inspector-child-target {
        color: rgb(0, 128, 0);
        pointer-events: none;
        width: 50vw;
        --child-inspector-token: child;
      }
    }
  </style>
  <body><div id="inspector-child-target"></div></body>`);
childDocument.close();
"#,
    )
    .expect("child inspector computed-style fixture should initialize");
    let target = element_handle_by_id(&vm, "inspector-child-target");

    let properties = vm
        .computed_style_properties_for_inspector_handle(target)
        .expect("computed-style observation succeeds")
        .expect("child-frame element should resolve")
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();
    for (name, expected) in [
        ("color", "rgb(0, 128, 0)"),
        ("pointer-events", "none"),
        ("width", "100px"),
        ("--child-inspector-token", "child"),
    ] {
        assert_eq!(properties.get(name).map(String::as_str), Some(expected));
    }

    vm.eval("document.getElementById('inspector-child-frame').style.display = 'none'")
        .expect("child frame should become hidden");
    assert_eq!(
        vm.computed_style_properties_for_inspector_handle(target)
            .unwrap(),
        Some(Vec::new()),
        "an existing element in a hidden child frame has an empty computed declaration",
    );
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_computed_style_bulk_read_reuses_clean_shadow_world() {
    let mut vm = new_storage_test_vm("https://computed-style-inspector-shadow.test/");
    vm.eval(
        r#"
const host = document.createElement('div');
(document.body || document.documentElement || document).appendChild(host);
host.attachShadow({ mode: 'open' }).innerHTML = `
  <style>
    #inspector-shadow-target {
      color: rgb(1, 2, 3);
      pointer-events: none;
      --shadow-inspector-token: shadow;
    }
  </style>
  <div id="inspector-shadow-target"></div>`;
"#,
    )
    .expect("shadow inspector computed-style fixture should initialize");
    let target = element_handle_by_id(&vm, "inspector-shadow-target");
    let update_materializations_before = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();

    let properties = vm
        .computed_style_properties_for_inspector_handle(target)
        .expect("computed-style observation succeeds")
        .expect("shadow element should resolve")
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();

    let update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test()
        .saturating_sub(update_materializations_before);
    assert_eq!(
        update_materializations, 1,
        "one shadow-target inspector bulk read must materialize one style-world update",
    );
    for (name, expected) in [
        ("color", "rgb(1, 2, 3)"),
        ("pointer-events", "none"),
        ("--shadow-inspector-token", "shadow"),
    ] {
        assert_eq!(properties.get(name).map(String::as_str), Some(expected));
    }

    let clean_update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let clean_properties = vm
        .computed_style_properties_for_inspector_handle(target)
        .expect("computed-style observation succeeds")
        .expect("clean shadow target should resolve");
    assert_eq!(clean_properties.len(), properties.len());
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        clean_update_materializations,
        "a clean ShadowRoot observation must not rebuild TreeScope inputs"
    );
}

#[test]
fn child_frame_css_register_property_is_scoped_to_child_document_world() {
    let mut vm = new_storage_test_vm("https://child-register-property-scope.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));

  CSS.registerProperty({
    name: '--cross-doc-token',
    syntax: '<length>',
    initialValue: '9px',
    inherits: false
  });

  const active = document.createElement('div');
  active.id = 'active-register-target';
  active.style.cssText = '--cross-doc-token: rgb(1, 2, 3); width: var(--cross-doc-token);';
  body.appendChild(active);

  const frame = document.createElement('iframe');
  frame.id = 'register-child-frame';
  body.appendChild(frame);
  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write('<body><div id="child-register-target" style="--cross-doc-token: 8px; color: var(--cross-doc-token)"></div></body>');
  childDocument.close();

  childWindow.CSS.registerProperty({
    name: '--cross-doc-token',
    syntax: '<color>',
    initialValue: 'rgb(4, 5, 6)',
    inherits: false
  });

  const childTarget = childDocument.getElementById('child-register-target');
  return [
    getComputedStyle(active).width,
    childWindow.getComputedStyle(childTarget).color,
    childWindow.CSS !== CSS
  ].join('|');
})()
"#,
        )
        .expect("child frame CSS.registerProperty should evaluate");

    assert_eq!(result, "9px|rgb(4, 5, 6)|true");

    let active_document = vm.document_runtime.dom_host().document_handle();
    let child_document = child_document_handle_for_frame_id(&vm, "register-child-frame");
    assert!(computed_style_cache_entry_count_for_document(&vm, active_document) > 0);
    assert!(computed_style_cache_entry_count_for_document(&vm, child_document) > 0);
}

#[test]
fn isolated_world_css_register_property_uses_root_document_world() {
    let mut vm = new_storage_test_vm("https://isolated-register-property-scope.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const target = document.createElement('div');
  target.id = 'isolated-register-target';
  target.style.cssText = '--isolated-token: 12px; color: var(--isolated-token);';
  body.appendChild(target);
  return getComputedStyle(target).color;
})()
"#,
        )
        .expect("isolated CSS.registerProperty setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    let cache_entries = computed_style_cache_entry_count_for_document(&vm, document);
    assert!(cache_entries > 0);
    let stylist_identity = vm.retained_stylist_identity_for_document_for_test(document);
    let rebuilds = vm.retained_style_system_rebuild_count_for_document_for_test(document);
    let updates = vm.retained_style_system_update_count_for_document_for_test(document);

    let context_id = vm
        .create_isolated_world("style-register-property-test", false)
        .expect("isolated world should be created");
    let registered = vm
        .eval_in_isolated_context(
            context_id,
            r#"
(() => {
  CSS.registerProperty({
    name: '--isolated-token',
    syntax: '<color>',
    initialValue: 'rgb(10, 20, 30)',
    inherits: false
  });
  return typeof CSS.registerProperty;
})()
"#,
        )
        .expect("isolated CSS.registerProperty should evaluate");

    assert_eq!(registered, "function");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, document),
        cache_entries,
        "registerProperty must defer invalidation until the next style observation"
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        stylist_identity,
        "registerProperty must keep the existing document Stylist"
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        rebuilds
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        updates,
        "registerProperty must only mark the style world dirty"
    );

    let resolved = vm
        .eval(
            r#"
(() => getComputedStyle(document.getElementById('isolated-register-target')).color)()
"#,
        )
        .expect("default world computed style should use isolated registration");

    assert_eq!(resolved, "rgb(10, 20, 30)");
    assert!(computed_style_cache_entry_count_for_document(&vm, document) > 0);
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        stylist_identity
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        rebuilds
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        updates + 1,
        "the first post-registration observation must update the retained Stylist once"
    );
}

#[test]
fn popup_css_register_property_uses_popup_document_world() {
    let mut vm = new_storage_test_vm("https://popup-register-property-scope.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const active = document.createElement('div');
  active.id = 'active-popup-register-target';
  active.style.cssText = '--popup-token: 12px; color: var(--popup-token);';
  body.appendChild(active);

  const popup = open('about:blank');
  globalThis.__styleRegisterPopup = popup;
  const popupBody = popup.document.body || popup.document.documentElement || popup.document;
  const target = popup.document.createElement('div');
  target.id = 'popup-register-target';
  target.style.cssText = '--popup-token: 12px; color: var(--popup-token);';
  popupBody.appendChild(target);
  const plain = popup.document.createElement('div');
  plain.id = 'popup-plain-color-target';
  plain.style.cssText = 'color: rgb(7, 8, 9); width: 25%; height: 50%;';
  popupBody.appendChild(plain);

  return [
    getComputedStyle(active).color,
    popup.getComputedStyle(target).color,
    popup.getComputedStyle(plain).color,
    popup.getComputedStyle(plain).width,
    popup.getComputedStyle(plain).height,
    plain.getAttribute('style'),
    popup.CSS !== CSS
  ].join('|');
})()
"#,
        )
        .expect("popup CSS.registerProperty setup should evaluate");

    assert_eq!(
        initial,
        "rgb(0, 0, 0)|rgb(0, 0, 0)|rgb(7, 8, 9)|480px|540px|color: rgb(7, 8, 9); width: 25%; height: 50%;|true"
    );
    let popup_document = owner_document_handle_for_element_id(&vm, "popup-register-target");
    assert_ne!(popup_document, document);
    let document_cache_entries = computed_style_cache_entry_count_for_document(&vm, document);
    let popup_cache_entries = computed_style_cache_entry_count_for_document(&vm, popup_document);
    assert!(document_cache_entries > 0);
    assert!(popup_cache_entries > 0);
    let document_stylist_identity = vm.retained_stylist_identity_for_document_for_test(document);
    let popup_stylist_identity = vm.retained_stylist_identity_for_document_for_test(popup_document);
    let document_rebuilds = vm.retained_style_system_rebuild_count_for_document_for_test(document);
    let popup_rebuilds =
        vm.retained_style_system_rebuild_count_for_document_for_test(popup_document);
    let document_updates = vm.retained_style_system_update_count_for_document_for_test(document);
    let popup_updates = vm.retained_style_system_update_count_for_document_for_test(popup_document);
    assert!(!registered_custom_property_for_document(
        &vm,
        document,
        "--popup-token"
    ));
    assert!(!registered_custom_property_for_document(
        &vm,
        popup_document,
        "--popup-token"
    ));

    let registered = vm
        .eval(
            r#"
(() => {
  __styleRegisterPopup.CSS.registerProperty({
    name: '--popup-token',
    syntax: '<color>',
    initialValue: 'rgb(40, 50, 60)',
    inherits: false
  });
  return typeof __styleRegisterPopup.CSS.registerProperty;
})()
"#,
        )
        .expect("popup CSS.registerProperty should evaluate");

    assert_eq!(registered, "function");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, document),
        document_cache_entries
    );
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, popup_document),
        popup_cache_entries,
        "popup registration must defer invalidation until its next observation"
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        document_stylist_identity
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(popup_document),
        popup_stylist_identity
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        document_rebuilds
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(popup_document),
        popup_rebuilds
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        document_updates
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(popup_document),
        popup_updates,
        "registration must only mark the popup style world dirty"
    );
    assert!(!registered_custom_property_for_document(
        &vm,
        document,
        "--popup-token"
    ));
    assert!(registered_custom_property_for_document(
        &vm,
        popup_document,
        "--popup-token"
    ));

    let resolved = vm
        .eval(
            r#"
(() => {
  const active = document.getElementById('active-popup-register-target');
  const popupTarget = __styleRegisterPopup.document.getElementById('popup-register-target');
  return [
    getComputedStyle(active).color,
    __styleRegisterPopup.getComputedStyle(popupTarget).color,
    __styleRegisterPopup.getComputedStyle(popupTarget).getPropertyValue('color'),
    __styleRegisterPopup.getComputedStyle(popupTarget).getPropertyValue('--popup-token')
  ].join('|');
})()
"#,
        )
        .expect("computed styles should use each document registration");

    assert_eq!(
        resolved,
        "rgb(0, 0, 0)|rgb(40, 50, 60)|rgb(40, 50, 60)|rgb(40, 50, 60)"
    );
    assert!(computed_style_cache_entry_count_for_document(&vm, document) > 0);
    assert!(computed_style_cache_entry_count_for_document(&vm, popup_document) > 0);
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        document_stylist_identity
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(popup_document),
        popup_stylist_identity
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        document_rebuilds
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(popup_document),
        popup_rebuilds
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        document_updates,
        "reading the clean opener document must not update its style world"
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(popup_document),
        popup_updates + 1,
        "the first popup observation must update its retained Stylist once"
    );
}

#[test]
fn popup_held_computed_style_wrapper_is_empty_after_about_blank_navigation() {
    let mut vm = new_storage_test_vm("https://popup-held-computed-navigation.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const popup = open('about:blank');
  const target = popup.document.createElement('div');
  target.id = 'popup-held-computed-target';
  target.style.cssText = 'color: rgb(11, 22, 33);';
  popup.document.body.appendChild(target);
  const held = popup.getComputedStyle(target);
  const oldDocument = popup.document;
  const before = [held.color, held.length > 200].join(':');

  popup.location.href = 'about:blank?next';
  const replacement = popup.document.createElement('div');
  replacement.id = 'popup-held-computed-replacement';
  replacement.style.cssText = 'color: rgb(44, 55, 66);';
  popup.document.body.appendChild(replacement);

  return [
    before,
    popup.location.href,
    popup.document !== oldDocument,
    held.color,
    held.length,
    popup.getComputedStyle(replacement).color
  ].join('|');
})()
"#,
        )
        .expect("popup held computed style navigation should evaluate");

    assert_eq!(
        result,
        "rgb(11, 22, 33):true|about:blank?next|true||0|rgb(44, 55, 66)"
    );
    let retired_popup_document =
        owner_document_handle_for_element_id(&vm, "popup-held-computed-target");
    let current_popup_document =
        owner_document_handle_for_element_id(&vm, "popup-held-computed-replacement");
    assert_ne!(retired_popup_document, current_popup_document);
    assert!(!vm.document_style_world_is_active_for_test(retired_popup_document));
    assert!(vm.document_style_world_is_active_for_test(current_popup_document));
}

#[tokio::test]
async fn popup_held_computed_style_wrapper_is_empty_after_loaded_navigation() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_page_task_executor_test_vm_with_loader(
        "https://popup-held-loaded-computed-navigation.test/",
        &loader,
    );

    let setup = vm
        .eval(
            r#"
(() => {
  const popup = open('about:blank');
  globalThis.__popupLoadedComputedReady = false;
  globalThis.__popupLoadedComputedPopup = popup;
  const target = popup.document.createElement('div');
  target.style.cssText = 'color: rgb(11, 22, 33);';
  popup.document.body.appendChild(target);
  globalThis.__popupLoadedComputedHeld = popup.getComputedStyle(target);
  globalThis.__popupLoadedComputedOldDocument = popup.document;
  const html = `<!doctype html><body>
    <div id="replacement" style="color: rgb(44, 55, 66)">replacement</div>
    <script>opener.__popupLoadedComputedReady = true;<\/script>
  </body>`;
  globalThis.__popupLoadedComputedUrl =
    URL.createObjectURL(new Blob([html], { type: 'text/html' }));
  popup.location.href = __popupLoadedComputedUrl;
  return [
    __popupLoadedComputedHeld.color,
    __popupLoadedComputedHeld.length > 200,
    String(__popupLoadedComputedReady),
    popup.location.href === __popupLoadedComputedUrl
  ].join('|');
})()
"#,
        )
        .expect("popup loaded held computed style setup should evaluate");

    assert_eq!(setup, "rgb(11, 22, 33)|true|false|true");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__popupLoadedComputedReady)",
        "true",
        "loaded popup document should run",
    )
    .await;

    let result = vm
        .eval(
            r#"
(() => {
  const popup = __popupLoadedComputedPopup;
  const replacement = popup.document.getElementById('replacement');
  return [
    popup.document !== __popupLoadedComputedOldDocument,
    __popupLoadedComputedHeld.color,
    __popupLoadedComputedHeld.length,
    popup.getComputedStyle(replacement).color,
    popup.location.href === __popupLoadedComputedUrl
  ].join('|');
})()
"#,
        )
        .expect("popup loaded held computed style result should evaluate");

    assert_eq!(result, "true||0|rgb(44, 55, 66)|true");
}

#[test]
fn target_selector_fragment_change_invalidates_held_computed_style() {
    let mut vm = new_parsed_test_vm(
        "https://target-held-style.test/#old",
        r#"
        <html>
          <head>
            <style>
              .probe { color: rgb(0, 0, 0); }
              #old:target { color: rgb(255, 0, 0); }
              #new:target { color: rgb(0, 128, 0); }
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
  globalThis.__targetOldStyle = getComputedStyle(oldTarget);
  globalThis.__targetNewStyle = getComputedStyle(newTarget);
  return [globalThis.__targetOldStyle.color, globalThis.__targetNewStyle.color].join('|');
})()
"#,
        )
        .expect("target selector held style setup should evaluate");

    assert_eq!(setup, "rgb(255, 0, 0)|rgb(0, 0, 0)");
    let generation_before_fragment =
        vm.computed_style_cache_generation_for_document_for_test(document);

    let replaced = vm
        .eval(
            r#"
(() => {
  history.replaceState(null, '', '#new');
  const result = [globalThis.__targetOldStyle.color, globalThis.__targetNewStyle.color].join('|');
  delete globalThis.__targetOldStyle;
  delete globalThis.__targetNewStyle;
  return result;
})()
"#,
        )
        .expect("target selector held style mutation should evaluate");

    assert_eq!(replaced, "rgb(0, 0, 0)|rgb(0, 128, 0)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_fragment,
        "targeted :target invalidation should not bump the retained style generation"
    );
}

#[test]
fn child_frame_target_selector_invalidation_uses_child_document_world() {
    let mut vm = new_storage_test_vm("https://child-target-style-cache.test/");

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const activeStyle = document.createElement('style');
  activeStyle.textContent = '#active-target-cache { color: rgb(1, 2, 3); }';
  head.appendChild(activeStyle);
  const active = document.createElement('div');
  active.id = 'active-target-cache';
  body.appendChild(active);
  globalThis.__childTargetActiveStyle = getComputedStyle(active);

  const frame = document.createElement('iframe');
  frame.id = 'target-child-frame';
  body.appendChild(frame);
  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write(`
    <style>
      .probe { color: rgb(4, 5, 6); }
      #old:target { color: rgb(7, 8, 9); }
      #new:target { color: rgb(10, 11, 12); }
    </style>
    <body>
      <div id="old" class="probe"></div>
      <div id="new" class="probe"></div>
    </body>
  `);
  childDocument.close();
  childWindow.history.replaceState(null, '', '#old');
  globalThis.__childTargetFrame = frame;
  globalThis.__childTargetOldStyle =
    childWindow.getComputedStyle(childDocument.getElementById('old'));
  globalThis.__childTargetNewStyle =
    childWindow.getComputedStyle(childDocument.getElementById('new'));

  return [
    globalThis.__childTargetActiveStyle.color,
    globalThis.__childTargetOldStyle.color,
    globalThis.__childTargetNewStyle.color
  ].join('|');
})()
"#,
        )
        .expect("child frame target style setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(7, 8, 9)|rgb(4, 5, 6)");
    let active_document = vm.document_runtime.dom_host().document_handle();
    let child_document = child_document_handle_for_frame_id(&vm, "target-child-frame");
    let active_cache_before = computed_style_cache_entry_count_for_document(&vm, active_document);
    assert!(active_cache_before > 0);
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, child_document),
        2
    );

    let replaced = vm
        .eval(
            r#"
(() => {
  const childWindow = globalThis.__childTargetFrame.contentWindow;
  childWindow.history.replaceState(null, '', '#new');
  const result = [
    globalThis.__childTargetOldStyle.color,
    globalThis.__childTargetNewStyle.color
  ].join('|');
  delete globalThis.__childTargetFrame;
  delete globalThis.__childTargetOldStyle;
  delete globalThis.__childTargetNewStyle;
  delete globalThis.__childTargetActiveStyle;
  return result;
})()
"#,
        )
        .expect("child frame target style mutation should evaluate");

    assert_eq!(replaced, "rgb(4, 5, 6)|rgb(10, 11, 12)");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, active_document),
        active_cache_before,
        "child target invalidation should not clear active document cache"
    );
    assert!(
        computed_style_cache_entry_count_for_document(&vm, child_document) > 0,
        "child target invalidation should keep style work in the child document world"
    );
}
