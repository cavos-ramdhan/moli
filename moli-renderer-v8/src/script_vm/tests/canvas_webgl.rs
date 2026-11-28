use super::*;

async fn drain_canvas_image_load_event_tasks(
    page: &mut crate::runtime::PageVmTaskExecutorTestHarness,
    loader: &ResourceRequestClient,
) -> usize {
    let mut count = 0;
    while page
        .run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ImageLoadEvent,
            loader,
        )
        .await
        .expect("canvas/image DOM-manipulation task should run")
    {
        count += 1;
    }
    count
}

async fn run_one_canvas_image_load_event_task(
    page: &mut crate::runtime::PageVmTaskExecutorTestHarness,
    loader: &ResourceRequestClient,
) {
    assert_eq!(
        drain_canvas_image_load_event_tasks(page, loader).await,
        1,
        "the fixture should enqueue exactly one DOM-manipulation task"
    );
}

#[test]
fn create_image_bitmap_matches_chromium_offscreen_canvas_and_close_contract() {
    let mut vm = new_storage_test_vm("https://image-bitmap-surface.test/");

    vm.exec(
        r#"
        (() => {
          const caughtName = callback => {
            try {
              callback();
              return "none";
            } catch (error) {
              return error.name;
            }
          };
          const descriptor = Object.getOwnPropertyDescriptor(window, "createImageBitmap");
          const blank = new OffscreenCanvas(16, 9);
          const drawn = new OffscreenCanvas(16, 9);
          drawn.getContext("2d").fillRect(0, 0, 1, 1);
          globalThis.__imageBitmapProbe = {
            functionShape: [
              typeof createImageBitmap,
              createImageBitmap.name,
              createImageBitmap.length,
              Object.prototype.hasOwnProperty.call(createImageBitmap, "prototype"),
              descriptor.enumerable,
              descriptor.configurable,
              descriptor.writable,
              caughtName(() => new createImageBitmap(drawn)),
              caughtName(() => createImageBitmap()),
            ],
            constructorShape: [
              typeof ImageBitmap,
              ImageBitmap.name,
              ImageBitmap.length,
              Object.prototype.toString.call(ImageBitmap.prototype),
              Object.getPrototypeOf(ImageBitmap.prototype) === Object.prototype,
              caughtName(() => new ImageBitmap()),
            ],
            settled: false,
          };
          Promise.all([
            createImageBitmap(blank).then(
              () => "resolved",
              error => `rejected:${error.name}`,
            ),
            createImageBitmap(drawn).then(bitmap => {
              const before = [
                Object.prototype.toString.call(bitmap),
                bitmap instanceof ImageBitmap,
                Object.getPrototypeOf(bitmap) === ImageBitmap.prototype,
                Object.getOwnPropertyNames(bitmap).length,
                bitmap.width,
                bitmap.height,
                typeof bitmap.close,
              ];
              const closeResult = bitmap.close();
              return [before, typeof closeResult, bitmap.width, bitmap.height];
            }),
          ]).then(([blankOutcome, bitmapOutcome]) => {
            __imageBitmapProbe.blankOutcome = blankOutcome;
            __imageBitmapProbe.bitmapOutcome = bitmapOutcome;
            __imageBitmapProbe.settled = true;
          });
        })()
        "#,
        None,
    )
    .expect("createImageBitmap probe should execute");

    let result = vm
        .eval("JSON.stringify(globalThis.__imageBitmapProbe)")
        .expect("createImageBitmap probe should be readable");
    assert_eq!(
        result,
        r#"{"functionShape":["function","createImageBitmap",1,false,true,true,true,"TypeError","TypeError"],"constructorShape":["function","ImageBitmap",0,"[object ImageBitmap]",true,"TypeError"],"settled":true,"blankOutcome":"rejected:InvalidStateError","bitmapOutcome":[["[object ImageBitmap]",true,true,0,16,9,"function"],"undefined",0,0]}"#
    );
}

#[test]
fn webgl_viewport_state_matches_chromium_on_html_and_offscreen_contexts() {
    let mut vm = new_storage_test_vm("https://webgl-viewport.test/");
    let result = vm
        .eval(include_str!("../../../tests/fixtures/webgl-viewport.js"))
        .expect("WebGL viewport state matrix should pass");
    assert_eq!(
        result,
        r#"["html:webgl","offscreen:webgl","html:webgl2","offscreen:webgl2"]"#
    );
}

#[cfg(feature = "devtools")]
#[test]
fn canvas_text_metrics_keep_the_isolated_world_realm() {
    let mut vm = new_parsed_test_vm(
        "https://text-metrics-isolated.test/",
        "<!doctype html><html><body></body></html>",
    );
    vm.eval(
        r#"
        globalThis.frame = document.body.appendChild(document.createElement("iframe"));
        frame.contentDocument.body.innerHTML = "<canvas id='shared-canvas'></canvas>";
    "#,
    )
    .expect("child canvas should initialize");
    let child_context_id =
        materialize_single_child_default_realm_for_test(&mut vm, "isolated canvas setup");
    let frame_id = vm
        .child_default_frame_id_for_execution_context_id(child_context_id)
        .expect("child frame id should exist");
    let isolated_context_id = vm
        .create_isolated_world_for_frame(&frame_id, "canvas-utility", false)
        .expect("isolated world should initialize");
    assert_eq!(
        vm.eval_in_isolated_context(
            isolated_context_id,
            r#"
            (() => {
              TextMetrics.prototype.isolatedMarker = true;
              const canvases = [
                document.getElementById("shared-canvas"),
                document.createElement("canvas"),
                new OffscreenCanvas(10, 10),
              ];
              return canvases.every(canvas => {
                const metrics = canvas.getContext("2d").measureText("Hello");
                return Object.getPrototypeOf(metrics) === TextMetrics.prototype &&
                    metrics.isolatedMarker === true && metrics.width > 0;
              });
            })()
            "#,
        )
        .expect("TextMetrics should keep the canvas wrapper's isolated realm"),
        "true"
    );
    assert_eq!(
        vm.eval(
            r#"
            (() => {
              const child = frame.contentWindow;
              const canvas = child.document.getElementById("shared-canvas");
              const metrics = canvas.getContext("2d").measureText("Hello");
              return Object.getPrototypeOf(metrics) === child.TextMetrics.prototype &&
                  metrics.isolatedMarker === undefined && metrics.width > 0;
            })()
            "#,
        )
        .expect("default-world TextMetrics should keep separate prototypes"),
        "true"
    );
}

#[test]
fn html_canvas_to_data_url_tracks_canvas_dimensions() {
    let mut vm = new_storage_test_vm("https://canvas-data-url-dimensions.test/");

    let result = vm
        .eval(
            r#"
(() => {
  const base = document.createElement('canvas');
  const small = document.createElement('canvas');
  small.width = 17;
  small.height = 9;
  const large = document.createElement('canvas');
  large.width = 32;
  large.height = 18;
  return JSON.stringify({
    base: base.toDataURL(),
    small: small.toDataURL(),
    large: large.toDataURL(),
    empty: (() => {
      const zero = document.createElement('canvas');
      zero.width = 0;
      zero.height = 0;
      return zero.toDataURL();
    })()
  });
})()
"#,
        )
        .expect("canvas data urls should evaluate");

    let value: serde_json::Value =
        serde_json::from_str(&result).expect("canvas data urls should be valid json");
    let base = value["base"].as_str().expect("base data url");
    let small = value["small"].as_str().expect("small data url");
    let large = value["large"].as_str().expect("large data url");
    let empty = value["empty"].as_str().expect("empty data url");

    assert_eq!(decode_png_dimensions_from_data_url(base), (300, 150));
    assert_ne!(small, large);
    assert_eq!(decode_png_dimensions_from_data_url(small), (17, 9));
    assert_eq!(decode_png_dimensions_from_data_url(large), (32, 18));
    assert_eq!(empty, "data:,");
}

#[tokio::test]
async fn html_canvas_draw_image_reads_data_url_image_pixels() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://canvas-draw-image-data-url.test/");

    vm.eval(
        r#"
(() => {
  const canvas = document.createElement('canvas');
  canvas.width = 2;
  canvas.height = 2;
  const context = canvas.getContext('2d');
  const image = new Image();
  globalThis.__lmDataImageDraw = { canvas, context, image, result: 'pending' };
  image.onload = () => {
    context.drawImage(image, 0, 0);
    globalThis.__lmDataImageDraw.result = JSON.stringify({
      srcData: image.src.startsWith('data:image/png'),
      currentData: image.currentSrc.startsWith('data:image/png'),
      size: [image.naturalWidth, image.naturalHeight],
      first: Array.from(context.getImageData(0, 0, 1, 1).data),
      second: Array.from(context.getImageData(1, 0, 1, 1).data)
    });
  };
  image.onerror = () => {
    globalThis.__lmDataImageDraw.result = 'error';
  };
  image.src = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAGQAAABkCAYAAABw4pVUAAAA+UlEQVR4nO3RoRHAQBDEsOu/6YR+B2sgIO4Z3919pMwDMCRtHoAhafMADEmbB2BI2jwAQ9LmARiSNg/AkLR5AIakzQMwJG0egCFp8wAMSZsHYEjaPABD0uYBGJI2D8CQtHkAhqTNAzAkbR6AIWnzAAxJmwdgSNo8AEPS5gEYkjYPwJC0eQCGpM0DMCRtHoAhafMADEmbB2BI2jwAQ9LmARiSNg/AkLR5AIakzQMwJG0egCFp8wAMSZsHYEjaPABD0uYBGJI2D8CQtHkAhqTNAzAkbR6AIWnzAAxJmwdgSNo8AEPS5gEYkjYPwJC0eQCGpM0DMCRtHsDjB5K06yueJFXJAAAAAElFTkSuQmCC';
})()
"#,
    )
    .expect("data URL image draw setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "data URL image load should dispatch"
    );

    let result = vm
        .eval("globalThis.__lmDataImageDraw.result")
        .expect("data URL image draw result should be readable");

    assert_eq!(
        result,
        r#"{"srcData":true,"currentData":true,"size":[100,100],"first":[0,0,0,255],"second":[0,0,0,255]}"#
    );
}

#[tokio::test]
async fn html_image_load_runs_on_its_dom_task_not_window_load_dispatch() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-load-order.test/");

    let before_load = vm
        .eval(
            r#"
(() => {
  const img = document.createElement('img');
  img.src = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
  (document.body || document.documentElement || document).appendChild(img);
  img.onload = () => {
    globalThis.__lmImageLoadOrder = [
      img.width,
      img.height,
      img.naturalWidth,
      img.naturalHeight
    ].join('x');
  };
  return [
    img.width,
    img.height,
    img.naturalWidth,
    img.naturalHeight,
    globalThis.__lmImageLoadOrder || 'pending'
  ].join('|');
})()
"#,
        )
        .expect("image setup should evaluate");

    assert_eq!(before_load, "1|1|1|1|pending");

    vm.dispatch_window_load_event()
        .expect("window load should not dispatch pending image loads");
    assert_eq!(
        vm.eval("globalThis.__lmImageLoadOrder || 'pending'")
            .expect("pre-image-task state should be readable"),
        "pending"
    );
    run_one_canvas_image_load_event_task(&mut vm, &loader).await;

    let after_load = vm
        .eval("globalThis.__lmImageLoadOrder")
        .expect("image load handler result should be readable");

    assert_eq!(after_load, "1x1x1x1");
}

#[tokio::test]
async fn html_image_load_records_resource_performance_entry() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-resource-timing.test/base/page.html");

    vm.eval(
        r#"
(() => {
  globalThis.__lmImageResourceTiming = 'pending';
  const img = document.createElement('img');
  img.src = 'hero.png';
  new PerformanceObserver(list => {
    const entries = list.getEntriesByName(img.src);
    if (entries.length) {
      const entry = entries[0];
      globalThis.__lmImageResourceTiming = [
        entry.name,
        entry.entryType,
        entry.initiatorType,
        entry.domainLookupStart === entry.domainLookupEnd,
        entry.domainLookupStart === entry.connectStart,
        entry.domainLookupStart === entry.connectEnd
      ].join('|');
    }
  }).observe({type: 'resource'});
  (document.body || document.documentElement || document).appendChild(img);
})()
"#,
    )
    .expect("image resource timing setup should evaluate");

    run_one_canvas_image_load_event_task(&mut vm, &loader).await;
    vm.run_next_timeout_for_test()
        .expect("performance observer delivery should run");

    let result = vm
        .eval("globalThis.__lmImageResourceTiming")
        .expect("image resource timing result should be readable");

    assert_eq!(
        result,
        "https://image-resource-timing.test/base/hero.png|resource|img|true|true|true"
    );
}

#[tokio::test]
async fn html_image_load_does_not_reach_window_capture_listener() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-load-window-path.test/");

    vm.eval(
        r#"
(() => {
  globalThis.__lmLoadPath = [];
  const body = document.body || document.documentElement || document;
  const img = document.createElement('img');
  img.src = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
  body.appendChild(img);

  window.addEventListener('load', event => {
    __lmLoadPath.push(`window:${event.target === document ? 'document' : event.target.tagName}:${event.eventPhase}`);
  }, true);
  document.addEventListener('load', event => {
    __lmLoadPath.push(`document:${event.target === img ? 'img' : event.target.nodeName}:${event.eventPhase}`);
  }, true);
  body.addEventListener('load', event => {
    __lmLoadPath.push(`body:${event.target === img ? 'img' : event.target.nodeName}:${event.eventPhase}`);
  }, true);
  img.addEventListener('load', event => {
    __lmLoadPath.push(`img:${event.eventPhase}`);
  });
  return 'ready';
})()
"#,
    )
    .expect("image load path setup should evaluate");

    run_one_canvas_image_load_event_task(&mut vm, &loader).await;
    vm.dispatch_window_load_event()
        .expect("window load should remain a separate lifecycle action");

    let events = vm
        .eval("globalThis.__lmLoadPath.join('|')")
        .expect("load path should be readable");

    assert_eq!(events, "document:img:1|body:img:1|img:2|window:document:2");
}

#[tokio::test]
async fn html_image_complete_tracks_pending_src_and_srcset_loads() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-complete.test/");

    let before_load = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const srcImg = document.createElement('img');
  const srcsetImg = document.createElement('img');
  const emptyImg = document.createElement('img');
  const removedImg = document.createElement('img');
  (document.body || document.documentElement || document).append(srcImg, srcsetImg, emptyImg, removedImg);

  srcImg.src = '/images/green-256x256.png';
  srcsetImg.srcset = '/images/green-256x256.png 1x';
  emptyImg.setAttribute('src', '');
  removedImg.src = '/images/green-256x256.png';
  const removedBefore = removedImg.complete;
  removedImg.removeAttribute('src');

  return [
    srcImg.complete,
    srcsetImg.complete,
    emptyImg.complete,
    removedBefore,
    removedImg.complete
  ].join('|');
})()
"#,
        )
        .expect("image complete setup should evaluate");

    assert_eq!(before_load, "false|false|true|false|true");

    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        4,
        "src, srcset, empty-src, and retired-source work must each settle one queued task"
    );

    let after_load = vm
        .eval(
            r#"
(() => {
  const [srcImg, srcsetImg] = document.querySelectorAll('img');
  return [srcImg.complete, srcsetImg.complete].join('|');
})()
"#,
        )
        .expect("image complete post-load state should evaluate");

    assert_eq!(after_load, "true|true");
}

#[tokio::test]
async fn html_image_source_mutations_queue_coalesced_async_events() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-complete.test/page.html");

    let before = vm
        .eval(
            r#"
(() => {
  const img = new Image();
  const srcset = new Image();
  const broken = new Image();
  globalThis.__lmImageEvents = { img, srcset, broken, loadHits: 0, srcsetHits: 0, errorHits: 0 };
  img.onload = () => { globalThis.__lmImageEvents.loadHits += 1; };
  srcset.onload = () => {
    globalThis.__lmImageEvents.srcsetCompleteInHandler = srcset.complete;
    srcset.removeAttribute('srcset');
    globalThis.__lmImageEvents.srcsetCompleteAfterRemoval = srcset.complete;
    globalThis.__lmImageEvents.srcsetHits += 1;
  };
  broken.onerror = () => { globalThis.__lmImageEvents.errorHits += 1; };
  img.src = 'first.jpg';
  img.src = '3.jpg?nocache=1';
  srcset.srcset = '3.jpg?nocache=srcset 1x';
  broken.src = 'data:text/plain,not-an-image';
  return [
    img.complete,
    img.currentSrc,
    srcset.complete,
    broken.complete,
    globalThis.__lmImageEvents.loadHits,
    globalThis.__lmImageEvents.srcsetHits,
    globalThis.__lmImageEvents.errorHits
  ].join('|');
})()
"#,
        )
        .expect("image mutation setup should evaluate");

    assert_eq!(before, "false||false|false|0|0|0");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "queued image events should drain"
    );

    let after = vm
        .eval(
            r#"
(() => {
  const { img, srcset, broken, loadHits, srcsetHits, errorHits } = globalThis.__lmImageEvents;
  return [
    img.complete,
    new URL(img.currentSrc).pathname,
    srcset.complete,
    globalThis.__lmImageEvents.srcsetCompleteInHandler,
    globalThis.__lmImageEvents.srcsetCompleteAfterRemoval,
    broken.complete,
    loadHits,
    srcsetHits,
    errorHits
  ].join('|');
})()
"#,
        )
        .expect("queued image event state should be readable");

    assert_eq!(after, "true|/3.jpg|true|true|true|true|1|1|1");
}

#[tokio::test]
async fn html_image_load_honors_img_src_with_unknown_csp_directives() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-csp.test/page.html");
    vm.set_response_content_security_policies(&["img-src 'none'; aaa;".to_owned()]);
    vm.set_response_content_security_report_only_policies(&["img-src 'none'".to_owned()]);

    vm.eval(
        r#"
(() => {
  globalThis.__lmImageCspEvents = [];
  document.addEventListener('securitypolicyviolation', event => {
    __lmImageCspEvents.push(`csp:${event.disposition}:${event.effectiveDirective}:${event.blockedURI}`);
  });
  const image = new Image();
  image.onload = () => __lmImageCspEvents.push('load');
  image.onerror = () => __lmImageCspEvents.push('error');
  image.src = 'asset.png';
  (document.body || document.documentElement || document).appendChild(image);
})()
"#,
    )
    .expect("image CSP setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "image CSP event should drain"
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        2
    );
    assert_eq!(
        vm.eval("__lmImageCspEvents.slice().sort().join('|')")
            .expect("image CSP events should evaluate"),
        "csp:enforce:img-src:https://image-csp.test/asset.png|csp:report:img-src:https://image-csp.test/asset.png|error"
    );
}

#[tokio::test]
async fn html_image_report_only_csp_reports_without_blocking_load() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-csp-report-only.test/page.html");
    vm.set_response_content_security_report_only_policies(&["img-src 'none'".to_owned()]);

    vm.eval(
        r#"
(() => {
  globalThis.__lmImageReportOnlyEvents = [];
  document.addEventListener('securitypolicyviolation', event => {
    __lmImageReportOnlyEvents.push(`csp:${event.disposition}:${event.effectiveDirective}`);
  });
  const image = new Image();
  image.onload = () => __lmImageReportOnlyEvents.push('load');
  image.onerror = () => __lmImageReportOnlyEvents.push('error');
  image.src = 'asset.png';
  (document.body || document.documentElement || document).appendChild(image);
})()
"#,
    )
    .expect("image report-only CSP setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "image report-only CSP event should drain"
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("__lmImageReportOnlyEvents.slice().sort().join('|')")
            .expect("image report-only CSP events should evaluate"),
        "csp:report:img-src|load"
    );
}

const IMAGE_CSP_CROSS_REALM_PROBE: &str = r#"
(() => {
  const root = top;
  const frame = root.__imageCspFrame;
  const events = root.__imageCspEvents;
  root.document.addEventListener('securitypolicyviolation', event => {
    events.push(`parent-csp:${event.disposition}:${event.effectiveDirective}`);
  });
  frame.contentWindow.addEventListener('securitypolicyviolation', event => {
    events.push(`child-csp:${event.disposition}:${event.effectiveDirective}`);
  });
  for (const [label, owner] of [['child', frame.contentDocument], ['parent', root.document]]) {
    const image = owner.createElement('img');
    image.onload = () => { events.push(`${label}:load`); ++root.__imageCspTerminalCount; };
    image.onerror = () => { events.push(`${label}:error`); ++root.__imageCspTerminalCount; };
    image.src = root.__imageCspSource ?? '/asset.png';
    owner.body.appendChild(image);
    if (root.__imageCspProbeDecode) {
      image.decode().then(
        () => events.push(`${label}:decode:resolve`),
        error => events.push(`${label}:decode:${error.name}`)
      );
    }
  }
})()
"#;

#[tokio::test]
async fn html_image_csp_uses_owner_document_across_realms() {
    for from_child in [false, true] {
        for bypass in [false, true] {
            let loader =
                ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
            let mut vm = new_storage_page_task_executor_test_vm_with_loader(
                "https://image-csp-owner.test/page.html",
                &loader,
            );
            vm.set_bypass_content_security_policy(bypass);
            vm.eval(
                r#"
globalThis.__imageCspEvents = [];
globalThis.__imageCspTerminalCount = 0;
globalThis.__imageCspFrameLoaded = false;
globalThis.__imageCspFrame = document.createElement('iframe');
__imageCspFrame.onload = () => { __imageCspFrameLoaded = true; };
__imageCspFrame.srcdoc = '<!doctype html><meta http-equiv="Content-Security-Policy" content="img-src \'none\'"><body>';
document.body.appendChild(__imageCspFrame);
"#,
            )
            .expect("image CSP child fixture should evaluate");
            advance_page_task_executor_until_eval_equals(
                &mut vm,
                &loader,
                "String(__imageCspFrameLoaded)",
                "true",
                "the child policy must be committed before selecting image requests",
            )
            .await;
            let source = if from_child {
                format!("__imageCspFrame.contentWindow.eval({IMAGE_CSP_CROSS_REALM_PROBE:?})")
            } else {
                IMAGE_CSP_CROSS_REALM_PROBE.to_owned()
            };
            vm.eval(&source)
                .expect("cross-realm image probe should evaluate");
            advance_page_task_executor_until_eval_equals(
                &mut vm,
                &loader,
                "String(__imageCspTerminalCount)",
                "2",
                "both owner-bound image requests must finish",
            )
            .await;
            vm.drain_ready_page_task_executor_turns_for_setup(&loader, 32)
                .await
                .expect("image CSP reports should drain");
            drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);
            assert_eq!(
                vm.eval("__imageCspEvents.slice().sort().join('|')")
                    .expect("cross-realm image results should evaluate"),
                if bypass {
                    "child:load|parent:load"
                } else {
                    "child-csp:enforce:img-src|child:error|parent:load"
                },
                "image ownership must select both policy and report recipient; from_child={from_child}, bypass={bypass}"
            );
        }
    }
}

#[tokio::test]
async fn html_image_csp_rechecks_shared_ready_resource_before_reuse() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://image-csp-cache.test/page.html",
        &loader,
    );
    vm.eval(
        r#"
globalThis.__imageCspEvents = [];
globalThis.__imageCspTerminalCount = 0;
globalThis.__imageCspFrameLoaded = false;
globalThis.__imageCspSource = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
globalThis.__imageCspWarmLoaded = false;
globalThis.__imageCspWarm = new Image();
__imageCspWarm.onload = () => { __imageCspWarmLoaded = true; };
__imageCspWarm.src = __imageCspSource;
document.body.appendChild(__imageCspWarm);
globalThis.__imageCspFrame = document.createElement('iframe');
__imageCspFrame.onload = () => { __imageCspFrameLoaded = true; };
__imageCspFrame.srcdoc = '<!doctype html><meta http-equiv="Content-Security-Policy" content="img-src \'none\'"><body>';
document.body.appendChild(__imageCspFrame);
"#,
    )
    .expect("shared image cache fixture should evaluate");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspWarmLoaded && __imageCspFrameLoaded)",
        "true",
        "the ready image and child policy must exist before cache reuse",
    )
    .await;
    assert_eq!(
        vm.eval("String(__imageCspWarm.naturalWidth)")
            .expect("the cache must contain a real available image"),
        "1"
    );
    vm.eval(
        r#"
globalThis.__imageCspProbeDecode = true;
const meta = document.createElement('meta');
meta.httpEquiv = 'Content-Security-Policy';
meta.content = "img-src 'none'";
document.head.appendChild(meta);
"#,
    )
    .expect("a later main-document policy should apply to new requests");
    vm.eval(IMAGE_CSP_CROSS_REALM_PROBE)
        .expect("both documents should attempt the cached URL");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspTerminalCount)",
        "2",
        "blocked cache reuse must settle both image requests",
    )
    .await;
    vm.drain_ready_page_task_executor_turns_for_setup(&loader, 32)
        .await
        .expect("cached image policy reports should drain");
    drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);
    assert_eq!(
        vm.eval("__imageCspEvents.slice().sort().join('|')")
            .expect("cached image policy results should evaluate"),
        "child-csp:enforce:img-src|child:decode:EncodingError|child:error|parent-csp:enforce:img-src|parent:decode:EncodingError|parent:error"
    );
    assert_eq!(
        vm.eval("String(__imageCspWarm.naturalWidth)")
            .expect("the previously loaded resource should remain available"),
        "1"
    );
}

#[tokio::test]
async fn html_image_csp_report_only_uses_child_owner_without_blocking() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://image-csp-child-report.test/page.html",
        &loader,
    );
    vm.set_response_content_security_report_only_policies(&["img-src 'none'".to_owned()]);
    vm.eval(
        r#"
globalThis.__imageCspEvents = [];
globalThis.__imageCspFrameLoaded = false;
globalThis.__imageCspFrame = document.createElement('iframe');
__imageCspFrame.onload = () => { __imageCspFrameLoaded = true; };
__imageCspFrame.srcdoc = '<!doctype html><body>';
document.body.appendChild(__imageCspFrame);
"#,
    )
    .expect("report-only child fixture should evaluate");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspFrameLoaded)",
        "true",
        "the child must inherit the report-only policy before loading an image",
    )
    .await;
    vm.eval(
        r#"
document.addEventListener('securitypolicyviolation', () => __imageCspEvents.push('parent-csp'));
__imageCspFrame.contentWindow.addEventListener('securitypolicyviolation', event => {
  __imageCspEvents.push(`child-csp:${event.disposition}:${event.effectiveDirective}`);
});
const image = __imageCspFrame.contentDocument.createElement('img');
image.onload = () => __imageCspEvents.push('load');
image.onerror = () => __imageCspEvents.push('error');
image.src = '/asset.png';
__imageCspFrame.contentDocument.body.appendChild(image);
"#,
    )
    .expect("report-only child image probe should evaluate");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspEvents.includes('load'))",
        "true",
        "report-only CSP must not block the child image",
    )
    .await;
    vm.drain_ready_page_task_executor_turns_for_setup(&loader, 32)
        .await
        .expect("child report-only image reports should drain");
    drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);
    assert_eq!(
        vm.eval("__imageCspEvents.slice().sort().join('|')")
            .expect("child report-only image results should evaluate"),
        "child-csp:report:img-src|load",
        "the initiating parent realm must not receive the child's violation"
    );
}

#[tokio::test]
async fn html_image_csp_does_not_apply_parent_policy_to_navigated_child() {
    let (child_url, request_rx, release_tx, server) =
        spawn_gated_image_csp_child_document_server().await;
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        &child_url.replace("/child.html", "/page.html"),
        &loader,
    );
    vm.set_response_content_security_policies(&["img-src 'none'".to_owned()]);
    vm.eval(&format!(
        r#"
globalThis.__imageCspEvents = [];
globalThis.__imageCspTerminalCount = 0;
globalThis.__imageCspFrameLoaded = false;
globalThis.__imageCspFrame = document.createElement('iframe');
__imageCspFrame.onload = () => {{ __imageCspFrameLoaded = true; }};
__imageCspFrame.src = {child_url:?};
document.body.appendChild(__imageCspFrame);
"#,
    ))
    .expect("navigated child image CSP fixture should evaluate");
    run_page_realm_prerequisite_then_expected_child_frame_semantic_turn(
        &mut vm,
        &loader,
        ChildFrameSemanticTurnKind::NavigationCommit,
        "the child navigation must start its response request",
    )
    .await;
    let request = tokio::time::timeout(std::time::Duration::from_secs(2), request_rx)
        .await
        .expect("child response request should arrive")
        .expect("child response server should observe the request");
    assert!(request.starts_with("GET /child.html "));
    release_tx.send(()).expect("release child response");
    server.await.expect("child response server should finish");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspFrameLoaded)",
        "true",
        "the HTTP child must commit its own policy container",
    )
    .await;
    vm.eval(&format!(
        "__imageCspFrame.contentWindow.eval({IMAGE_CSP_CROSS_REALM_PROBE:?})"
    ))
    .expect("the child should be able to change both documents' images");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__imageCspTerminalCount)",
        "2",
        "both documents' image requests must finish",
    )
    .await;
    vm.drain_ready_page_task_executor_turns_for_setup(&loader, 32)
        .await
        .expect("parent image CSP reports should drain");
    drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);
    assert_eq!(
        vm.eval("__imageCspEvents.slice().sort().join('|')")
            .expect("navigated child image results should evaluate"),
        "child:load|parent-csp:enforce:img-src|parent:error"
    );
}

#[tokio::test]
async fn html_image_invalid_base_url_fails_before_csp_check() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-csp-fallback.test/path/page.html");
    vm.set_response_content_security_policies(&["img-src 'none'".to_owned()]);

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const base = document.createElement('base');
  base.href = 'about:blank';
  root.prepend(base);

  globalThis.__lmImageFallbackCspEvents = [];
  document.addEventListener('securitypolicyviolation', event => {
    __lmImageFallbackCspEvents.push(`csp:${event.effectiveDirective}:${event.blockedURI}`);
  });
  const image = new Image();
  image.onload = () => __lmImageFallbackCspEvents.push('load');
  image.onerror = () => __lmImageFallbackCspEvents.push('error');
  image.src = 'asset.png';
  root.appendChild(image);
})()
"#,
    )
    .expect("image fallback CSP setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "image fallback event should drain"
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        0,
        "an invalid base URL must fail before CSP queues a violation task"
    );
    assert_eq!(
        vm.eval("__lmImageFallbackCspEvents.slice().sort().join('|')")
            .expect("image fallback CSP events should evaluate"),
        "error"
    );
}

#[tokio::test]
async fn html_image_invalid_request_url_fails_before_load() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-invalid-url.test/page.html");

    vm.eval(
        r#"
(() => {
  globalThis.__lmImageInvalidUrlEvents = [];
  const image = new Image();
  image.onload = () => __lmImageInvalidUrlEvents.push('load');
  image.onerror = () => __lmImageInvalidUrlEvents.push('error');
  image.src = 'http://[';
  (document.body || document.documentElement || document).appendChild(image);
})()
"#,
    )
    .expect("invalid image URL setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "invalid image URL event should drain"
    );
    assert_eq!(
        vm.eval("__lmImageInvalidUrlEvents.join('|')")
            .expect("invalid image URL events should evaluate"),
        "error"
    );
}

#[tokio::test]
async fn parser_image_load_honors_meta_img_src_csp() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_parsed_page_task_executor_test_vm(
        "https://parser-image-csp.test/page.html",
        r#"<!doctype html>
<meta http-equiv="Content-Security-Policy" content="img-src 'none'">
<img id="target" src="asset.png">"#,
        &loader,
    );
    vm.eval(
        r#"
(() => {
  globalThis.__lmParserImageCspEvents = [];
  document.addEventListener('securitypolicyviolation', event => {
    __lmParserImageCspEvents.push(`csp:${event.effectiveDirective}:${event.blockedURI}`);
  });
  const image = document.getElementById('target');
  image.onload = () => __lmParserImageCspEvents.push('load');
  image.onerror = () => __lmParserImageCspEvents.push('error');
})()
"#,
    )
    .expect("parser image CSP handlers should install");

    let owner = vm
        .current_main_document_task_owner()
        .expect("main document owner");
    let interactive = vm
        .finish_current_main_document_parsing(owner)
        .expect("parser EOF should prepare interactive");
    vm.apply_main_document_interactive_lifecycle_action(interactive)
        .expect("interactive transition should register the parser image");
    run_one_canvas_image_load_event_task(&mut vm, &loader).await;
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("__lmParserImageCspEvents.slice().sort().join('|')")
            .expect("parser image CSP events should evaluate"),
        "csp:img-src:https://parser-image-csp.test/asset.png|error"
    );
}

#[tokio::test]
async fn html_image_adoption_reselects_detached_subtree_sources() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-adoption.test/page.html");

    let before = vm
        .eval(
            r#"
(() => {
  const parsed = new DOMParser().parseFromString(`
    <img id="direct" src="/images/green-1x1.png">
    <picture id="picture">
      <source srcset="/images/green-1x1.png">
      <img id="picture-image" src="/images/green-2x2.png">
    </picture>
  `, 'text/html');
  const direct = parsed.getElementById('direct');
  const picture = parsed.getElementById('picture');
  const pictureImage = parsed.getElementById('picture-image');
  globalThis.__lmAdoptedImageEvents = [];
  direct.addEventListener('load', () => {
    __lmAdoptedImageEvents.push(`direct:${new URL(direct.currentSrc).pathname}`);
  });
  pictureImage.addEventListener('load', () => {
    __lmAdoptedImageEvents.push(`picture:${new URL(pictureImage.currentSrc).pathname}`);
  });
  document.adoptNode(direct);
  document.adoptNode(picture);
  return [
    direct.ownerDocument === document,
    pictureImage.ownerDocument === document,
    direct.parentNode === null,
    picture.parentNode === null,
    pictureImage.parentNode === picture,
    __lmAdoptedImageEvents.length
  ].join('|');
})()
"#,
        )
        .expect("image adoption setup should evaluate");

    assert_eq!(before, "true|true|true|true|true|0");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "adopted image events should drain"
    );

    let after = vm
        .eval("globalThis.__lmAdoptedImageEvents.sort().join('|')")
        .expect("adopted image events should be readable");

    assert_eq!(
        after,
        "direct:/images/green-1x1.png|picture:/images/green-1x1.png"
    );
}

#[tokio::test]
async fn html_picture_relevant_tree_mutations_reload_images() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://picture-relevant-mutations.test/page.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  globalThis.__lmPictureFirstLoads = 0;
  globalThis.__lmPictureSecondLoads = 0;

  const firstPicture = document.createElement('picture');
  const firstSource = document.createElement('source');
  const firstImage = document.createElement('img');
  firstSource.srcset = '/images/green.png';
  firstImage.src = '/images/red.png';
  firstImage.onload = () => { globalThis.__lmPictureFirstLoads += 1; };
  firstPicture.append(firstSource, firstImage);

  const secondPicture = document.createElement('picture');
  const secondSource = document.createElement('source');
  const secondImage = document.createElement('img');
  secondSource.srcset = '/images/green.png';
  secondImage.src = '/images/red.png';
  secondImage.onload = () => { globalThis.__lmPictureSecondLoads += 1; };
  secondPicture.appendChild(secondSource);

  document.body.append(firstPicture, secondPicture, secondImage);
})()
"#,
    )
    .expect("picture relevant mutation setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "initial image events should drain"
    );

    let initially_loaded = vm
        .eval("[globalThis.__lmPictureFirstLoads, globalThis.__lmPictureSecondLoads].join('|')")
        .expect("initial picture load counts should be readable");
    assert_eq!(initially_loaded, "1|1");

    vm.eval(
        r#"
(() => {
  document.body.moveBefore(document.querySelector('source'), null);
  document.querySelectorAll('picture')[1].moveBefore(
    document.querySelectorAll('img')[1],
    null
  );
})()
"#,
    )
    .expect("picture relevant mutations should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "relevant mutation image events should drain"
    );

    let reloaded = vm
        .eval("[globalThis.__lmPictureFirstLoads, globalThis.__lmPictureSecondLoads].join('|')")
        .expect("reloaded picture load counts should be readable");
    assert_eq!(reloaded, "2|2");
}

#[tokio::test]
async fn html_image_available_resource_makes_complete_synchronous_after_load() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-cache.test/page.html");

    vm.eval(
        r#"
(() => {
  const preload = new Image();
  globalThis.__lmImageCache = { preload, events: [] };
  preload.onload = () => {
    const cached = new Image();
    globalThis.__lmImageCache.cached = cached;
    cached.onload = () => { globalThis.__lmImageCache.events.push('cached-load'); };
    cached.src = preload.src;
    globalThis.__lmImageCache.completeImmediately = cached.complete;
    globalThis.__lmImageCache.currentSrcImmediately = cached.currentSrc;
  };
  preload.src = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
})()
"#,
    )
    .expect("image cache setup should evaluate");

    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        2,
        "the preload handler should append one cached-image task to the same FIFO"
    );

    let after_preload = vm
        .eval(
            r#"
(() => [
  globalThis.__lmImageCache.completeImmediately,
  globalThis.__lmImageCache.currentSrcImmediately === globalThis.__lmImageCache.preload.src,
  globalThis.__lmImageCache.events.join(',')
].join('|'))()
"#,
        )
        .expect("image cache state should be readable");

    assert_eq!(after_preload, "true|true|cached-load");

    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        0,
        "the initial family drain should already consume the cached-image tail task"
    );

    let after_cached_event = vm
        .eval("globalThis.__lmImageCache.events.join(',')")
        .expect("cached image load event should be readable");

    assert_eq!(after_cached_event, "cached-load");
}

#[tokio::test]
async fn html_image_decode_uses_owned_resource_state_and_tracks_source_changes() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-decode.test/page.html");

    vm.eval(
        r#"
(() => {
  const outcome = (promise) => promise.then(
    (value) => `resolve:${String(value)}`,
    (error) => `reject:${error && error.name}:${error instanceof DOMException}`
  );
  const imageDecodeSlotNames = [
    "__lmImageDecodeHandle",
    "__lmImageDecodeId",
    "__lmImageDecodeSource",
    "__lmImageDecodePictureParent",
    "__lmImageDecodeCacheHit"
  ];
  const imageDecodeOwnNames = object => Object.getOwnPropertyNames(object)
    .filter(name => name.startsWith("__lmImageDecode"))
    .sort()
    .join(",");
  const spoofImageDecodeSlots = image => {
    for (const name of imageDecodeSlotNames) {
      const value = name.endsWith("Source")
        ? "/non/existent/spoof.png"
        : name.endsWith("PictureParent") || name.endsWith("CacheHit")
          ? true
          : 999n;
      HTMLImageElement.prototype[name] = value;
      image[name] = value;
    }
  };

  const png = new Image();
  png.src = "/images/green.png";

  const data = new Image();
  data.src = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAACXBIWXMAAAsTAAALEwEAmpwYAAAAB3RJTUUH4QUSEioKsyAgywAAABl0RVh0Q29tbWVudABDcmVhdGVkIHdpdGggR0lNUFeBDhcAAAAWSURBVAjXY9y3bx8DAwPL58+fGRgYACktBRltLfebAAAAAElFTkSuQmCC";

  const svg = new Image();
  svg.src = "/images/green.svg";

  const srcset = new Image();
  srcset.srcset = "/images/green.png 100w";

  const wptResizeObserverPng = new Image();
  wptResizeObserverPng.src = "/resize-observer/resources/image.png";

  const missing = new Image();

  const bad = new Image();
  bad.src = "/non/existent/path.png";

  const corrupt = new Image();
  corrupt.src = "data:image/png;base64,iVBO00PDR0BADBEEF00KGg";

  const changed = new Image();
  changed.src = "/images/green.png?decode-change";

  const inactiveDoc = document.implementation.createHTMLDocument();
  const inactive = inactiveDoc.createElement("img");
  inactive.src = "/images/green.png";

  const adoptedInactive = inactiveDoc.createElement("img");
  adoptedInactive.src = "/images/green.png";
  (document.body || document.documentElement || document).appendChild(adoptedInactive);

  const picture = document.createElement("picture");
  const source = document.createElement("source");
  const pictureImg = document.createElement("img");
  source.srcset = "/images/green.png";
  picture.append(source, pictureImg);

  const quick = new Image();
  quick.src = "/images/green.png?quick-picture";
  const initialOwnNames = imageDecodeOwnNames(png);
  for (const image of [
    png,
    data,
    svg,
    srcset,
    wptResizeObserverPng,
    missing,
    bad,
    corrupt,
    changed,
    inactive,
    adoptedInactive,
    pictureImg,
    quick
  ]) {
    spoofImageDecodeSlots(image);
  }
  const spoofedOwnNames = imageDecodeOwnNames(png);

  const firstChanged = changed.decode();
  changed.src = "/images/blue.png?decode-change";

  const quickPromise = quick.decode();
  document.createElement("picture").appendChild(quick);

  globalThis.__lmImageDecode = { initialOwnNames, spoofedOwnNames, values: [] };
  Promise.all([
    outcome(png.decode()),
    outcome(data.decode()),
    outcome(svg.decode()),
    outcome(srcset.decode()),
    outcome(wptResizeObserverPng.decode()),
    outcome(missing.decode()),
    outcome(bad.decode()),
    outcome(corrupt.decode()),
    outcome(firstChanged),
    outcome(changed.decode()),
    outcome(inactive.decode()),
    outcome(adoptedInactive.decode()),
    outcome(pictureImg.decode()),
    outcome(quickPromise)
  ]).then(values => {
    globalThis.__lmImageDecode.values = values;
  });
})()
"#,
    )
    .expect("image decode setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "image decode DOM-manipulation tasks should run"
    );

    let result = vm
        .eval("JSON.stringify(globalThis.__lmImageDecode)")
        .expect("image decode outcomes should be readable");

    assert_eq!(
        result,
        r#"{"initialOwnNames":"","spoofedOwnNames":"__lmImageDecodeCacheHit,__lmImageDecodeHandle,__lmImageDecodeId,__lmImageDecodePictureParent,__lmImageDecodeSource","values":["reject:EncodingError:true","resolve:undefined","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true","reject:EncodingError:true"]}"#,
        "decode() must consult owned resource state: the real data PNG is ready, while disabled-fetch URL guesses and spoofed JS slots cannot manufacture decoded resources"
    );
}

#[tokio::test]
async fn html_image_decode_rejects_old_document_request_on_document_open() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-decode-document-open.test/page.html");

    vm.eval(
        r#"
(() => {
  const image = new Image();
  image.src = "/images/green.png?decode-document-open";
  globalThis.__lmImageDecodeReplacement = "pending";
  image.decode().then(
    () => { globalThis.__lmImageDecodeReplacement = "resolved"; },
    error => {
      globalThis.__lmImageDecodeReplacement =
        `rejected:${error && error.name}:${error instanceof DOMException}`;
    }
  );
})()
"#,
    )
    .expect("image decode request should register");

    let original_owner = vm
        .current_main_document_task_owner()
        .expect("main document owner");
    assert_eq!(
        vm._context_host
            .borrow()
            .pending_image_decode_request_owners_for_test(),
        vec![(
            original_owner,
            crate::native_bridge::WindowExecutionContextOwner::Frame(
                original_owner.local_window_id,
            ),
        )],
        "decode request must bind its element and Promise realm before resource completion"
    );

    vm.eval("document.open(); document.write('<p>replacement</p>'); document.close();")
        .expect("main document replacement should evaluate");

    assert!(
        vm._context_host
            .borrow()
            .pending_image_decode_request_owners_for_test()
            .is_empty(),
        "document replacement must actively retire the old element-owned decode request"
    );
    assert_eq!(
        vm.eval("globalThis.__lmImageDecodeReplacement")
            .expect("decode replacement result should evaluate"),
        "rejected:EncodingError:true"
    );

    let _ = drain_canvas_image_load_event_tasks(&mut vm, &loader).await;
    assert_eq!(
        vm.eval("globalThis.__lmImageDecodeReplacement")
            .expect("retired decode result should remain stable"),
        "rejected:EncodingError:true",
        "old resource completion must not settle against the replacement document"
    );
}

#[tokio::test]
async fn html_image_decode_keeps_child_element_owner_separate_from_parent_relevant_realm() {
    let mut vm = new_storage_test_vm("https://image-decode-cross-realm.test/page.html");

    vm.eval(
        r#"
(() => {
  const frame = document.createElement("iframe");
  frame.id = "decode-owner-frame";
  frame.srcdoc = "<body><p>original</p></body>";
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("child frame should be created");
    vm.drain_pending_child_frame_work_for_test();

    let (child_handle, child_owner) = {
        let host = vm._context_host.borrow();
        let child_handle = host
            .child_browsing_context_handles_in_document_order()
            .into_iter()
            .next()
            .expect("child frame handle");
        let child_owner = host
            .current_child_document_task_owner(child_handle)
            .expect("child document owner");
        (child_handle, child_owner)
    };
    let main_owner = vm
        .current_main_document_task_owner()
        .expect("main document owner");

    vm.eval(
        r#"
(() => {
  const frame = document.getElementById("decode-owner-frame");
  const image = document.createElement("img");
  image.src = "/images/green.png?decode-cross-realm";
  frame.contentDocument.body.appendChild(image);
  if (image.ownerDocument !== frame.contentDocument ||
      Object.getPrototypeOf(image) !== HTMLImageElement.prototype) {
    throw new Error("adoption must separate the node document from the image realm");
  }
  const promise = HTMLImageElement.prototype.decode.call(image);
  globalThis.__lmCrossRealmDecode = {
    promiseUsesParentPrototype: Object.getPrototypeOf(promise) === Promise.prototype,
    outcome: "pending"
  };
  promise.then(
    () => { globalThis.__lmCrossRealmDecode.outcome = "resolved"; },
    error => {
      globalThis.__lmCrossRealmDecode.outcome =
        `rejected:${error && error.name}:${error instanceof DOMException}`;
    }
  );
})()
"#,
    )
    .expect("cross-realm image decode request should register");

    assert_eq!(
        vm._context_host
            .borrow()
            .pending_image_decode_request_owners_for_test(),
        vec![(
            child_owner,
            crate::native_bridge::WindowExecutionContextOwner::Frame(main_owner.local_window_id),
        )],
        "element document ownership and Promise relevant realm must remain independent"
    );

    vm.eval(
        r#"
document.getElementById("decode-owner-frame").srcdoc = "<body><p>replacement</p></body>";
"#,
    )
    .expect("child replacement should enqueue");
    run_realm_prerequisite_then_expected_child_frame_semantic_turn_for_test(
        &mut vm,
        ChildFrameSemanticTurnKind::NavigationCommit,
        "child replacement must retire the old image decode owner",
    )
    .await;

    assert!(
        vm._context_host
            .borrow()
            .pending_image_decode_request_owners_for_test()
            .is_empty(),
        "child owner transaction must retire the old element-owned request"
    );
    assert_eq!(
        vm.eval(
            "`${globalThis.__lmCrossRealmDecode.promiseUsesParentPrototype}|${globalThis.__lmCrossRealmDecode.outcome}`",
        )
        .expect("cross-realm decode result should evaluate"),
        "true|pending",
        "owner retirement must not run user Promise reactions inline in the navigation turn"
    );
    vm.eval("void 0")
        .expect("a later owner turn should run the rejection reaction");
    assert_eq!(
        vm.eval("globalThis.__lmCrossRealmDecode.outcome")
            .expect("cross-realm decode rejection should evaluate"),
        "rejected:EncodingError:true",
        "retirement must reject in the still-live parent relevant realm"
    );

    assert!(
        vm.apply_next_image_load_event_body_for_test()
            .expect("stale child image body should retire"),
        "child replacement should leave one stale image body"
    );
    assert_ne!(
        vm._context_host
            .borrow()
            .current_child_document_task_owner(child_handle),
        Some(child_owner),
        "test must observe a real child document replacement"
    );
    assert_eq!(
        vm.eval("globalThis.__lmCrossRealmDecode.outcome")
            .expect("cross-realm decode result should remain stable"),
        "rejected:EncodingError:true"
    );
}

#[tokio::test]
async fn html_image_lazy_detached_sources_wait_until_inserted() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-lazy-detached.test/page.html");

    let before_insert = vm
        .eval(
            r#"
(() => {
  const empty = new Image();
  const srcset = new Image();
  globalThis.__lmLazyImageEvents = { empty, srcset, events: [] };

  empty.src = '';
  empty.loading = 'lazy';
  empty.onload = () => globalThis.__lmLazyImageEvents.events.push('empty-load');
  empty.onerror = () => globalThis.__lmLazyImageEvents.events.push('empty-error');

  srcset.src = '';
  srcset.srcset = '/images/green.png';
  srcset.loading = 'lazy';
  srcset.onload = () => globalThis.__lmLazyImageEvents.events.push('srcset-load');
  srcset.onerror = () => globalThis.__lmLazyImageEvents.events.push('srcset-error');

  return globalThis.__lmLazyImageEvents.events.join(',');
})()
"#,
        )
        .expect("lazy detached image setup should evaluate");

    assert_eq!(before_insert, "");

    let _ = drain_canvas_image_load_event_tasks(&mut vm, &loader).await;

    let after_detached_drain = vm
        .eval("globalThis.__lmLazyImageEvents.events.join(',')")
        .expect("lazy detached image state should be readable");

    assert_eq!(after_detached_drain, "");

    vm.eval(
        r#"
(() => {
  const { empty, srcset } = globalThis.__lmLazyImageEvents;
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  document.documentElement.appendChild(empty);
  document.documentElement.appendChild(srcset);
})()
"#,
    )
    .expect("lazy images should append");

    assert!(
        vm.refresh_layout_snapshot_for_test(moli_layout::LayoutViewport::new(800, 600, 1.0,))
            .expect("inserted lazy-image layout refresh should succeed")
    );
    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "inserted lazy image events should dispatch"
    );

    let after_insert = vm
        .eval("globalThis.__lmLazyImageEvents.events.join(',')")
        .expect("inserted lazy image events should be readable");

    assert_eq!(after_insert, "empty-error,srcset-load");
}

#[tokio::test]
async fn html_image_disconnected_lazy_defers_while_auto_and_eager_load() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm("https://image-disconnected-lazy.test/page.html");

    vm.eval(
        r#"
(() => {
  globalThis.__lmDisconnectedLazy = [];
  x = new Image();
  x.loading = 'auto';
  x.onload = () => globalThis.__lmDisconnectedLazy.push('auto-load');
  x.onerror = () => globalThis.__lmDisconnectedLazy.push('auto-error');
  x.src = 'resources/image.png?auto';

  x = new Image();
  x.loading = 'eager';
  x.onload = () => globalThis.__lmDisconnectedLazy.push('eager-load');
  x.onerror = () => globalThis.__lmDisconnectedLazy.push('eager-error');
  x.src = 'resources/image.png?eager';

  x = new Image();
  x.loading = 'lazy';
  x.onload = () => globalThis.__lmDisconnectedLazy.push('lazy-load');
  x.onerror = () => globalThis.__lmDisconnectedLazy.push('lazy-error');
  x.src = 'resources/image.png?lazy';
})()
"#,
    )
    .expect("disconnected image setup should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "disconnected image events should drain"
    );

    let result = vm
        .eval("globalThis.__lmDisconnectedLazy.join(',')")
        .expect("disconnected image event state should be readable");

    assert_eq!(result, "auto-load,eager-load");
}

#[tokio::test]
async fn html_image_below_viewport_lazy_waits_until_scroll_reveal() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-lazy-scroll.test/page.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML = `
    <img id="top" loading="lazy" src="resources/image.png?top">
    <div style="height:3000px"></div>
    <img id="below" loading="lazy" src="resources/image.png?below">`;
  globalThis.__lmLazyScrollEvents = [];
  const topImage = document.getElementById('top');
  const belowImage = document.getElementById('below');
  topImage.onload = () => globalThis.__lmLazyScrollEvents.push('top-load:' + topImage.complete);
  belowImage.onload = () => globalThis.__lmLazyScrollEvents.push('below-load:' + belowImage.complete);
})()
"#,
    )
    .expect("lazy scroll setup should evaluate");

    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        0,
        "lazy requests wait for a real layout sample"
    );
    assert!(
        vm.refresh_layout_snapshot_for_test(moli_layout::LayoutViewport::new(800, 600, 1.0,))
            .expect("initial lazy-image layout refresh should succeed")
    );
    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "the near-viewport lazy image should be admitted"
    );

    let after_load = vm
        .eval("globalThis.__lmLazyScrollEvents.join('|')")
        .expect("lazy scroll state after load should be readable");

    assert_eq!(after_load, "top-load:true");

    vm.eval("document.getElementById('below').scrollIntoView()")
        .expect("scrollIntoView should reveal lazy image");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "live scroll offsets should reveal the far lazy image from the latest snapshot"
    );

    let after_scroll = vm
        .eval("globalThis.__lmLazyScrollEvents.join('|')")
        .expect("lazy scroll state after reveal should be readable");

    assert_eq!(after_scroll, "top-load:true|below-load:true");
}

#[tokio::test]
async fn html_image_loading_change_to_eager_reveals_deferred_lazy_image() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-lazy-eager.test/page.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML = `
    <div style="height:3000px"></div>
    <img id="below" loading="lazy" src="resources/image.png?below-eager">`;
  globalThis.__lmLazyEagerEvents = [];
  const belowImage = document.getElementById('below');
  belowImage.onload = () => globalThis.__lmLazyEagerEvents.push('load:' + belowImage.complete);
})()
"#,
    )
    .expect("lazy eager setup should evaluate");

    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        0,
        "the lazy image should not start before a layout sample"
    );
    assert!(
        vm.refresh_layout_snapshot_for_test(moli_layout::LayoutViewport::new(800, 600, 1.0,))
            .expect("far lazy-image layout refresh should succeed")
    );
    assert_eq!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await,
        0,
        "a real far-below fragment must remain deferred"
    );

    let after_load = vm
        .eval("globalThis.__lmLazyEagerEvents.join('|')")
        .expect("lazy eager state after load should be readable");

    assert_eq!(after_load, "");

    vm.eval("document.getElementById('below').loading = 'eager'")
        .expect("loading eager mutation should evaluate");

    assert!(
        drain_canvas_image_load_event_tasks(&mut vm, &loader).await > 0,
        "changing loading to eager should start the exact request"
    );

    let after_eager = vm
        .eval("globalThis.__lmLazyEagerEvents.join('|')")
        .expect("lazy eager state after mutation should be readable");

    assert_eq!(after_eager, "load:true");
}

#[tokio::test]
async fn html_image_lifecycle_dispatch_uses_error_event_for_non_image_data_source() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://image-load-order.test/");

    let before_load = vm
        .eval(
            r#"
(() => {
  const img = document.createElement('img');
  (document.body || document.documentElement || document).appendChild(img);
  globalThis.__lmBrokenImageEvents = [];
  img.onload = () => { globalThis.__lmBrokenImageEvents.push('load:' + img.complete); };
  img.onerror = () => { globalThis.__lmBrokenImageEvents.push('error:' + img.complete); };
  img.src = 'data:text/plain,not-an-image';
  return img.complete;
})()
"#,
        )
        .expect("broken image setup should evaluate");

    assert_eq!(before_load, "false");

    run_one_canvas_image_load_event_task(&mut vm, &loader).await;

    let after_load = vm
        .eval("globalThis.__lmBrokenImageEvents.join('|')")
        .expect("broken image events should be readable");

    assert_eq!(after_load, "error:true");
}

#[tokio::test]
async fn html_image_invalid_data_source_dispatches_plain_error_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm(
        "https://image-load-order.test/html/semantics/embedded-content/the-img-element/",
    );

    let before_load = vm
        .eval(
            r#"
(() => {
  const img = document.createElement('img');
  (document.body || document.documentElement || document).appendChild(img);
  globalThis.__lmMissingImageEvents = [];
  img.onload = () => { globalThis.__lmMissingImageEvents.push('load:' + img.complete); };
  img.onerror = (event) => {
    globalThis.__lmMissingImageEvents.push([
      event.type,
      img.complete,
      event instanceof Event,
      event instanceof Error,
      event instanceof DOMException
    ].join(':'));
  };
  img.src = 'data:text/plain,not-an-image';
  return img.complete;
})()
"#,
        )
        .expect("missing image setup should evaluate");

    assert_eq!(before_load, "false");

    run_one_canvas_image_load_event_task(&mut vm, &loader).await;

    let after_load = vm
        .eval("globalThis.__lmMissingImageEvents.join('|')")
        .expect("missing image events should be readable");

    assert_eq!(after_load, "error:true:true:false:false");
}

async fn spawn_gated_image_csp_child_document_server() -> (
    String,
    tokio::sync::oneshot::Receiver<String>,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind gated child document resource server");
    let addr = listener
        .local_addr()
        .expect("gated child document resource server addr");
    let (request_tx, request_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (mut stream, _) = listener
            .accept()
            .await
            .expect("accept gated child document resource request");
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        loop {
            let read = stream
                .read(&mut buffer)
                .await
                .expect("read gated child document resource request");
            if read == 0 {
                break;
            }
            request.extend_from_slice(&buffer[..read]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let _ = request_tx.send(String::from_utf8_lossy(&request).into_owned());
        let _ = release_rx.await;
        let body = "<!doctype html><p>child document</p>";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
    });
    (
        format!("http://{addr}/child.html"),
        request_rx,
        release_tx,
        server,
    )
}
