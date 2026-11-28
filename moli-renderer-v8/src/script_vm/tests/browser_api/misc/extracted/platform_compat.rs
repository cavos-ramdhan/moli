use super::*;

#[test]
fn zhihu_capability_probe_fixture_exposes_expected_probe_keyset() {
    let value = eval_probe_fixture_output(
        "https://probe.test/zhihu-capability-probe.html",
        ZHIHU_CAPABILITY_PROBE_HTML,
    );

    let keys = value
        .as_object()
        .expect("capability probe output should be an object")
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let expected = [
        "audio",
        "canvasContextCtor",
        "canvasCtor",
        "canvasGetContextType",
        "canvasTag",
        "canvasToDataURLType",
        "createElementChainLastTag",
        "createElementTagMismatchCount",
        "crypto",
        "customElementsType",
        "documentAllCtor",
        "documentAllLengthType",
        "documentAllLooseUndefined",
        "documentAllStrictUndefined",
        "documentAllToString",
        "documentAllType",
        "documentAllValueType",
        "errorStackGetterTriggered",
        "globalType",
        "historyLocation",
        "htmlAllCollectionCheck",
        "mediaDevices",
        "mediaSource",
        "mimeTypes",
        "navigatorInfo",
        "newDocumentAllCtor",
        "newDocumentAllLengthType",
        "newDocumentAllString",
        "newDocumentAllTag",
        "newDocumentAllType",
        "phantomFlags",
        "plugins",
        "processType",
        "screenInfo",
        "storage",
        "timers",
        "touch",
        "userAgent",
        "webdriver",
        "webgl",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();

    assert_eq!(keys, expected);
}
#[test]
fn zhihu_capability_probe_fixture_matches_stable_moli_baseline() {
    let value = eval_probe_fixture_output(
        "https://probe.test/zhihu-capability-probe.html",
        ZHIHU_CAPABILITY_PROBE_HTML,
    );

    let navigator = value["navigatorInfo"]
        .as_object()
        .expect("navigatorInfo should be an object");
    assert_eq!(value["userAgent"], DEFAULT_USER_AGENT);
    assert_eq!(
        navigator.get("platform"),
        Some(&serde_json::Value::String(
            DEFAULT_WINDOW_SURFACE_PROFILE.platform.to_owned()
        ))
    );
    assert_eq!(
        navigator.get("language"),
        Some(&serde_json::Value::String("en-US".to_owned()))
    );
    assert_eq!(
        navigator.get("languages"),
        Some(&serde_json::json!(["en-US", "en"]))
    );
    assert_eq!(
        navigator.get("vendor"),
        Some(&serde_json::Value::String("Google Inc.".to_owned()))
    );
    assert_eq!(
        navigator.get("hardwareConcurrency"),
        Some(&serde_json::Value::from(4))
    );
    assert_eq!(
        navigator.get("maxTouchPoints"),
        Some(&serde_json::Value::from(0))
    );
    assert_eq!(
        navigator.get("deviceMemory"),
        Some(&serde_json::Value::from(8))
    );
    assert_eq!(
        navigator.get("pdfViewerEnabled"),
        Some(&serde_json::Value::Bool(true))
    );
    assert_eq!(navigator.get("doNotTrack"), Some(&serde_json::Value::Null));

    assert_eq!(value["plugins"]["ctor"], "PluginArray");
    assert_eq!(value["plugins"]["length"], 5);
    assert_eq!(value["mimeTypes"]["ctor"], "MimeTypeArray");
    assert_eq!(value["mimeTypes"]["length"], 2);
    assert_eq!(value["customElementsType"], "object");

    assert_eq!(value["documentAllType"], "undefined");
    assert_eq!(value["documentAllValueType"], "undefined");
    assert_eq!(value["documentAllLooseUndefined"], true);
    assert_eq!(value["documentAllStrictUndefined"], false);
    assert_eq!(value["documentAllLengthType"], "number");
    assert_eq!(value["documentAllToString"], "[object HTMLAllCollection]");
    assert_eq!(value["createElementTagMismatchCount"], 0);
    assert_eq!(value["createElementChainLastTag"], "A");

    assert_eq!(value["canvasCtor"], "HTMLCanvasElement");
    assert_eq!(value["canvasContextCtor"], "CanvasRenderingContext2D");
    assert_eq!(value["canvasToDataURLType"], "function");
    assert_eq!(value["webgl"]["ctor"], "WebGLRenderingContext");
    assert_eq!(value["webgl"]["getParameterType"], "function");
    assert_eq!(value["webdriver"], false);

    let phantom_flags = value["phantomFlags"]
        .as_object()
        .expect("phantomFlags should be an object");
    for key in [
        "__phantomas",
        "_phantom",
        "WebPage",
        "fxdriver_id",
        "__fxdriver_unwrapped",
        "ubot",
        "CasperError",
        "casper",
        "patchRequire",
        "cdc",
        "__webdriver_script_fn",
        "_resourceLoader",
        "_sessionHistory",
        "_virtualConsole",
    ] {
        assert_eq!(
            phantom_flags.get(key),
            Some(&serde_json::Value::String("undefined".to_owned())),
            "unexpected automation marker state for {key}"
        );
    }

    assert_eq!(value["storage"]["localStorage"], "object");
    assert_eq!(value["storage"]["sessionStorage"], "object");
    assert_eq!(value["storage"]["lsGetItem"], "function");
    assert_eq!(value["errorStackGetterTriggered"], 1);
    assert_eq!(value["processType"], "undefined");
    assert_eq!(value["globalType"], "undefined");

    assert_eq!(value["screenInfo"]["availWidth"], 1920);
    assert_eq!(value["screenInfo"]["availHeight"], 1080);
    assert_eq!(value["screenInfo"]["colorDepth"], 24);
    assert_eq!(value["screenInfo"]["pixelDepth"], 24);
    assert_eq!(value["screenInfo"]["devicePixelRatio"], 1);

    assert_eq!(value["timers"]["setTimeout"], "function");
    assert_eq!(value["timers"]["setInterval"], "function");
    assert_eq!(value["timers"]["stop"], "function");
    assert_eq!(value["timers"]["print"], "function");
    assert_eq!(value["timers"]["open"], "function");
    assert_eq!(value["timers"]["topEqSelf"], true);

    assert_eq!(value["mediaDevices"]["ctor"], "MediaDevices");
    assert_eq!(value["mediaDevices"]["enumerateDevicesType"], "function");
    assert_eq!(value["audio"]["contextCtor"], "OfflineAudioContext");
    assert_eq!(value["audio"]["startRenderingType"], "function");
    assert_eq!(value["touch"]["touchEvent"], "function");
    assert_eq!(value["touch"]["touchCtor"], "function");
    assert_eq!(value["mediaSource"]["MediaSourceType"], "function");
    assert_eq!(value["mediaSource"]["avc1"], true);
    assert_eq!(value["crypto"]["cryptoType"], "object");
    assert_eq!(value["crypto"]["getRandomValuesType"], "function");
    let sample = value["crypto"]["sample"]
        .as_array()
        .expect("crypto sample should be an array");
    assert_eq!(sample.len(), 4);
    assert!(
        sample
            .iter()
            .any(|entry: &serde_json::Value| entry.as_u64().unwrap_or_default() != 0),
        "crypto sample should not be all zeros"
    );

    assert_eq!(value["historyLocation"]["pushState"], "function");
    assert_eq!(value["historyLocation"]["replaceState"], "function");
    assert_eq!(
        value["historyLocation"]["href"],
        "https://probe.test/zhihu-capability-probe.html"
    );
    assert_eq!(value["historyLocation"]["hostname"], "probe.test");
}
#[test]
fn zhihu_bot_detection_harness_fixture_exposes_expected_sections() {
    let value = eval_probe_fixture_output(
        "https://probe.test/zhihu-bot-detection-harness.html",
        ZHIHU_BOT_DETECTION_HARNESS_HTML,
    );

    let keys = value
        .as_object()
        .expect("bot detection harness output should be an object")
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let expected = [
        "automationMarkers",
        "canvasWebgl",
        "descriptors",
        "documentAll",
        "globalFunctions",
        "mediaSource",
        "nativeSurface",
        "navigatorProfile",
        "pluginsMimeTypes",
        "screenTouch",
        "serverEscape",
        "storage",
        "windowAliases",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();

    assert_eq!(keys, expected);

    let mut errors = Vec::new();
    collect_probe_error_paths(&value, "", &mut errors);
    assert!(
        errors.is_empty(),
        "bot detection harness should not surface probe errors: {errors:#?}"
    );
}
#[test]
fn zhihu_bot_detection_harness_fixture_matches_stable_moli_baseline() {
    let value = eval_probe_fixture_output(
        "https://probe.test/zhihu-bot-detection-harness.html",
        ZHIHU_BOT_DETECTION_HARNESS_HTML,
    );

    assert_eq!(value["windowAliases"]["windowEqGlobalThis"], true);
    assert_eq!(value["windowAliases"]["selfEqGlobalThis"], true);
    assert_eq!(value["windowAliases"]["topEqGlobalThis"], true);
    assert_eq!(value["windowAliases"]["parentEqGlobalThis"], true);
    assert_eq!(value["windowAliases"]["framesEqGlobalThis"], true);
    assert_eq!(value["windowAliases"]["namedWindowType"], "object");
    assert_eq!(value["windowAliases"]["namedProbeHit"], true);

    for key in [
        "__phantomas",
        "_phantom",
        "WebPage",
        "fxdriver_id",
        "__fxdriver_unwrapped",
        "ubot",
        "CasperError",
        "casper",
        "$cdc_asdjflasutopfhvcZLmcfl_",
        "__webdriver_script_fn",
        "patchRequire",
    ] {
        assert_eq!(value["automationMarkers"][key], "undefined");
    }

    for key in [
        "_resourceLoader",
        "_sessionHistory",
        "_virtualConsole",
        "_parent",
        "_origin",
        "_document",
        "process",
        "global",
    ] {
        assert_eq!(value["serverEscape"]["window"][key], "undefined");
    }
    for key in [
        "process",
        "global",
        "require",
        "module",
        "exports",
        "__dirname",
        "__filename",
        "executeUserEntryPoint",
        "node",
        "JSDOM",
        "ws",
    ] {
        assert_eq!(value["serverEscape"]["dynamic"][key], "undefined");
    }

    assert_eq!(value["globalFunctions"]["addEventListenerType"], "function");
    assert_eq!(
        value["globalFunctions"]["removeEventListenerType"],
        "function"
    );
    assert_eq!(value["globalFunctions"]["dispatchEventType"], "function");
    assert_eq!(value["globalFunctions"]["addEventListenerLength"], 2);
    assert_eq!(value["globalFunctions"]["removeEventListenerLength"], 2);
    assert_eq!(value["globalFunctions"]["dispatchEventLength"], 1);
    assert_eq!(value["globalFunctions"]["blurType"], "function");
    assert_eq!(value["globalFunctions"]["blurLength"], 0);
    assert_eq!(value["globalFunctions"]["findType"], "function");
    assert_eq!(value["globalFunctions"]["findLength"], 0);
    assert_eq!(value["globalFunctions"]["stopType"], "function");
    assert_eq!(value["globalFunctions"]["printType"], "function");
    assert_eq!(value["globalFunctions"]["openType"], "function");
    assert_eq!(value["globalFunctions"]["bareMatchesWindowAdd"], true);
    assert_eq!(value["globalFunctions"]["ownAddEventListener"], false);

    assert_eq!(value["descriptors"]["window"]["present"], true);
    assert_eq!(value["descriptors"]["window"]["configurable"], false);
    assert_eq!(value["descriptors"]["window"]["hasGetter"], true);
    assert_eq!(value["descriptors"]["document"]["present"], true);
    assert_eq!(value["descriptors"]["document"]["configurable"], false);
    assert_eq!(value["descriptors"]["document"]["hasGetter"], true);

    for key in [
        "open",
        "print",
        "stop",
        "blur",
        "find",
        "addEventListener",
        "removeEventListener",
        "dispatchEvent",
        "getRandomValues",
        "isTypeSupported",
        "documentAllGetter",
        "webdriverGetter",
        "screenAvailWidthGetter",
    ] {
        assert_eq!(
            value["nativeSurface"][key], true,
            "{key} should look native"
        );
    }

    assert_eq!(value["documentAll"]["type"], "undefined");
    assert_eq!(value["documentAll"]["looseUndefined"], true);
    assert_eq!(value["documentAll"]["strictUndefined"], false);
    assert_eq!(value["documentAll"]["lengthType"], "number");
    assert_eq!(value["documentAll"]["tag"], "[object HTMLAllCollection]");
    assert_eq!(value["documentAll"]["ctor"], serde_json::Value::Null);
    assert_eq!(value["documentAll"]["detachedType"], "object");
    assert_eq!(value["documentAll"]["detachedLengthType"], "undefined");
    assert_eq!(value["documentAll"]["detachedTag"], "[object Null]");
    assert_eq!(value["documentAll"]["detachedString"], "null");
    assert_eq!(value["documentAll"]["namedHit"], true);

    assert_eq!(value["navigatorProfile"]["userAgent"], DEFAULT_USER_AGENT);
    assert_eq!(value["navigatorProfile"]["vendor"], "Google Inc.");
    assert_eq!(
        value["navigatorProfile"]["platform"],
        DEFAULT_WINDOW_SURFACE_PROFILE.platform
    );
    assert_eq!(value["navigatorProfile"]["language"], "en-US");
    assert_eq!(
        value["navigatorProfile"]["languages"],
        serde_json::json!(["en-US", "en"])
    );
    assert_eq!(value["navigatorProfile"]["webdriver"], false);
    assert_eq!(value["navigatorProfile"]["hardwareConcurrency"], 4);
    assert_eq!(value["navigatorProfile"]["maxTouchPoints"], 0);
    assert_eq!(value["navigatorProfile"]["deviceMemory"], 8);
    assert_eq!(value["navigatorProfile"]["pdfViewerEnabled"], true);

    assert_eq!(value["pluginsMimeTypes"]["plugins"]["ctor"], "PluginArray");
    assert_eq!(value["pluginsMimeTypes"]["plugins"]["length"], 5);
    assert_eq!(
        value["pluginsMimeTypes"]["mimeTypes"]["ctor"],
        "MimeTypeArray"
    );
    assert_eq!(value["pluginsMimeTypes"]["mimeTypes"]["length"], 2);

    assert_eq!(value["screenTouch"]["width"], 1920);
    assert_eq!(value["screenTouch"]["height"], 1080);
    assert_eq!(value["screenTouch"]["availWidth"], 1920);
    assert_eq!(value["screenTouch"]["availHeight"], 1080);
    assert_eq!(value["screenTouch"]["availLeft"], 0);
    assert_eq!(value["screenTouch"]["availTop"], 0);
    assert_eq!(value["screenTouch"]["colorDepth"], 24);
    assert_eq!(value["screenTouch"]["pixelDepth"], 24);
    assert_eq!(value["screenTouch"]["orientationType"], "landscape-primary");
    assert_eq!(value["screenTouch"]["touchType"], "function");
    assert_eq!(value["screenTouch"]["touchEventType"], "function");
    assert_eq!(value["screenTouch"]["ontouchstartType"], "object");

    assert_eq!(value["canvasWebgl"]["canvasCtor"], "HTMLCanvasElement");
    assert_eq!(value["canvasWebgl"]["canvasTag"], "CANVAS");
    assert_eq!(value["canvasWebgl"]["getContextType"], "function");
    assert_eq!(value["canvasWebgl"]["toDataURLType"], "function");
    assert_eq!(
        value["canvasWebgl"]["context2dCtor"],
        "CanvasRenderingContext2D"
    );
    assert_eq!(value["canvasWebgl"]["webglCtor"], serde_json::Value::Null);
    assert_eq!(value["canvasWebgl"]["webglGetParameterType"], "undefined");

    assert_eq!(value["mediaSource"]["ctorType"], "function");
    assert_eq!(value["mediaSource"]["name"], "MediaSource");
    assert_eq!(value["mediaSource"]["staticName"], "isTypeSupported");
    assert_eq!(value["mediaSource"]["avc1"], true);
    assert_eq!(value["mediaSource"]["vp09"], false);
    assert_eq!(value["mediaSource"]["instanceOf"], true);
    assert_eq!(value["mediaSource"]["prototypeMatches"], true);
    assert_eq!(value["mediaSource"]["ownKeys"], serde_json::json!([]));

    assert_eq!(value["storage"]["localStorageType"], "object");
    assert_eq!(value["storage"]["sessionStorageType"], "object");
    assert_eq!(value["storage"]["localStorageGetItemType"], "function");
    assert_eq!(value["storage"]["sessionStorageGetItemType"], "function");
}
#[tokio::test]
async fn webassembly_compile_accepts_spec_valid_bounds_above_v8_instantiation_limits() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = crate::runtime::PageVmTaskExecutorTestHarness::new(
        url::Url::parse("https://wasm-declared-limits.test/").expect("test URL"),
        &loader,
    );
    vm.document_runtime.note_dom_content_loaded_dispatched();
    vm.eval(
        r#"
        (() => {
          globalThis.__wasmDeclaredLimitResults = [];
          const memory64Maximum = new Uint8Array([
            0,97,115,109,1,0,0,0,
            5,10,1,5,0,128,128,128,128,128,128,64
          ]);
          const memory64Initial = new Uint8Array([
            0,97,115,109,1,0,0,0,
            5,9,1,4,128,128,128,128,128,128,64
          ]);
          const table32Initial = new Uint8Array([
            0,97,115,109,1,0,0,0,
            4,8,1,112,0,255,255,255,255,15
          ]);
          const record = value => __wasmDeclaredLimitResults.push(value);
          record("shape:" + [
            WebAssembly.Module.name,
            WebAssembly.Module.length,
            Object.prototype.propertyIsEnumerable.call(WebAssembly, "Module"),
            WebAssembly.validate.name,
            WebAssembly.validate.length,
            Object.prototype.propertyIsEnumerable.call(WebAssembly, "validate"),
            WebAssembly.compile.name,
            WebAssembly.compile.length,
            Object.prototype.propertyIsEnumerable.call(WebAssembly, "compile"),
            WebAssembly.instantiate.name,
            WebAssembly.instantiate.length,
            Object.prototype.propertyIsEnumerable.call(WebAssembly, "instantiate"),
            WebAssembly.Instance.name,
            WebAssembly.Instance.length
          ].join(":"));
          record("validate:" + [
            WebAssembly.validate(memory64Maximum),
            WebAssembly.validate(memory64Initial),
            WebAssembly.validate(table32Initial)
          ].join(":"));
          record("module-statics:" + ["exports", "imports", "customSections"]
            .flatMap(name => [
              typeof WebAssembly.Module[name],
              WebAssembly.Module[name] && WebAssembly.Module[name].name,
              WebAssembly.Module[name] && WebAssembly.Module[name].length,
              Object.prototype.propertyIsEnumerable.call(WebAssembly.Module, name)
            ]).join(":"));

          const directMaximumModule = new WebAssembly.Module(memory64Maximum);
          const directMaximumInstance = new WebAssembly.Instance(directMaximumModule);
          record("direct-maximum:" + [
            directMaximumModule instanceof WebAssembly.Module,
            directMaximumInstance instanceof WebAssembly.Instance
          ].join(":"));
          const directInitialModule = new WebAssembly.Module(memory64Initial);
          record("direct-initial-module:" +
            (directInitialModule instanceof WebAssembly.Module));
          try {
            new WebAssembly.Instance(directInitialModule);
            record("direct-initial-sync:resolved");
          } catch (error) {
            record("direct-initial-sync:" + error.constructor.name);
          }
          try {
            new WebAssembly.Instance(structuredClone(directInitialModule));
            record("direct-initial-clone:resolved");
          } catch (error) {
            record("direct-initial-clone:" + error.constructor.name);
          }

          const guarded = (label, bytes) => WebAssembly.compile(bytes).then(module => {
            record(label + "-module:" + (module instanceof WebAssembly.Module));
            try {
              new WebAssembly.Instance(module);
              record(label + "-sync:resolved");
            } catch (error) {
              record(label + "-sync:" + error.constructor.name);
            }
            const clone = structuredClone(module);
            try {
              new WebAssembly.Instance(clone);
              record(label + "-clone:resolved");
            } catch (error) {
              record(label + "-clone:" + error.constructor.name);
            }
            return WebAssembly.instantiate(module).then(
              () => record(label + "-async:resolved"),
              error => record(label + "-async:" + error.constructor.name)
            );
          });

          Promise.all([
            WebAssembly.compile(memory64Maximum).then(module =>
              WebAssembly.instantiate(module).then(instance => {
                record("maximum:" + [
                  module instanceof WebAssembly.Module,
                  instance instanceof WebAssembly.Instance
                ].join(":"));
              })
            ),
            guarded("memory-initial", memory64Initial),
            guarded("table-initial", table32Initial)
          ]).then(
            () => record("done"),
            error => record("unexpected:" + error.constructor.name + ":" + error.message)
          );
          return "scheduled";
        })()
        "#,
    )
    .expect("WebAssembly declared-limit setup should evaluate");

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if vm
            .eval("__wasmDeclaredLimitResults.includes('done')")
            .expect("WebAssembly declared-limit completion should evaluate")
            == "true"
        {
            break;
        }

        if vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("production selected Page-task dispatcher should run")
        {
            continue;
        }

        let remaining = deadline
            .checked_duration_since(std::time::Instant::now())
            .expect("WebAssembly declared-limit foreground task should settle before timeout");
        let arrived = tokio::time::timeout(remaining, vm.wait_for_v8_foreground_task_arrival())
            .await
            .expect("WebAssembly declared-limit foreground task should settle before timeout");
        assert!(
            arrived,
            "V8 foreground source closed before the declared-limit task arrived"
        );
    }
    let result = vm
        .eval("__wasmDeclaredLimitResults.slice().sort().join('|')")
        .expect("WebAssembly declared-limit results should evaluate");
    assert_eq!(
        result,
        "direct-initial-clone:RangeError|direct-initial-module:true|direct-initial-sync:RangeError|direct-maximum:true:true|done|maximum:true:true|memory-initial-async:RangeError|memory-initial-clone:RangeError|memory-initial-module:true|memory-initial-sync:RangeError|module-statics:function:exports:1:true:function:imports:1:true:function:customSections:2:true|shape:Module:1:false:validate:1:true:compile:1:true:instantiate:1:true:Instance:1|table-initial-async:RangeError|table-initial-clone:RangeError|table-initial-module:true|table-initial-sync:RangeError|validate:true:true:true"
    );
}

#[test]
fn async_clipboard_interfaces_are_branded_and_round_trip_text_data() {
    let mut vm = new_storage_page_task_executor_test_vm("https://async-clipboard.test/");

    let shape = vm
        .eval(
            r#"
            (() => {
              const clipboard = navigator.clipboard;
              const item = new ClipboardItem(
                { "text/plain": "hello", "not a/real type": "opaque" },
                { presentationStyle: "inline" }
              );
              const writableItem = new ClipboardItem({ "text/plain": "hello" });
              const invalidCustomItem = new ClipboardItem({
                "application/x-private": new Blob(["x"], {
                  type: "application/x-private"
                })
              });
              const mismatchedCustomItem = new ClipboardItem({
                "web text/plain": new Blob(["x"], { type: "text/custom" })
              });
              const stringPngItem = new ClipboardItem({ "image/png": "not an image" });
              const method = (object, name) => {
                const descriptor = Object.getOwnPropertyDescriptor(object, name);
                return [
                  typeof descriptor?.value,
                  descriptor?.value?.name,
                  descriptor?.value?.length,
                  descriptor?.enumerable,
                  descriptor?.writable,
                  descriptor?.configurable
                ].join(":");
              };
              const accessor = (object, name) => {
                const descriptor = Object.getOwnPropertyDescriptor(object, name);
                return [
                  typeof descriptor?.get,
                  descriptor?.get?.name,
                  descriptor?.get?.length,
                  typeof descriptor?.set,
                  descriptor?.enumerable,
                  descriptor?.configurable
                ].join(":");
              };
              const errorName = callback => {
                try {
                  callback();
                  return "none";
                } catch (error) {
                  return error && error.name;
                }
              };
              const presentationStyleGetter = Object.getOwnPropertyDescriptor(
                ClipboardItem.prototype,
                "presentationStyle"
              ).get;
              const typesGetter = Object.getOwnPropertyDescriptor(
                ClipboardItem.prototype,
                "types"
              ).get;

              globalThis.__asyncClipboardProbe = { state: "pending" };
              const rejectionName = promise => Promise.resolve(promise).then(
                () => "resolved",
                error => error && error.name
              );
              (async () => {
                const initialBlob = await item.getType("text/plain");
                const initialText = await initialBlob.text();
                const opaqueBlob = await item.getType("not a/real type");
                const opaqueText = await opaqueBlob.text();
                await clipboard.write([writableItem]);
                const writtenText = await clipboard.readText();
                const readItems = await clipboard.read({ unsanitized: ["text/html"] });
                await clipboard.writeText("next");
                const textItems = await clipboard.read();
                const textBlob = await textItems[0].getType("text/plain");
                const roundTripText = await textBlob.text();
                const rejections = await Promise.all([
                  rejectionName(Clipboard.prototype.read.call({})),
                  rejectionName(Clipboard.prototype.write.call({}, [item])),
                  rejectionName(clipboard.writeText()),
                  rejectionName(clipboard.write([])),
                  rejectionName(clipboard.read({ unsanitized: ["text/html", "text/plain"] })),
                  rejectionName(item.getType()),
                  rejectionName(item.getType("missing/type")),
                  rejectionName(ClipboardItem.prototype.getType.call({}, "text/plain")),
                  rejectionName(clipboard.write([invalidCustomItem])),
                  rejectionName(clipboard.write([mismatchedCustomItem])),
                  rejectionName(clipboard.write([stringPngItem]))
                ]);
                globalThis.__asyncClipboardProbe = {
                  state: "done",
                  initialBlob: [initialBlob instanceof Blob, initialBlob.type, initialText],
                  writtenText,
                  read: [
                    readItems.length,
                    readItems[0] === writableItem,
                    opaqueText,
                    Object.isFrozen(readItems)
                  ],
                  textWrite: [
                    textItems.length,
                    textItems[0] instanceof ClipboardItem,
                    textItems[0].types.join(","),
                    roundTripText
                  ],
                  rejections
                };
              })().catch(error => {
                globalThis.__asyncClipboardProbe = {
                  state: "failed",
                  error: `${error && error.name}:${error && error.message}`
                };
              });

              return JSON.stringify({
                constructors: [
                  typeof Clipboard,
                  Clipboard.name,
                  Clipboard.length,
                  typeof ClipboardItem,
                  ClipboardItem.name,
                  ClipboardItem.length
                ],
                clipboard: [
                  navigator.clipboard === navigator.clipboard,
                  clipboard instanceof Clipboard,
                  clipboard instanceof EventTarget,
                  Object.getPrototypeOf(clipboard) === Clipboard.prototype,
                  Object.prototype.toString.call(clipboard),
                  Object.keys(clipboard).join(","),
                  Object.keys(Clipboard.prototype).join(",")
                ],
                methods: [
                  method(Clipboard.prototype, "read"),
                  method(Clipboard.prototype, "readText"),
                  method(Clipboard.prototype, "write"),
                  method(Clipboard.prototype, "writeText")
                ],
                item: [
                  item instanceof ClipboardItem,
                  Object.getPrototypeOf(item) === ClipboardItem.prototype,
                  Object.prototype.toString.call(item),
                  Object.keys(item).join(","),
                  item.presentationStyle,
                  item.types.join(","),
                  Object.isFrozen(item.types),
                  Object.keys(ClipboardItem.prototype).join(",")
                ],
                itemMembers: [
                  accessor(ClipboardItem.prototype, "presentationStyle"),
                  accessor(ClipboardItem.prototype, "types"),
                  method(ClipboardItem.prototype, "getType"),
                  method(ClipboardItem, "supports")
                ],
                supports: [
                  ClipboardItem.supports("text/plain"),
                  ClipboardItem.supports("web foo/bar"),
                  ClipboardItem.supports("foo/bar")
                ],
                syncErrors: [
                  errorName(() => new Clipboard()),
                  errorName(() => Clipboard()),
                  errorName(() => ClipboardItem({ "text/plain": "x" })),
                  errorName(() => new ClipboardItem()),
                  errorName(() => new ClipboardItem(null)),
                  errorName(() => new ClipboardItem({})),
                  errorName(() => presentationStyleGetter.call({})),
                  errorName(() => typesGetter.call({}))
                ]
              });
            })()
            "#,
        )
        .expect("Async Clipboard interface shape should evaluate");

    assert_eq!(
        shape,
        r#"{"constructors":["function","Clipboard",0,"function","ClipboardItem",1],"clipboard":[true,true,true,true,"[object Clipboard]","","read,readText,write,writeText"],"methods":["function:read:0:true:true:true","function:readText:0:true:true:true","function:write:1:true:true:true","function:writeText:1:true:true:true"],"item":[true,true,"[object ClipboardItem]","","inline","text/plain,not a/real type",true,"presentationStyle,types,getType"],"itemMembers":["function:get presentationStyle:0:undefined:true:true","function:get types:0:undefined:true:true","function:getType:1:true:true:true","function:supports:1:true:true:true"],"supports":[true,true,false],"syncErrors":["TypeError","TypeError","TypeError","TypeError","TypeError","TypeError","TypeError","TypeError"]}"#
    );

    vm.eval_after_selected_page_tasks("0")
        .expect("Async Clipboard Blob reads should complete through file-reading tasks");
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__asyncClipboardProbe)")
            .expect("Async Clipboard promise result should evaluate"),
        r#"{"state":"done","initialBlob":[true,"text/plain","hello"],"writtenText":"hello","read":[1,false,"opaque",false],"textWrite":[1,true,"text/plain","next"],"rejections":["TypeError","TypeError","TypeError","NotAllowedError","NotAllowedError","TypeError","NotFoundError","TypeError","NotAllowedError","NotAllowedError","TypeError"]}"#
    );
}

#[test]
fn automation_override_preserves_the_native_webdriver_baseline() {
    let mut vm = new_storage_test_vm("https://native-automation.test/");
    for baseline in [false, true] {
        // Seed the browser-owned baseline, independently of Emulation state.
        vm.with_default_context_scope(|scope, _| {
            let global = scope.get_current_context().global(scope);
            let navigator_key = v8::String::new(scope, "navigator").unwrap();
            let navigator =
                v8::Local::<v8::Object>::try_from(global.get(scope, navigator_key.into()).unwrap())
                    .unwrap();
            let backing = v8::Local::<v8::Object>::try_from(
                crate::util::get_private_value(scope, navigator, "__moliNavigatorRuntimeData")
                    .unwrap(),
            )
            .unwrap();
            let key = v8::String::new(scope, "webdriver").unwrap();
            let value = v8::Boolean::new(scope, baseline);
            assert_eq!(backing.set(scope, key.into(), value.into()), Some(true));
            Ok(())
        })
        .unwrap();
        for enabled in [false, true, false] {
            vm.set_navigator_overrides(&moli_page_types::NavigatorOverrides {
                queries: moli_page_types::NavigatorQueryOverrides {
                    automation: enabled,
                    ..Default::default()
                },
                ..Default::default()
            });
            assert_eq!(
                vm.eval("navigator.webdriver").unwrap(),
                (baseline || enabled).to_string()
            );
        }
    }
}
