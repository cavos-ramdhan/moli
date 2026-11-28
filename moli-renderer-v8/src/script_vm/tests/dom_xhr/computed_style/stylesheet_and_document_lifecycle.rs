use super::*;

#[test]
fn lazy_pseudo_computed_style_reuses_and_clears_cache() {
    let mut vm = new_storage_test_vm("https://lazy-pseudo-computed-cache.test/");
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#file::file-selector-button { color: rgb(0, 255, 0); }';
  head.appendChild(style);

  globalThis.__lazyPseudoFile = document.createElement('input');
  globalThis.__lazyPseudoFile.id = 'file';
  globalThis.__lazyPseudoFile.type = 'file';
  body.appendChild(globalThis.__lazyPseudoFile);

  const buttonStyle = getComputedStyle(globalThis.__lazyPseudoFile, '::file-selector-button');
  return [buttonStyle.color, buttonStyle.backgroundColor].join('|');
})()
"#,
        )
        .expect("lazy pseudo cache setup should evaluate");

    assert_eq!(result, "rgb(0, 255, 0)|rgba(0, 0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        2
    );

    let removed = vm
        .eval(
            r#"
(() => {
  globalThis.__lazyPseudoFile.remove();
  delete globalThis.__lazyPseudoFile;
  return 'removed';
})()
"#,
        )
        .expect("lazy pseudo cached node removal should evaluate");

    assert_eq!(removed, "removed");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );
}

#[test]
fn computed_style_uses_stylesheet_source_base_urls() {
    let mut vm = new_storage_test_vm("https://stylesheet-base.test/page/index.html");
    let stylesheet_url = url::Url::parse("https://stylesheet-base.test/assets/app.css").unwrap();
    let stylesheet_final_url =
        url::Url::parse("https://stylesheet-base.test/final/app.css").unwrap();
    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || document.documentElement || document;
  const base = document.createElement('base');
  base.href = 'https://stylesheet-base.test/base/';
  head.appendChild(base);

  const link = document.createElement('link');
  link.id = 'source-base-link';
  link.rel = 'stylesheet';
  link.href = '../assets/app.css';
  head.appendChild(link);
  if (!document.body) {
    html.appendChild(document.createElement('body'));
  }

})()
"#,
    )
    .expect("linked stylesheet base URL setup should evaluate");
    let link = element_handle_by_id(&vm, "source-base-link");
    install_linked_stylesheet_for_test(
        &mut vm,
        link,
        stylesheet_url.clone(),
        crate::style_engine::StyloStylesheetSource::new(
            "body { background-image: url(img/linked.png); }".to_owned(),
            stylesheet_final_url,
        )
        .with_sheet_url(stylesheet_url),
    );

    let result = vm
        .eval(
            r#"
(() => {
  const linked = getComputedStyle(document.body).backgroundImage;
  const sheet = new CSSStyleSheet({ baseURL: 'https://constructed-base.test/styles/sheet.css' });
  sheet.replaceSync('body { background-image: url(img/adopted.png); }');
  document.adoptedStyleSheets = [sheet];
  const adopted = getComputedStyle(document.body).backgroundImage;

  return `${linked}|${adopted}`;
})()
"#,
        )
        .expect("computed stylesheet base URL probe should evaluate");

    assert_eq!(
        result,
        r#"url("https://stylesheet-base.test/final/img/linked.png")|url("https://constructed-base.test/styles/img/adopted.png")"#
    );
}

#[test]
fn inline_cssom_rule_inserted_before_target_connection_applies_later() {
    let mut vm = new_storage_test_vm("https://inline-sheet-before-target.test/");

    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.appendChild(document.createTextNode(''));
  head.appendChild(style);
  style.sheet.insertRule('#target { margin-left: 2px; }');
})()
"#,
    )
    .expect("inline CSSOM rule setup should evaluate");

    vm.sync_live_document_style_sources();

    let result = vm
        .eval(
            r#"
(() => {
  const body = document.body;
  const target = document.createElement('div');
  target.id = 'target';
  body.appendChild(target);
  const beforeDomMutation = getComputedStyle(target).marginLeft;
  document.querySelector('style').textContent = '#target { margin-left: 3px; }';
  const afterDomMutation = getComputedStyle(target).marginLeft;
  return `${beforeDomMutation}|${afterDomMutation}`;
})()
"#,
        )
        .expect("inline CSSOM rule should apply to targets connected later");

    assert_eq!(result, "2px|3px");
}

#[test]
fn transformed_oversized_inline_iframe_uses_its_containing_block_percentage_basis() {
    let mut vm = new_storage_test_vm("https://inline-iframe-percentage-size.test/");

    let result = eval_with_layout_publications(&mut vm,
            r#"
(function* () {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const container = document.createElement('div');
  container.style.cssText = 'width:auto;max-width:200px;height:100px;overflow:hidden';
  const frame = document.createElement('iframe');
  frame.style.cssText = 'width:calc(100% / 0.8);height:50px;border:0;transform:scale(0.8);transform-origin:0 0';
  container.appendChild(frame);
  body.appendChild(container);
  yield; // Publish this scene before reading its geometry.
  const rect = frame.getBoundingClientRect();
  return [
    frame.offsetWidth,
    frame.clientWidth,
    rect.width
  ].join('|');
})()
"#,
        )
        .expect("transformed inline iframe geometry should evaluate");

    assert_eq!(result, "250|250|200");
}

#[test]
fn computed_horizontal_margin_reads_preserve_retained_style_viewport_context() {
    let mut vm = new_storage_test_vm("https://computed-margin-retained-context.test/");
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
    let document = vm.document_handle_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = `
    #margin-parent { width: 400px; }
    #margin-child {
      display: block;
      width: 200px;
      margin-left: auto;
      margin-right: auto;
    }`;
  head.appendChild(style);

  const parent = document.createElement('div');
  parent.id = 'margin-parent';
  const child = document.createElement('div');
  child.id = 'margin-child';
  parent.appendChild(child);
  body.appendChild(parent);

  const computed = getComputedStyle(child);
  let values = '';
  for (let i = 0; i < 16; i += 1) {
    values = [
      computed.marginLeft,
      computed.width,
      computed.container,
      computed.containerType
    ].join('|');
  }
  return values;
})()
"#,
        )
        .expect("horizontal margin reads should preserve the full viewport context");

    assert_eq!(result, "100px|200px|none|normal");
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        1,
        "nested width resolution must not replace the 800x600 viewport with a width-only key",
    );
}

#[test]
fn child_computed_horizontal_margin_reads_preserve_retained_style_viewport_context() {
    let mut vm = new_storage_test_vm("https://child-computed-margin-retained-context.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const body = document.body || document.documentElement || document;
  const frame = document.createElement('iframe');
  frame.id = 'margin-context-frame';
  frame.style.width = '400px';
  frame.style.height = '250px';
  body.appendChild(frame);

  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write(`
    <style>
      #margin-parent { width: 300px; }
      #margin-child {
        display: block;
        width: 100px;
        margin-left: auto;
        margin-right: auto;
      }
    </style>
    <body>
      <div id="margin-parent">
        <div id="margin-child"></div>
      </div>
    </body>`);
  childDocument.close();

  const computed = childWindow.getComputedStyle(
    childDocument.getElementById('margin-child')
  );
  let values = '';
  for (let i = 0; i < 16; i += 1) {
    values = [
      computed.marginLeft,
      computed.width,
      computed.container,
      computed.containerType
    ].join('|');
  }
  return values;
})()
"#,
        )
        .expect("child horizontal margin reads should preserve the iframe viewport context");

    assert_eq!(result, "100px|100px|none|normal");
    let child_document = child_document_handle_for_frame_id(&vm, "margin-context-frame");
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(child_document),
        1,
        "nested child width resolution must preserve the iframe viewport height and screen",
    );
}

#[test]
fn root_relative_font_sizes_follow_the_document_root_font_size() {
    let mut vm = new_parsed_test_vm(
        "https://root-font-size.test/",
        r#"<!doctype html>
        <style>
          html { font-size: 10px; }
          html::before { content: "Root"; display: block; font-size: 2.4rem; width: 6rem; }
          .title { font-size: 2.4rem; line-height: 3.2rem; width: 4rem; }
        </style>
        <div class="title">Title</div>"#,
    );
    let measure = r#"(() => {
        const title = document.querySelector('.title');
        const style = getComputedStyle(title);
        const before = getComputedStyle(document.documentElement, '::before');
        return [style.fontSize, style.lineHeight, style.width, before.fontSize, before.width].join('|');
    })()"#;

    assert_eq!(vm.eval(measure).unwrap(), "24px|32px|40px|24px|60px");

    vm.eval("document.documentElement.style.fontSize = '20px'")
        .unwrap();
    assert_eq!(vm.eval(measure).unwrap(), "48px|64px|80px|48px|120px");

    vm.set_viewport_surface(Some(crate::protocol_types::ViewportSurface {
        inner_width: 800,
        inner_height: 600,
        ..Default::default()
    }))
    .unwrap();
    vm.eval("document.body.innerHTML = '<div class=title>New title</div>'")
        .unwrap();
    publish_layout_for_test(&mut vm);
    assert_eq!(vm.eval(measure).unwrap(), "48px|64px|80px|48px|120px");
    assert_eq!(
        vm.eval("document.querySelector('.title').getBoundingClientRect().width")
            .unwrap(),
        "80"
    );
}

#[test]
fn discarded_root_pseudo_cannot_cache_lengths_using_the_old_root_font_size() {
    let url = "https://discarded-root-pseudo.test/";
    let markup = r#"<!doctype html>
    <style>
      html { font-size: 10px; }
      html::before, span { content: none; display: inline-block; width: 6rem; }
    </style>
    <span id="probe">Probe</span>"#;

    let mut vm = new_parsed_test_vm(url, markup);
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('probe')).width")
            .expect("first style read should resolve the span width"),
        "60px"
    );
    drop(vm);

    let mut vm = new_rendered_test_vm(url, markup);
    assert_eq!(
        vm.eval("document.getElementById('probe').getBoundingClientRect().width")
            .expect("first layout should use the same span width"),
        "60"
    );
}

#[test]
fn root_relative_units_follow_the_document_root_line_height_and_font() {
    let url = "https://root-relative-units.test/";
    let markup = r#"<!doctype html>
    <style>
      html { font: 20px/1.5 Ahem; }
      html::before { content: ""; }
      html::before, .probe {
        display: block;
        font: 7px/9px monospace;
        width: 2rch;
        height: 2rlh;
      }
    </style>
    <div class="probe"></div>"#;
    let measure = r#"(() => {
        const before = getComputedStyle(document.documentElement, '::before');
        const probe = getComputedStyle(document.querySelector('.probe'));
        return [before.width, before.height, probe.width, probe.height].join('|');
    })()"#;

    let mut vm = new_parsed_test_vm(url, markup);
    assert_eq!(vm.eval(measure).unwrap(), "40px|60px|40px|60px");

    vm.eval("document.documentElement.style.lineHeight = '40px'")
        .unwrap();
    assert_eq!(vm.eval(measure).unwrap(), "40px|80px|40px|80px");

    vm.eval("document.documentElement.style.fontFamily = 'monospace'")
        .unwrap();
    assert_eq!(vm.eval(measure).unwrap(), "20px|80px|20px|80px");
    vm.eval("document.documentElement.style.lineHeight = 'normal'")
        .unwrap();
    assert_eq!(
        vm.eval("parseFloat(getComputedStyle(document.querySelector('.probe')).height) > 0")
            .unwrap(),
        "true"
    );
    drop(vm);

    let mut vm = new_rendered_test_vm(url, markup);
    assert_eq!(vm.eval(measure).unwrap(), "40px|60px|40px|60px");
    assert_eq!(
        vm.eval(
            r#"(() => {
                const {width, height} = document.querySelector('.probe').getBoundingClientRect();
                return [width, height].join('|');
            })()"#
        )
        .unwrap(),
        "40|60"
    );

    vm.set_viewport_surface(Some(crate::protocol_types::ViewportSurface {
        inner_width: 800,
        inner_height: 600,
        ..Default::default()
    }))
    .unwrap();
    assert_eq!(
        vm.eval(
            r#"(() => {
                document.body.insertAdjacentHTML('beforeend', '<div id="new-probe" class="probe"></div>');
                const style = getComputedStyle(document.getElementById('new-probe'));
                return [style.width, style.height].join('|');
            })()"#
        )
        .unwrap(),
        "40px|60px"
    );
}

#[test]
fn held_main_document_computed_styles_follow_repeated_viewport_surface_changes() {
    let mut vm = new_storage_test_vm("https://held-main-viewport-units.test/");
    let surface = |inner_width, inner_height| crate::protocol_types::ViewportSurface {
        inner_width,
        inner_height,
        outer_width: inner_width,
        outer_height: inner_height,
        device_pixel_ratio: 1.0,
        screen_width: 1920,
        screen_height: 1080,
        screen_avail_width: 1920,
        screen_avail_height: 1040,

        ..Default::default()
    };
    vm.set_viewport_surface(Some(surface(1000, 800)))
        .expect("initial viewport surface should update");

    let before = vm
        .eval(
            r#"
(() => {
  const style = document.createElement('style');
  style.textContent = `
    #held-main-viewport-target {
      position: absolute;
      width: 10vw;
      height: 10vh;
      --pseudo-width: 5vw;
    }
    #held-main-viewport-target::before {
      content: "viewport";
      width: var(--pseudo-width);
      height: 2vmin;
    }
    @media (min-width: 1px) {
      #held-main-viewport-target { left: 50vw; }
    }`;
  (document.head || document.documentElement || document).appendChild(style);
  const target = document.createElement('div');
  target.id = 'held-main-viewport-target';
  target.style.paddingLeft = '12vw';
  (document.body || document.documentElement || document).appendChild(target);
  const held = getComputedStyle(target);
  const heldBefore = getComputedStyle(target, '::before');
  globalThis.__heldMainViewportStyles = { target, held, heldBefore };
  return [
    innerWidth,
    innerHeight,
    held.width,
    held.height,
    held.paddingLeft,
    held.left,
    heldBefore.width,
    heldBefore.height
  ].join('|');
})()
"#,
        )
        .expect("main-document viewport-unit styles should be cached");
    assert_eq!(before, "1000|800|100px|80px|120px|500px|50px|16px");
    let document = vm.document_handle_for_test();
    let updates = vm.retained_style_system_update_count_for_document_for_test(document);
    let stylist = vm.retained_stylist_identity_for_document_for_test(document);

    vm.set_viewport_surface(Some(surface(500, 400)))
        .expect("smaller viewport surface should update");
    let smaller = vm
        .eval(
            r#"
(() => {
  const { target, held, heldBefore } = __heldMainViewportStyles;
  const fresh = getComputedStyle(target);
  const freshBefore = getComputedStyle(target, '::before');
  return [
    innerWidth,
    innerHeight,
    held.width,
    held.height,
    held.paddingLeft,
    held.left,
    heldBefore.width,
    heldBefore.height,
    fresh.width,
    freshBefore.width
  ].join('|');
})()
"#,
        )
        .expect("held styles should observe the smaller viewport");
    assert_eq!(smaller, "500|400|50px|40px|60px|250px|25px|8px|50px|25px");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        updates + 1,
        "one viewport transition should update the retained document world once",
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        stylist,
        "viewport changes must retain the Document Stylist",
    );

    vm.set_viewport_surface(Some(surface(1000, 800)))
        .expect("restored viewport surface should update");
    let restored = vm
        .eval(
            r#"
(() => {
  const { held, heldBefore } = __heldMainViewportStyles;
  return [
    innerWidth,
    innerHeight,
    held.width,
    held.height,
    held.paddingLeft,
    held.left,
    heldBefore.width,
    heldBefore.height
  ].join('|');
})()
"#,
        )
        .expect("held styles should observe the restored viewport");
    assert_eq!(restored, "1000|800|100px|80px|120px|500px|50px|16px");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        updates + 2,
        "each distinct viewport transition should produce one retained update",
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        stylist,
    );
}

#[test]
fn cached_child_viewport_units_update_after_the_iframe_viewport_changes() {
    let mut vm = new_storage_test_vm("https://cached-child-viewport-units.test/");

    let before = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const frame = document.createElement('iframe');
  frame.id = 'cached-viewport-unit-frame';
  frame.style.cssText = 'width:200px;height:160px';
  (document.body || document.documentElement || document).appendChild(frame);
  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write(`
    <style>
      #target {
        position: absolute;
        width: 10vw;
        height: 10vh;
        padding-left: calc(5vw + 8px);
      }
      @media (min-width: 1px) {
        #target { left: 50vw; }
      }
    </style>
    <body><div id="target"></div></body>`);
  childDocument.close();
  const target = childDocument.getElementById('target');
  const held = childWindow.getComputedStyle(target);
yield; // Publish this scene before reading its geometry.
  frame.getBoundingClientRect();
  globalThis.__cachedViewportUnitFixture = { frame, childWindow, target, held };
  return [
    childWindow.innerWidth,
    childWindow.innerHeight,
    held.width,
    held.height,
    held.paddingLeft,
    held.left
  ].join('|');
})()
"#,
    )
    .expect("the child viewport-unit style should be cached before resize");
    assert_eq!(before, "200|160|20px|16px|18px|100px");
    let child_document = child_document_handle_for_frame_id(&vm, "cached-viewport-unit-frame");
    let updates = vm.retained_style_system_update_count_for_document_for_test(child_document);

    let after = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const { frame, childWindow, target, held } = __cachedViewportUnitFixture;
  frame.style.width = '100px';
  frame.style.height = '80px';
yield; // Publish this scene before reading its geometry.
  const frameWidth = frame.getBoundingClientRect().width;
  const heldValues = [held.width, held.height, held.paddingLeft, held.left];
  const fresh = childWindow.getComputedStyle(target);
  return [
    frameWidth,
    childWindow.innerWidth,
    childWindow.innerHeight,
    ...heldValues,
    fresh.width,
    fresh.height
  ].join('|');
})()
"#,
    )
    .expect("the same cached child element should observe the resized iframe viewport");
    // The iframe's border box includes the 2px UA border on each side.
    assert_eq!(after, "104|100|80|10px|8px|13px|50px|10px|8px");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        updates + 1,
        "one iframe viewport change should update its retained style world exactly once",
    );
}

#[test]
fn nested_iframe_cached_viewport_units_follow_recursive_frame_resizes() {
    let mut vm = new_storage_test_vm("https://nested-cached-viewport-units.test/");

    let before = vm
        .eval(
            r#"
(() => {
  const outerFrame = document.createElement('iframe');
  outerFrame.id = 'nested-viewport-outer-frame';
  outerFrame.style.cssText = 'width:200px;height:160px;border:0';
  (document.body || document.documentElement || document).appendChild(outerFrame);

  const outerWindow = outerFrame.contentWindow;
  const outerDocument = outerWindow.document;
  outerDocument.open();
  outerDocument.write(`
    <style>
      html, body { margin: 0; width: 100%; height: 100%; }
      #nested-viewport-inner-frame {
        display: block;
        width: 50%;
        height: 50%;
        border: 0;
      }
    </style>
    <body><iframe id="nested-viewport-inner-frame"></iframe></body>`);
  outerDocument.close();

  const innerFrame = outerDocument.getElementById('nested-viewport-inner-frame');
  const innerWindow = innerFrame.contentWindow;
  const innerDocument = innerWindow.document;
  innerDocument.open();
  innerDocument.write(`
    <style>
      #nested-viewport-target {
        width: 10vw;
        height: 10vh;
        padding-left: 5vmin;
      }
    </style>
    <body><div id="nested-viewport-target"></div></body>`);
  innerDocument.close();

  outerFrame.getBoundingClientRect();
  innerFrame.getBoundingClientRect();
  const target = innerDocument.getElementById('nested-viewport-target');
  const held = innerWindow.getComputedStyle(target);
  globalThis.__nestedViewportUnitFixture = {
    outerFrame,
    innerFrame,
    outerWindow,
    innerWindow,
    target,
    held
  };
  return [
    outerWindow.innerWidth,
    outerWindow.innerHeight,
    innerWindow.innerWidth,
    innerWindow.innerHeight,
    held.width,
    held.height,
    held.paddingLeft
  ].join('|');
})()
"#,
        )
        .expect("nested viewport-unit styles should be cached");
    assert_eq!(before, "200|160|100|80|10px|8px|4px");
    let inner_document = child_document_handle_for_frame_id(&vm, "nested-viewport-inner-frame");
    let updates = vm.retained_style_system_update_count_for_document_for_test(inner_document);
    let stylist = vm.retained_stylist_identity_for_document_for_test(inner_document);

    let query = r#"
(() => {
  const {
    outerFrame,
    innerFrame,
    outerWindow,
    innerWindow,
    target,
    held
  } = __nestedViewportUnitFixture;
  outerFrame.style.width = '100px';
  outerFrame.style.height = '80px';
  outerFrame.getBoundingClientRect();
  innerFrame.getBoundingClientRect();
  const heldValues = [held.width, held.height, held.paddingLeft];
  const fresh = innerWindow.getComputedStyle(target);
  return [
    outerWindow.innerWidth,
    outerWindow.innerHeight,
    innerWindow.innerWidth,
    innerWindow.innerHeight,
    ...heldValues,
    fresh.width,
    fresh.height
  ].join('|');
})()
"#;
    let after = vm
        .eval(query)
        .expect("warm queries refresh invalidated frame viewports");
    assert_eq!(after, "100|80|50|40|5px|4px|2px|5px|4px");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(inner_document),
        updates + 1,
        "warm observation must consume the changed viewport once"
    );
    publish_layout_for_test(&mut vm);
    let refreshed = vm
        .eval(query)
        .expect("explicit refresh retains the already current recursive frame viewports");
    assert_eq!(refreshed, "100|80|50|40|5px|4px|2px|5px|4px");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(inner_document),
        updates + 1,
        "explicit refresh must not consume the viewport transition a second time",
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(inner_document),
        stylist,
        "recursive iframe resizing must retain the innermost Stylist",
    );
}

#[test]
fn child_document_mixed_style_observations_do_not_churn_the_retained_world() {
    let mut vm = new_storage_test_vm("https://child-style-observation-context.test/");
    let warmup = vm
        .eval(
            r#"
(() => {
  const frame = document.createElement('iframe');
  frame.id = 'mixed-observation-frame';
  frame.style.cssText = 'width: 240px; height: 160px';
  (document.body || document.documentElement || document).appendChild(frame);

  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write(`
    <style>#mixed-observation-target { color: rgb(0, 128, 0); }</style>
    <style media="(max-width: 300px)">
      .narrow-child-rule { display: block; }
    </style>
    <style media="(min-width: 700px)">
      .wide-child-rule { display: block; }
    </style>
    <body><div id="mixed-observation-target"
      style="font-size: 16px; transition-duration: calc(1s); text-size-adjust: calc(100%)"
    >child text</div></body>`);
  childDocument.close();

  const shadowHost = childDocument.createElement('section');
  childDocument.body.appendChild(shadowHost);
  shadowHost.attachShadow({ mode: 'open' }).innerHTML = `
    <style media="(max-width: 300px)">:host { display: block; }</style>
    <span>shadow text</span>`;

  const target = childDocument.getElementById('mixed-observation-target');
  globalThis.__mixedStyleObservation = { childWindow, target };
  return [
    target.checkVisibility(),
    target.innerText,
    childWindow.getComputedStyle(target).color
  ].join('|');
})()
"#,
        )
        .expect("mixed child-document style observation fixture should initialize");
    assert_eq!(warmup, "true|child text|rgb(0, 128, 0)");

    let child_document = child_document_handle_for_frame_id(&vm, "mixed-observation-frame");
    let child_updates = vm.retained_style_system_update_count_for_document_for_test(child_document);
    let child_stylist = vm.retained_stylist_identity_for_document_for_test(child_document);
    #[cfg(debug_assertions)]
    let invariant_checks = vm
        ._context_host
        .borrow()
        .completed_style_observation_stability_check_count_for_document_for_test(child_document);
    let materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let dom_version = vm._context_host.borrow().dom_host().dom_version();
    let (_, viewport_cache_misses, viewport_cache_entries) = vm
        ._context_host
        .borrow()
        .inferred_frame_style_viewport_cache_observability();

    let visibility_result = vm
        .eval(
            r#"
(() => {
  const { target } = __mixedStyleObservation;
  let visible = 0;
  for (let index = 0; index < 12; index += 1) {
    visible += target.checkVisibility() ? 1 : 0;
  }
  return String(visible);
})()
"#,
        )
        .expect("repeated child checkVisibility observations should remain stable");
    assert_eq!(visibility_result, "12");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        child_updates,
        "child checkVisibility must use the child style environment",
    );

    let inner_text_result = vm
        .eval(
            r#"
(() => {
  const { target } = __mixedStyleObservation;
  let length = 0;
  for (let index = 0; index < 12; index += 1) {
    length += target.innerText.length;
  }
  return String(length);
})()
"#,
        )
        .expect("repeated child innerText observations should remain stable");
    assert_eq!(inner_text_result, "120");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        child_updates,
        "child innerText must use the child style environment",
    );

    let computed_result = vm
        .eval(
            r#"
(() => {
  const { childWindow, target } = __mixedStyleObservation;
  let length = 0;
  for (let index = 0; index < 12; index += 1) {
    length += childWindow.getComputedStyle(target).color.length;
  }
  return String(length);
})()
"#,
        )
        .expect("repeated child computed-style observations should remain stable");
    assert_eq!(computed_result, "168");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        child_updates,
        "child getComputedStyle must retain the child style environment",
    );

    let mixed_result = vm
        .eval(
            r#"
(() => {
  const { childWindow, target } = __mixedStyleObservation;
  let checksum = 0;
  for (let index = 0; index < 12; index += 1) {
    checksum += target.checkVisibility() ? 1 : 0;
    checksum += target.innerText.length;
    checksum += childWindow.getComputedStyle(target).color.length;
  }
  return String(checksum);
})()
"#,
        )
        .expect("mixed child-document style observations should remain stable");
    assert_eq!(mixed_result, "300");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        child_updates,
        "alternating child DOM APIs must not change the retained child style environment",
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(child_document),
        child_stylist,
        "alternating child DOM APIs must retain the same child Stylist",
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        materializations,
        "alternating child DOM APIs must not materialize clean style-world updates",
    );
    assert_eq!(
        vm._context_host.borrow().dom_host().dom_version(),
        dom_version,
        "installing an existing child document wrapper must not report a DOM mutation",
    );
    let (_, final_viewport_cache_misses, final_viewport_cache_entries) = vm
        ._context_host
        .borrow()
        .inferred_frame_style_viewport_cache_observability();
    assert_eq!(
        final_viewport_cache_misses, viewport_cache_misses,
        "clean child style observations must reuse the inferred iframe viewport",
    );
    assert_eq!(final_viewport_cache_entries, viewport_cache_entries);
    #[cfg(debug_assertions)]
    assert!(
        vm._context_host
            .borrow()
            .completed_style_observation_stability_check_count_for_document_for_test(
                child_document,
            )
            > invariant_checks,
        "independent child DOM API operations must be compared by the persistent style-world invariant",
    );
}

#[test]
fn layout_publishes_authoritative_iframe_viewport_without_style_world_ping_pong() {
    let mut vm = new_storage_test_vm("https://authoritative-child-style-viewport.test/");
    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const frame = document.createElement('iframe');
  frame.id = 'authoritative-style-viewport-frame';
  frame.style.cssText = [
    'box-sizing:border-box',
    'width:200px',
    'height:160px',
    'padding:20px',
    'border:10px solid black'
  ].join(';');
  (document.body || document.documentElement || document).appendChild(frame);

  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write(`
    <style>
      body { color: rgb(0, 0, 0); }
      @media (width: 200px) { body { color: rgb(200, 0, 0); } }
      @media (width: 140px) { body { color: rgb(0, 140, 0); } }
    </style>
    <body>authoritative viewport</body>`);
  childDocument.close();

  const beforeLayout = childWindow.getComputedStyle(childDocument.body).color;
yield; // Publish this scene before reading its geometry.
  const frameWidth = frame.getBoundingClientRect().width;
  const afterLayout = childWindow.getComputedStyle(childDocument.body).color;
  globalThis.__authoritativeStyleViewport = { frame, childWindow, childDocument };
  return [beforeLayout, frameWidth, childWindow.innerWidth, afterLayout].join('|');
})()
"#,
    )
    .expect("layout should publish an exact iframe content viewport");

    assert_eq!(result, "rgb(200, 0, 0)|200|140|rgb(0, 140, 0)");
    let child_document =
        child_document_handle_for_frame_id(&vm, "authoritative-style-viewport-frame");
    let updates = vm.retained_style_system_update_count_for_document_for_test(child_document);

    let stable = vm
        .eval(
            r#"
(() => {
  const { frame, childWindow, childDocument } = __authoritativeStyleViewport;
  let stable = true;
  for (let index = 0; index < 8; index += 1) {
    stable &&= childWindow.getComputedStyle(childDocument.body).color === 'rgb(0, 140, 0)';
    stable &&= childDocument.body.innerText === 'authoritative viewport';
    stable &&= frame.getBoundingClientRect().width === 200;
    stable &&= childWindow.innerWidth === 140;
  }
  return String(stable);
})()
"#,
        )
        .expect("published iframe viewport should remain stable across DOM APIs");
    assert_eq!(stable, "true");
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(child_document),
        updates,
        "automatic and layout observations must converge on the published iframe content viewport",
    );
}

#[test]
fn nested_child_mixed_style_observations_keep_each_document_viewport() {
    let mut vm = new_storage_test_vm("https://nested-style-observation-context.test/");
    let warmup = vm
        .eval(
            r#"
(() => {
  const outerFrame = document.createElement('iframe');
  outerFrame.id = 'mixed-observation-outer-frame';
  outerFrame.style.cssText = 'width: 500px; height: 300px';
  (document.body || document.documentElement || document).appendChild(outerFrame);

  const outerWindow = outerFrame.contentWindow;
  const outerDocument = outerWindow.document;
  outerDocument.open();
  outerDocument.write(`
    <style media="(width: 500px)">body { color: rgb(1, 2, 3); }</style>
    <body><iframe id="mixed-observation-inner-frame"
      style="width: 180px; height: 90px"></iframe></body>`);
  outerDocument.close();

  const innerFrame = outerDocument.getElementById('mixed-observation-inner-frame');
  const innerWindow = innerFrame.contentWindow;
  const innerDocument = innerWindow.document;
  innerDocument.open();
  innerDocument.write(`
    <style>#mixed-observation-nested-target { color: rgb(0, 128, 0); }</style>
    <style media="(max-width: 200px)">
      .narrow-nested-rule { display: block; }
    </style>
    <style media="(min-width: 700px)">
      .wide-nested-rule { display: block; }
    </style>
    <body><div id="mixed-observation-nested-target">nested text</div></body>`);
  innerDocument.close();

  const target = innerDocument.getElementById('mixed-observation-nested-target');
  target.checkVisibility();
  outerWindow.getComputedStyle(innerFrame).display;
  const color = innerWindow.getComputedStyle(target).color;
  globalThis.__nestedMixedStyleObservation = { innerWindow, target };
  return color;
})()
"#,
        )
        .expect("nested mixed style observation fixture should initialize");
    assert_eq!(warmup, "rgb(0, 128, 0)");

    let documents = [
        vm.document_handle_for_test(),
        child_document_handle_for_frame_id(&vm, "mixed-observation-outer-frame"),
        child_document_handle_for_frame_id(&vm, "mixed-observation-inner-frame"),
    ];
    let updates = documents
        .map(|document| vm.retained_style_system_update_count_for_document_for_test(document));
    let stylists =
        documents.map(|document| vm.retained_stylist_identity_for_document_for_test(document));
    let dom_version = vm._context_host.borrow().dom_host().dom_version();
    let (_, viewport_cache_misses, viewport_cache_entries) = vm
        ._context_host
        .borrow()
        .inferred_frame_style_viewport_cache_observability();

    let result = vm
        .eval(
            r#"
(() => {
  const { innerWindow, target } = __nestedMixedStyleObservation;
  let checksum = 0;
  for (let index = 0; index < 12; index += 1) {
    checksum += target.checkVisibility() ? 1 : 0;
    checksum += target.innerText.length;
    checksum += innerWindow.getComputedStyle(target).color.length;
  }
  return String(checksum);
})()
"#,
        )
        .expect("nested mixed style observations should remain stable");
    assert_eq!(result, "312");

    for (index, document) in documents.into_iter().enumerate() {
        assert_eq!(
            vm.retained_style_system_update_count_for_document_for_test(document),
            updates[index],
            "mixed nested DOM APIs must not update retained style document {index}",
        );
        assert_eq!(
            vm.retained_stylist_identity_for_document_for_test(document),
            stylists[index],
            "mixed nested DOM APIs must retain Stylist identity for document {index}",
        );
    }
    assert_eq!(
        vm._context_host.borrow().dom_host().dom_version(),
        dom_version,
        "nested child document wrappers must remain connected without repeated mutations",
    );
    let (_, final_viewport_cache_misses, final_viewport_cache_entries) = vm
        ._context_host
        .borrow()
        .inferred_frame_style_viewport_cache_observability();
    assert_eq!(
        final_viewport_cache_misses, viewport_cache_misses,
        "clean nested style observations must reuse every inferred iframe viewport",
    );
    assert_eq!(final_viewport_cache_entries, viewport_cache_entries);
}

#[test]
fn child_window_and_mock_root_geometry_use_iframe_viewport() {
    let mut vm = new_storage_test_vm("https://child-window-viewport.test/");

    let before = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const frame = document.createElement('iframe');
  frame.id = 'viewport-frame';
  frame.style.width = '300px';
  frame.style.height = '65px';
  (document.body || document.documentElement || document).appendChild(frame);
  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  childDocument.open();
  childDocument.write('<style>html,body{margin:0;width:100%;height:100%}</style><body></body>');
  childDocument.close();

  const snapshot = () => {
    const body = childDocument.body.getBoundingClientRect();
    const root = childDocument.documentElement.getBoundingClientRect();
    return [
      childWindow.innerWidth,
      childWindow.innerHeight,
      childWindow.matchMedia('(width: 300px)').matches,
      body.width,
      body.height,
      root.width,
      root.height
    ].join('|');
  };
yield; // Publish this scene before reading its geometry.
  return snapshot();
})()
"#,
    )
    .expect("initial child Window viewport and root geometry should evaluate");
    assert_eq!(before, "300|65|true|300|65|300|65");

    vm.eval(
        r#"
(() => {
  const frame = document.getElementById('viewport-frame');
  frame.style.width = '320px';
  frame.style.height = '80px';
  return 'resized';
})()
"#,
    )
    .expect("child frame resize should evaluate");
    publish_layout_for_test(&mut vm);
    let after = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById('viewport-frame');
  const childWindow = frame.contentWindow;
  const childDocument = childWindow.document;
  return [
    childWindow.innerWidth,
    childWindow.innerHeight,
    childWindow.matchMedia('(width: 320px)').matches,
    childDocument.body.getBoundingClientRect().width,
    childDocument.body.getBoundingClientRect().height
  ].join('|');
})()
"#,
        )
        .expect("resized child Window viewport and root geometry should evaluate");

    assert_eq!(after, "320|80|true|320|80");
}

#[test]
fn direct_child_realm_window_surface_uses_iframe_viewport() {
    let mut vm = new_storage_test_vm("https://direct-child-window-viewport.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.style.width = '300px';
  frame.style.height = '65px';
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("direct child Window viewport setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    let child_context_id = materialize_single_child_default_realm_for_test(
        &mut vm,
        "direct child Window viewport realm",
    );

    let result = vm
        .eval_in_child_default_context(
            child_context_id,
            r#"
(() => [
  innerWidth,
  innerHeight,
  matchMedia('(width: 300px)').matches,
  matchMedia('(prefers-reduced-motion: no-preference)').matches
].join('|'))()
"#,
        )
        .expect("direct child Window viewport should evaluate in its own realm");

    assert_eq!(result, "300|65|true|true");

    let top_result = vm
        .eval("[innerWidth, innerHeight].join('|')")
        .expect("top Window viewport should remain top-level after direct child evaluation");
    assert_eq!(top_result, "1920|1080");
}

#[test]
fn child_parser_quirks_mode_does_not_mutate_the_top_document() {
    let mut vm = new_storage_test_vm("https://child-quirks-owner.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.srcdoc = '<body>quirks child</body>';
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("child quirks-mode owner setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    let result = vm
        .eval(
            "[document.compatMode, document.querySelector('iframe').contentDocument.compatMode].join('|')",
        )
        .expect("top and child document compatMode should evaluate");

    assert_eq!(result, "CSS1Compat|BackCompat");
}
