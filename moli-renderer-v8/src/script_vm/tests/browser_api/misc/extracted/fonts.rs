use super::*;

#[test]
fn font_face_set_load_event_copies_and_freezes_fontfaces() {
    let mut vm = new_storage_test_vm("https://font-face-set-load-event.test/");
    vm.eval(&format!(
        "globalThis.fixtureFontSource = {:?}",
        format!(
            "url({:?})",
            crate::script_vm::tests::browser_api::fonts::fixture_font_url()
        )
    ))
    .unwrap();

    vm.eval(
        r#"
(() => {
  const face = new FontFace('Demo', fixtureFontSource);
  const source = [face];
  const empty = new FontFaceSetLoadEvent('loading');
  const configured = new FontFaceSetLoadEvent('loadingdone', {
    bubbles: true,
    cancelable: true,
    composed: true,
    fontfaces: source
  });
  source.length = 0;

  const throwsTypeError = callback => {
    try {
      callback();
      return false;
    } catch (error) {
      return error instanceof TypeError;
    }
  };

  const fonts = document.implementation.createHTMLDocument('').fonts;
  fonts.add(face);
  let loadingShape = '';
  let doneShape = '';
  fonts.addEventListener('loading', event => {
    loadingShape = [
      event instanceof FontFaceSetLoadEvent,
      event.target === fonts,
      event.currentTarget === fonts,
      event.fontfaces.length
    ].join(':');
  });
  fonts.addEventListener('loadingdone', event => {
    doneShape = [
      event instanceof FontFaceSetLoadEvent,
      event.target === fonts,
      event.currentTarget === fonts,
      event.fontfaces.length,
      event.fontfaces[0] === face,
      Object.isFrozen(event.fontfaces)
    ].join(':');
  });
  fonts.load('10px Demo');

  const descriptor = Object.getOwnPropertyDescriptor(
    FontFaceSetLoadEvent.prototype,
    'fontfaces'
  );
  globalThis.__fontFaceSetEventProbe = {
    surface: [
      typeof FontFaceSetLoadEvent,
      FontFaceSetLoadEvent.length,
      Object.getPrototypeOf(FontFaceSetLoadEvent.prototype) === Event.prototype,
      configured instanceof Event,
      Object.prototype.toString.call(configured)
    ],
    empty: [
      Array.isArray(empty.fontfaces),
      empty.fontfaces.length,
      empty.fontfaces === empty.fontfaces,
      Object.isFrozen(empty.fontfaces)
    ],
    configured: [
      configured.type,
      configured.bubbles,
      configured.cancelable,
      configured.composed,
      configured.fontfaces.length,
      configured.fontfaces[0] === face,
      configured.fontfaces !== source,
      Object.isFrozen(configured.fontfaces)
    ],
    descriptor: [
      typeof descriptor.get,
      descriptor.set,
      descriptor.enumerable,
      descriptor.configurable,
      Object.prototype.hasOwnProperty.call(configured, 'fontfaces')
    ].map(value => value === undefined ? 'undefined' : String(value)),
    errors: [
      throwsTypeError(() => FontFaceSetLoadEvent('loading')),
      throwsTypeError(() => new FontFaceSetLoadEvent()),
      throwsTypeError(() => new FontFaceSetLoadEvent('loading', { fontfaces: [{}] })),
      throwsTypeError(() => new FontFaceSetLoadEvent('loading', { fontfaces: null }))
    ],
    get dispatched() { return [loadingShape, doneShape]; }
  };
})()
"#,
    )
    .expect("FontFaceSetLoadEvent FrozenArray semantics should evaluate");

    run_font_tasks(&mut vm);
    let result = vm
        .eval("JSON.stringify(globalThis.__fontFaceSetEventProbe)")
        .unwrap();
    assert_eq!(
        result,
        r#"{"surface":["function",1,true,true,"[object FontFaceSetLoadEvent]"],"empty":[true,0,true,true],"configured":["loadingdone",true,true,true,1,true,true,true],"descriptor":["function","undefined","true","true","false"],"errors":[true,true,true,true],"dispatched":["true:true:true:0","true:true:true:1:true:true"]}"#
    );
}

#[test]
fn font_face_set_listener_uses_callback_realm_and_exact_window_lifetime() {
    let mut vm = new_parsed_test_vm(
        "https://font-face-set-callback-realm.test/",
        "<!doctype html><html><body></body></html>",
    );

    vm.eval(
        r#"
(() => {
  const iframe = document.createElement("iframe");
  iframe.srcdoc = "<!doctype html><html><body></body></html>";
  document.body.appendChild(iframe);
  globalThis.__fontFaceSetCallbackRealmFrame = iframe;
})()
"#,
    )
    .expect("cross-Realm FontFaceSet listener setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const iframe = __fontFaceSetCallbackRealmFrame;
  const other = iframe.contentWindow;
  const fonts = document.implementation.createHTMLDocument('').fonts;
  globalThis.__fontFaceSetCallbackRealmTarget = fonts;
  globalThis.__fontFaceSetCallbackExpectedRealm = other;
  globalThis.__fontFaceSetCallbackRealmFacts = [];

  const callback = other.Function(
    "event",
    `"use strict";
     parent.__fontFaceSetCallbackRealmFacts.push([
       this === parent.__fontFaceSetCallbackRealmTarget,
       globalThis === parent.__fontFaceSetCallbackExpectedRealm,
       window.event === event,
       event.currentTarget === parent.__fontFaceSetCallbackRealmTarget
     ]);`
  );
  fonts.addEventListener("probe", callback);
  fonts.dispatchEvent(new Event("probe"));

  iframe.remove();
  fonts.dispatchEvent(new Event("probe"));

  return JSON.stringify({
    facts: __fontFaceSetCallbackRealmFacts,
    childDetached: iframe.contentWindow === null
  });
})()
"#,
        )
        .expect("cross-Realm FontFaceSet listener invocation should evaluate");

    assert_eq!(
        result,
        r#"{"facts":[[true,true,true,true]],"childDetached":true}"#
    );
}
#[test]
fn font_face_load_updates_owner_sets_once_and_unlinks_removed_faces() {
    let mut vm = new_storage_test_vm("https://font-face-owner-sets.test/");
    vm.eval(&format!(
        "globalThis.fixtureFontSource = {:?}",
        format!(
            "url({:?})",
            crate::script_vm::tests::browser_api::fonts::fixture_font_url()
        )
    ))
    .unwrap();

    vm.eval(
        r#"
(() => {
  const face = new FontFace('Demo', fixtureFontSource);
  const documentFonts = document.fonts;
  const secondary = document.implementation.createHTMLDocument('').fonts;
  documentFonts.add(face);
  secondary.add(face);

  const events = [];
  const observe = (set, label) => {
    for (const type of ['loading', 'loadingdone']) {
      set.addEventListener(type, event => {
        events.push([
          label,
          event.type,
          event instanceof FontFaceSetLoadEvent,
          event.target === set,
          event.currentTarget === set,
          event.fontfaces.length,
          event.fontfaces.length === 0 || event.fontfaces[0] === face,
          Object.isFrozen(event.fontfaces)
        ].join(':'));
      });
    }
  };
  observe(documentFonts, 'document');
  observe(secondary, 'secondary');

  const documentReadyBefore = documentFonts.ready;
  const secondaryReadyBefore = secondary.ready;
  const firstLoad = face.load();
  const documentReadyAfter = documentFonts.ready;
  const secondaryReadyAfter = secondary.ready;
  const eventCountAfterFirstLoad = events.length;
  const secondLoad = face.load();

  const removed = new FontFace('Removed', 'local("Missing Removed Font 1337")');
  documentFonts.add(removed);
  const removedDeleted = documentFonts.delete(removed);
  const documentReadyBeforeRemovedLoad = documentFonts.ready;
  const eventCountBeforeRemovedLoad = events.length;
  removed.load();

  const clearedSet = document.implementation.createHTMLDocument('').fonts;
  const cleared = new FontFace('Cleared', 'local("Missing Cleared Font 1337")');
  clearedSet.add(cleared);
  const clearedReadyBeforeLoad = clearedSet.ready;
  clearedSet.clear();
  const eventCountBeforeClearedLoad = events.length;
  cleared.load();

  globalThis.__fontFaceOwnerProbe = {
    loads: [firstLoad === face.loaded, secondLoad === face.loaded],
    ready: [
      documentReadyBefore !== documentReadyAfter,
      secondaryReadyBefore !== secondaryReadyAfter,
      documentReadyAfter === documentFonts.ready,
      secondaryReadyAfter === secondary.ready
    ],
    get status() { return [documentFonts.status, secondary.status]; },
    events,
    repeated: events.length === eventCountAfterFirstLoad,
    removed: [
      removedDeleted,
      events.length === eventCountBeforeRemovedLoad,
      documentFonts.ready === documentReadyBeforeRemovedLoad
    ],
    cleared: [
      events.length === eventCountBeforeClearedLoad,
      clearedSet.ready === clearedReadyBeforeLoad,
      clearedSet.status === 'loaded'
    ]
  };
})()
"#,
    )
    .expect("FontFace loads should update each current owner set once");

    run_font_tasks(&mut vm);
    let result = vm
        .eval("JSON.stringify(globalThis.__fontFaceOwnerProbe)")
        .unwrap();
    assert_eq!(
        result,
        r#"{"loads":[true,true],"ready":[true,true,true,true],"status":["loaded","loaded"],"events":["document:loading:true:true:true:0:true:true","secondary:loading:true:true:true:0:true:true","document:loadingdone:true:true:true:1:true:true","secondary:loadingdone:true:true:true:1:true:true"],"repeated":true,"removed":[true,true,true],"cleared":[true,true,true]}"#
    );
}
#[test]
fn stylesheet_font_face_load_updates_document_font_set() {
    let mut vm = new_storage_test_vm("https://stylesheet-font-face-owner.test/");
    vm.eval(&format!(
        "globalThis.fixtureFontSource = {:?}",
        format!(
            "url({:?})",
            crate::script_vm::tests::browser_api::fonts::fixture_font_url()
        )
    ))
    .unwrap();

    vm.eval(
        r#"
(() => {
  const observed = [];
  let face;
  for (const type of ['loading', 'loadingdone']) {
    document.fonts.addEventListener(type, event => {
      observed.push([
        event.type,
        event.fontfaces.length,
        event.fontfaces.length === 0 || event.fontfaces[0] === face,
        Object.isFrozen(event.fontfaces)
      ].join(':'));
    });
  }
  const style = document.createElement('style');
  style.textContent = `@font-face { font-family: "StylesheetOwner"; src: ${fixtureFontSource}; }`;
  (document.head || document.documentElement || document).appendChild(style);
  face = [...document.fonts].find(face => face.family === 'StylesheetOwner');
  const readyBefore = document.fonts.ready;
  const loaded = face.load();
  globalThis.__stylesheetFontFaceProbe = {
    face: face instanceof FontFace,
    loaded: loaded === face.loaded,
    ready: readyBefore !== document.fonts.ready,
    get status() { return document.fonts.status; },
    observed
  };
})()
"#,
    )
    .expect("stylesheet FontFace loads should update document.fonts");

    run_font_tasks(&mut vm);
    let result = vm
        .eval("JSON.stringify(globalThis.__stylesheetFontFaceProbe)")
        .unwrap();
    assert_eq!(
        result,
        r#"{"face":true,"loaded":true,"ready":true,"status":"loaded","observed":["loading:0:true:true","loadingdone:1:true:true"]}"#
    );
}

#[test]
fn document_fonts_tracks_effective_rules_and_native_rule_identity() {
    let mut vm = new_storage_test_vm("https://adopted-stylesheet-effective-font-face.test/");

    let initial = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  document.body || html.appendChild(document.createElement('body'));
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
    @media print { @font-face { font-family: PrintOnly; src: local("Arial"); } }
    @media screen { @font-face { font-family: ScreenOnly; src: local("Arial"); } }
    @supports (display: block) { @font-face { font-family: Supported; src: local("Arial"); } }
    @supports (unknown-prop: impossible) { @font-face { font-family: Unsupported; src: local("Arial"); } }
  `);
  document.adoptedStyleSheets = [sheet];
  globalThis.__effectiveFontSheet = sheet;
  globalThis.__effectiveFonts = document.fonts;
  const screen = [...document.fonts].find(face => face.family === 'ScreenOnly');
  const supported = [...document.fonts].find(face => face.family === 'Supported');
  screen.marker = 'screen';
  supported.marker = 'supported';
  globalThis.__screenFont = screen;
  globalThis.__supportedFont = supported;
  return [...document.fonts].map(face => face.family).sort().join(',');
})()
"#,
        )
        .expect("effective adopted font-face setup should evaluate");

    assert_eq!(initial, "ScreenOnly,Supported");

    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides {
        media: Some("print".to_owned()),
        ..Default::default()
    });
    let print = vm
        .eval(
            r#"
JSON.stringify({
  names: [...globalThis.__effectiveFonts].map(face => face.family).sort(),
  supportedIdentity: [...globalThis.__effectiveFonts].find(face => face.family === 'Supported') === globalThis.__supportedFont,
  supportedMarker: globalThis.__supportedFont.marker
})
"#,
        )
        .expect("print emulation should refresh the retained FontFaceSet");
    assert_eq!(
        print,
        r#"{"names":["PrintOnly","Supported"],"supportedIdentity":true,"supportedMarker":"supported"}"#
    );

    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides::default());
    let identity = vm
        .eval(
            r#"
(() => {
  const screen = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  const beforeDescriptor = screen === globalThis.__screenFont && screen.marker === 'screen';
  globalThis.__effectiveFontSheet.cssRules[1].cssRules[0].style.fontWeight = '700';
  const afterDescriptor = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  const descriptorChangedIdentity = afterDescriptor !== screen && afterDescriptor.marker === undefined;
  afterDescriptor.marker = 'after-descriptor';

  globalThis.__effectiveFontSheet.insertRule('body { color: red; }');
  const afterUnrelatedInsert = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  const unrelatedInsertIdentity = afterUnrelatedInsert === afterDescriptor && afterUnrelatedInsert.marker === 'after-descriptor';

  globalThis.__effectiveFontSheet.replaceSync('@font-face { font-family: ScreenOnly; src: local("Arial"); font-weight: 700; }');
  const afterReplace = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  const replaceChangedIdentity = afterReplace !== afterUnrelatedInsert && afterReplace.marker === undefined;
  afterReplace.marker = 'after-replace';
  globalThis.__effectiveFontSheet.deleteRule(0);
  globalThis.__effectiveFontSheet.insertRule('@font-face { font-family: ScreenOnly; src: local("Arial"); font-weight: 700; }', 0);
  const afterReinsert = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  afterReinsert.marker = 'after-reinsert';

  document.adoptedStyleSheets = [];
  globalThis.__effectiveFontSheet.deleteRule(0);
  globalThis.__effectiveFontSheet.insertRule('@font-face { font-family: ScreenOnly; src: local("Arial"); font-weight: 700; }', 0);
  document.adoptedStyleSheets = [globalThis.__effectiveFontSheet];
  const afterUnadoptedReinsert = [...globalThis.__effectiveFonts].find(face => face.family === 'ScreenOnly');
  return JSON.stringify({
    names: [...globalThis.__effectiveFonts].map(face => face.family).sort(),
    beforeDescriptor,
    descriptorChangedIdentity,
    unrelatedInsertIdentity,
    replaceChangedIdentity,
    reinsertChangedIdentity: afterReinsert !== afterReplace,
    unadoptedReinsertChangedIdentity:
      afterUnadoptedReinsert !== afterReinsert && afterUnadoptedReinsert.marker === undefined
  });
})()
"#,
        )
        .expect("stylesheet FontFace wrappers should follow native rule identity");

    assert_eq!(
        identity,
        r#"{"names":["ScreenOnly"],"beforeDescriptor":true,"descriptorChangedIdentity":true,"unrelatedInsertIdentity":true,"replaceChangedIdentity":true,"reinsertChangedIdentity":true,"unadoptedReinsertChangedIdentity":true}"#
    );
}

#[test]
fn font_face_set_bindings_share_event_target_and_validate_native_receivers() {
    let mut vm = new_storage_test_vm("https://font-face-set-bindings.test/");
    vm.eval(&format!(
            r#"(async () => {{
                {}
                const frame = (document.body || document.documentElement || document)
                    .appendChild(document.createElement('iframe'));
                const child = frame.contentWindow;
                const getter = Object.getOwnPropertyDescriptor(Document.prototype, 'fonts').get;
                const windowless = document.implementation.createHTMLDocument('');
                const mainConstructor = Object.getOwnPropertyDescriptor(window, 'FontFaceSet');
                const childConstructor = Object.getOwnPropertyDescriptor(child, 'FontFaceSet');
                const mainPrototype = FontFaceSet.prototype;
                const childPrototype = child.FontFaceSet.prototype;
                const poison = {{configurable: true, get() {{ throw new Error('author constructor'); }}}};
                let creation;
                try {{
                    Object.defineProperty(window, 'FontFaceSet', poison);
                    Object.defineProperty(child, 'FontFaceSet', poison);
                    const childFonts = getter.call(child.document);
                    creation = [
                        Object.getPrototypeOf(document.fonts) === mainPrototype,
                        Object.getPrototypeOf(windowless.fonts) === mainPrototype,
                        Object.getPrototypeOf(childFonts) === childPrototype,
                        childFonts === child.document.fonts,
                    ];
                }} finally {{
                    Object.defineProperty(window, 'FontFaceSet', mainConstructor);
                    Object.defineProperty(child, 'FontFaceSet', childConstructor);
                }}
                const main = await fontFaceSetBindingsProbe(window, document.fonts);
                const other = await fontFaceSetBindingsProbe(child, child.document.fonts);
                const parentSize = Object.getOwnPropertyDescriptor(FontFaceSet.prototype, 'size').get;
                const childSize = Object.getOwnPropertyDescriptor(child.FontFaceSet.prototype, 'size').get;
                const face = new FontFace('CrossRealm', 'url(unused.ttf)');
                child.FontFaceSet.prototype.add.call(document.fonts, face);
                FontFaceSet.prototype.add.call(child.document.fonts, face);
                const crossRealm = [parentSize.call(child.document.fonts), childSize.call(document.fonts),
                    child.FontFaceSet.prototype.has.call(document.fonts, face)];
                frame.remove();
                let illegal = false;
                try {{ new FontFaceSet([]); }} catch (error) {{ illegal = error instanceof TypeError; }}
                return JSON.stringify({{main, other, crossRealm, illegal, creation}});
            }})().then(
                result => globalThis.__fontFaceSetBindings = result,
                error => globalThis.__fontFaceSetBindings = String(error.stack || error)
            )"#,
            include_str!("../../../../../../tests/fixtures/fontfaceset-bindings.js"),
        ))
        .expect("FontFaceSet binding probe should evaluate");
    let result = vm
        .eval("__fontFaceSetBindings")
        .expect("FontFaceSet binding probe should settle");
    let result: serde_json::Value = serde_json::from_str(&result).unwrap();
    for realm in ["main", "other"] {
        assert_eq!(result[realm]["failures"], serde_json::json!([]), "{result}");
        assert_eq!(result[realm]["checks"], 221, "{result}");
    }
    assert_eq!(result["crossRealm"], serde_json::json!([1, 1, true]));
    assert_eq!(result["illegal"], true);
    assert_eq!(
        result["creation"],
        serde_json::json!([true, true, true, true])
    );
}

#[test]
fn stylesheet_font_faces_use_intrinsics_after_public_constructor_replacement() {
    for materialize_first in [false, true] {
        for replacement in [
            "{ configurable: true, get() { calls++; throw new Error('public getter'); } }",
            "{ configurable: true, value: function() { calls++; throw new Error('public constructor'); } }",
        ] {
            let mut vm = new_storage_test_vm("https://font-face-intrinsic.test/");
            let result = vm.eval(&format!(r#"
(() => {{
  let calls = 0;
  const parent = document.body || document.documentElement || document;
  const frame = parent.appendChild(document.createElement('iframe'));
  return JSON.stringify([window, frame.contentWindow].map(w => {{
    const original = {materialize_first} ? w.FontFace : null;
    Object.defineProperty(w, 'FontFace', {replacement});
    const d = w.document, fonts = d.fonts;
    const style = d.createElement('style');
    style.textContent = '@font-face {{ font-family: OriginalFace; src: local(OriginalFace); }}';
    (d.head || d.documentElement || d).appendChild(style);
    const first = Array.from(fonts)[0];
    style.setAttribute('data-irrelevant', 'value');
    const stable = Array.from(fonts)[0] === first;
    style.sheet.insertRule('@font-face {{ font-family: Inserted; src: local(Inserted); }}', 1);
    const faces = Array.from(fonts);
    const result = {{
      families: faces.map(face => face.family),
      realm: faces.every(face => Object.getPrototypeOf(face).constructor instanceof w.Function),
      prototype: !original || faces.every(face => Object.getPrototypeOf(face) === original.prototype),
      stable: stable && faces[0] === first,
      collection: fonts === d.fonts,
      calls
    }};
    style.remove();
    result.removed = fonts.size === 0;
    return result;
  }}));
}})()
"#)).expect("CSS font faces should bypass replaced public constructors");
            let expected = serde_json::json!({
                "families": ["OriginalFace", "Inserted"], "realm": true, "prototype": true,
                "stable": true, "collection": true, "calls": 0, "removed": true,
            });
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&result).unwrap(),
                serde_json::json!([expected, expected]),
                "materialized: {materialize_first}, replacement: {replacement}"
            );
        }
    }
}

#[test]
fn linked_source_install_projects_font_faces_before_its_load_event() {
    let mut vm = new_storage_test_vm("https://linked-font-projection.test/");
    let request_url = url::Url::parse("https://linked-font-projection.test/fonts.css").unwrap();
    let initial = vm
        .eval(
            r#"
(() => {
  const parent = document.head || document.documentElement || document;
  const fonts = document.fonts;
  const link = document.createElement('link');
  link.id = 'linked-font-owner';
  link.rel = 'stylesheet';
  link.href = '/fonts.css';
  parent.appendChild(link);
  return fonts.size;
})()
"#,
        )
        .expect("linked font projection setup should evaluate");
    let owner = native_element_handle_by_id(&vm, "linked-font-owner");
    install_linked_stylesheet_for_test(
        &mut vm,
        owner,
        request_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "@font-face { font-family: LinkedFace; src: url(linked.woff2); }".to_owned(),
            request_url.clone(),
        )
        .with_sheet_url(request_url),
    );
    let result = vm
        .eval(
            r#"
(() => {
  const fonts = document.fonts;
  const installed = Array.from(fonts, face => face.family).join(',');
  document.getElementById('linked-font-owner').remove();
  return [installed, fonts.size].join('|');
})()
"#,
        )
        .expect("linked font source projection should be live before event dispatch");

    assert_eq!(format!("{initial}|{result}"), "0|LinkedFace|0");
}

#[test]
fn cssom_mutation_burst_defers_font_face_projection_until_observation() {
    let mut vm = new_storage_test_vm("https://cssom-font-projection-batch.test/");

    let initial = vm
        .eval(
            r#"
(() => {
  const parent = document.head || document.documentElement || document;
  const style = document.createElement('style');
  style.textContent = `
    @font-face { font-family: BatchedFace; src: local("Arial"); }
    .item-0 { color: red; }
  `;
  parent.appendChild(style);
  globalThis.__batchedFontSheet = style.sheet;
  return document.fonts.size;
})()
"#,
        )
        .expect("font projection setup should evaluate");
    assert_eq!(initial, "1");

    crate::live_stylesheet::reset_live_stylesheet_font_face_projection_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  for (let i = 1; i <= 1000; i += 1) {
    globalThis.__batchedFontSheet.cssRules[1].selectorText = `.item-${i}`;
  }
  return [document.fonts.size, document.fonts.size].join(':');
})()
"#,
        )
        .expect("batched stylesheet mutations should evaluate");
    assert_eq!(result, "1:1");
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_font_face_projection_count_for_test(),
        1
    );

    let result = vm
        .eval(
            r#"
(() => {
  globalThis.__batchedFontSheet.cssRules[0].style.fontWeight = '700';
  return document.fonts.size;
})()
"#,
        )
        .expect("font descriptor mutation should evaluate");
    assert_eq!(result, "1");
    assert_eq!(
        crate::live_stylesheet::live_stylesheet_font_face_projection_count_for_test(),
        2
    );
}

#[test]
fn css_owner_changes_prepare_font_projections_only_for_exposed_collections() {
    use crate::native_bridge::document::take_owner_font_face_projection_count_for_test;
    let mut vm = new_storage_test_vm("https://lazy-font-projection.test/");
    take_owner_font_face_projection_count_for_test();
    vm.eval(
        r#"
      globalThis.lazyStyle = document.createElement('style');
      (document.head || document.documentElement || document).appendChild(lazyStyle);
      globalThis.heldSheets = document.styleSheets;
      for (let i = 0; i < 64; i++) {
        lazyStyle.textContent = `@font-face { font-family: Face${i}; src: local(Face${i}); }
          #styled { color: rgb(1, 2, 3); }`;
      }
      globalThis.styled = document.createElement('div'); styled.id = 'styled';
      (document.body || document.documentElement || document).appendChild(styled);
      'ready'
    "#,
    )
    .unwrap();
    assert_eq!(
        take_owner_font_face_projection_count_for_test(),
        0,
        "unobserved FontFaceSets must not prepare owner projections"
    );
    assert_eq!(
        vm.eval("[heldSheets.length, getComputedStyle(styled).color].join('|')")
            .unwrap(),
        "1|rgb(1, 2, 3)"
    );
    assert_eq!(
        take_owner_font_face_projection_count_for_test(),
        0,
        "native styling and exposed StyleSheetLists do not consume JS font projections"
    );
    assert_eq!(vm.eval("globalThis.heldFonts = document.fonts; Array.from(heldFonts, face => face.family).join(',')").unwrap(), "Face63");
    assert_eq!(
        take_owner_font_face_projection_count_for_test(),
        1,
        "first observation prepares the current native state once"
    );
    assert_eq!(
        vm.eval(
            r#"
      lazyStyle.textContent = '@font-face { font-family: UpdatedFace; src: local(UpdatedFace); }';
      Array.from(heldFonts, face => face.family).join(',')
    "#
        )
        .unwrap(),
        "UpdatedFace"
    );
    assert!(
        take_owner_font_face_projection_count_for_test() > 0,
        "already held FontFaceSets must update without rereading Document.fonts"
    );
    assert_eq!(vm.eval("lazyStyle.remove(); [heldFonts.size, heldSheets.length, heldFonts === document.fonts].join('|')").unwrap(), "0|0|true");
}

async fn eval_owned_font_loading_fixture(url: &str, script: &str) -> String {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(url, &loader);
    vm.eval(&format!(
        "globalThis.ownedFontFixture = null; ({script}).then(         value => ownedFontFixture = value, error => ownedFontFixture = String(error));"
    ))
    .expect("schedule native font loading");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(ownedFontFixture !== null)",
        "true",
        "font payload should settle through owner tasks",
    )
    .await;
    vm.eval("ownedFontFixture").expect("read font result")
}

#[tokio::test]
async fn font_face_owned_binary_and_data_url_validation_accept_real_fonts() {
    for bytes in [
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../moli-layout/tests/fixtures/moli-ahem.ttf"
        ))
        .as_slice(),
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../moli-layout/tests/fixtures/moli-ahem.woff2"
        ))
        .as_slice(),
    ] {
        let input = serde_json::to_string(bytes).unwrap();
        let script = format!(
            r#"
(async () => {{
  const bytes = Uint8Array.from({input});
  const url = 'data:application/octet-stream;base64,' + btoa(String.fromCharCode(...bytes));
  const faces = [new FontFace('Binary', bytes), new FontFace('DataUrl', `url("${{url}}")`)];
  globalThis.__ownedFontProbe = {{
    status: faces.map(face => face.status),
    promises: faces.map(face => face.load() === face.loaded),
    settled: ['pending', 'pending'],
    inputIntact: bytes.length === {length} && bytes[0] === {first}
  }};
  faces.forEach((face, index) => face.loaded.then(
    () => {{ __ownedFontProbe.settled[index] = 'loaded'; }},
    error => {{ __ownedFontProbe.settled[index] = error.name; }}
  ));
  await Promise.all(faces.map(face => face.loaded));
  return JSON.stringify(__ownedFontProbe);
}})()
"#,
            length = bytes.len(),
            first = bytes[0],
        );
        let result =
            eval_owned_font_loading_fixture("https://font-face-owned-validation.test/", &script)
                .await;
        assert_eq!(
            result,
            r#"{"status":["loaded","unloaded"],"promises":[true,true],"settled":["loaded","loaded"],"inputIntact":true}"#
        );
    }
}

#[tokio::test]
async fn font_face_rejects_malformed_string_and_magic_prefixed_payloads() {
    let result = eval_owned_font_loading_fixture(
        "https://font-face-payload-validation.test/",
        r#"
(async () => {
  const invalidSource = new FontFace('InvalidSource', 'garbage');
  const invalidUrl = new FontFace(
    'InvalidUrl',
    'url("data:font/woff2;base64,d09GMmdhcmJhZ2U=")'
  );
  const invalidBytes = new FontFace(
    'InvalidBytes',
    new TextEncoder().encode('wOF2garbage')
  );
  const faces = [invalidSource, invalidUrl, invalidBytes];
  const initial = faces.map(face => face.status);
  const promises = faces.map(face => face.load().then(
    () => 'resolved',
    error => error.name
  ));
  return JSON.stringify({
    initial,
    settled: await Promise.all(promises)
  });
})()
"#,
    )
    .await;

    assert_eq!(
        result,
        r#"{"initial":["error","unloaded","error"],"settled":["SyntaxError","NetworkError","SyntaxError"]}"#
    );
}

#[tokio::test]
async fn font_face_invalid_data_url_uses_later_sources_without_eager_loading() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://font-face-data-url-fallback.test/",
        &loader,
    );
    vm.eval(&format!(
        "globalThis.fontFixtureSource = {:?}",
        format!(
            "url({:?})",
            crate::script_vm::tests::browser_api::fonts::fixture_font_url()
        )
    ))
    .unwrap();
    vm.eval(
        r#"
globalThis.fontDataFallback = {done: false, result: null, error: null};
(async () => {
  const face = new FontFace(
    'FallbackFace',
    'url("data:font/woff2;base64,d09GMmdhcmJhZ2U="), ' + fontFixtureSource
  );
  const loaded = face.loaded;
  const before = face.status;
  const returned = face.load();
  const value = await returned;
  return {
    before,
    returnedLoaded: returned === loaded,
    resolvedSelf: value === face,
    stableLoaded: face.loaded === loaded,
    final: face.status
  };
})().then(
  result => { fontDataFallback.result = result; fontDataFallback.done = true; },
  error => { fontDataFallback.error = String(error); fontDataFallback.done = true; }
);
"#,
    )
    .unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(fontDataFallback.done)",
        "true",
        "font data source fallback",
    )
    .await;
    assert_eq!(vm.eval("fontDataFallback.error === null").unwrap(), "true");
    assert_eq!(
        vm.eval("JSON.stringify(fontDataFallback.result)").unwrap(),
        r#"{"before":"unloaded","returnedLoaded":true,"resolvedSelf":true,"stableLoaded":true,"final":"loaded"}"#
    );
}
