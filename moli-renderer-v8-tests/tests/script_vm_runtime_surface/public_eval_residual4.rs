use super::*;
use base64::Engine;
use moli_browser_profile::{DEFAULT_USER_AGENT, navigator_app_version};

const NATIVE_PROBE: &str = r#"(() => {
  const config = __CONFIG__;
  if (!document.documentElement) document.appendChild(document.createElement('html'));
  if (!document.body) document.documentElement.appendChild(document.createElement('body'));
  const frame = config.kind === 'child' ? document.createElement('iframe') : null;
  if (frame) document.body.appendChild(frame);
  const target = frame ? frame.contentWindow : window;
  const marker = new target.TypeError('native marker');
  target.__nativeMarker = marker;
  const trace = [];
  let reads = 0, called = null;
  const before = event => {
    trace.push('before');
    for (const [name, value] of Object.entries({message:'fake',filename:'fake.js',lineno:90,colno:91,error:42})) {
      Object.defineProperty(event, name, {configurable:true,get() {
        reads++;
        if (config.mode === 'throw') throw new Error('must not read ' + name);
        return value;
      }});
    }
  };
  const after = () => trace.push('after');
  const old = target.onerror;
  target.addEventListener('error', before);
  target.onerror = function(message,source,line,column,error) {
    trace.push('handler');
    called = {count:arguments.length,receiver:this===target,identity:error===marker,
      message:typeof message==='string' && message.includes('native marker'),
      locationTypes:[typeof source,typeof line,typeof column]};
    return true;
  };
  target.addEventListener('error', after);
  let returned = null, threw = null;
  try {
    const button = target.document.createElement('button');
    button.addEventListener('probe', new target.Function('throw globalThis.__nativeMarker'));
    returned = button.dispatchEvent(new target.Event('probe'));
  } catch (error) { threw = error.name; }
  finally {
    target.onerror = old;
    target.removeEventListener('error', before);
    target.removeEventListener('error', after);
    delete target.__nativeMarker;
    if (frame) frame.remove();
  }
  return {trace,called,reads,returned,threw};
})()"#;

fn decode_png_dimensions_from_data_url(data_url: &str) -> (u32, u32) {
    let encoded = data_url
        .strip_prefix("data:image/png;base64,")
        .expect("png data url prefix");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .expect("valid base64 png");
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let reader = decoder.read_info().expect("png header should decode");
    let info = reader.info();
    (info.width, info.height)
}

fn run_large_stack_dom_test<F>(thread_name: &'static str, test: F)
where
    F: FnOnce() + Send + 'static,
{
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .expect("large-stack DOM test thread should spawn")
        .join()
        .expect("large-stack DOM test thread should finish");
}

mod browser_api_misc_extracted_blob_file_reader {
    use super::*;

    #[test]
    fn zhihu_probe_navigator_profile_is_chromium_like() {
        let mut vm = new_storage_test_vm("https://example.com/");

        let result = vm
            .eval_json(
                r#"
                JSON.stringify({
                  userAgent: navigator.userAgent,
                  appVersion: navigator.appVersion,
                  appCodeName: navigator.appCodeName,
                  vendor: navigator.vendor,
                  vendorSub: navigator.vendorSub,
                  product: navigator.product,
                  productSub: navigator.productSub
                })
                "#,
            )
            .expect("navigator profile probe should evaluate");

        let expected = format!(
            r#"{{"userAgent":"{}","appVersion":"{}","appCodeName":"Mozilla","vendor":"Google Inc.","vendorSub":"","product":"Gecko","productSub":"20030107"}}"#,
            DEFAULT_USER_AGENT,
            navigator_app_version(DEFAULT_USER_AGENT)
        );
        assert_eq!(result, expected);

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_document_navigator {
    use super::*;

    #[test]
    fn navigator_runtime_data_slot_ignores_reflection_and_spoofing() {
        let mut vm = new_storage_test_vm("https://navigator-private-slots.test/");

        let result = vm
            .eval_json(
                r#"
                (() => {
                  const proto = Object.getPrototypeOf(navigator);
                  const ua = Object.getOwnPropertyDescriptor(proto, "userAgent");
                  const webdriver = Object.getOwnPropertyDescriptor(proto, "webdriver");
                  const languages = Object.getOwnPropertyDescriptor(proto, "languages");
                  const internalNamesBefore = Object.getOwnPropertyNames(navigator)
                    .filter(name => name.startsWith("__moliNavigator"))
                    .sort();
                  navigator.__moliNavigatorRuntimeData = {
                    userAgent: "spoofed",
                    webdriver: true,
                    languages: ["zz-ZZ"]
                  };
                  const fake = {
                    __moliNavigatorRuntimeData: {
                      userAgent: "fake",
                      webdriver: true,
                      languages: ["fake"]
                    }
                  };
                  const callGetter = getter => {
                    try {
                      return String(getter.call(fake));
                    } catch (error) {
                      return `throw:${error && error.name}`;
                    }
                  };
                  return JSON.stringify({
                    internalNamesBefore,
                    userAgent: navigator.userAgent,
                    webdriver: navigator.webdriver,
                    languages: Array.from(navigator.languages).join(","),
                    fakeUserAgent: callGetter(ua.get),
                    fakeWebdriver: callGetter(webdriver.get),
                    fakeLanguages: callGetter(languages.get)
                  });
                })()
                "#,
            )
            .expect("navigator private slot spoofing probe should evaluate");

        let expected = format!(
            r#"{{"internalNamesBefore":[],"userAgent":"{}","webdriver":false,"languages":"en-US,en","fakeUserAgent":"throw:TypeError","fakeWebdriver":"throw:TypeError","fakeLanguages":"throw:TypeError"}}"#,
            DEFAULT_USER_AGENT
        );
        assert_eq!(result, expected);

        vm.close().unwrap();
    }
}

mod browser_api_window_onerror {
    use super::*;

    #[test]
    fn child_window_onerror_preserves_native_exception_after_listener_shadows_attributes() {
        for mode in ["values", "throw"] {
            let mut vm = new_storage_test_vm("https://window-onerror-data.test/");
            let source = NATIVE_PROBE.replace(
                "__CONFIG__",
                &serde_json::json!({"kind":"child","mode":mode}).to_string(),
            );
            let value = vm
                .eval_json(&format!("JSON.stringify({source})"))
                .unwrap_or_else(|error| panic!("{mode}: {error:?}"));
            let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
            assert_eq!(
                actual,
                serde_json::json!({
                    "trace":["before","handler","after"],
                    "called":{"count":5,"receiver":true,"identity":true,"message":true,"locationTypes":["string","number","number"]},
                    "reads":0,"returned":true,"threw":null,
                }),
                "{mode}"
            );

            vm.close().unwrap();
        }
    }
}

mod canvas_webgl {
    use super::*;

    #[test]
    fn html_canvas_to_data_url_tracks_canvas_dimensions() {
        let mut vm = new_storage_test_vm("https://canvas-data-url-dimensions.test/");

        let result = vm
            .eval_json(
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

        vm.close().unwrap();
    }
}

mod dom_xhr_dom_detached_adoption {
    use super::*;

    #[test]
    fn detached_document_moves_deep_live_subtree_without_snapshot_recursion() {
        run_large_stack_dom_test("detached-adopt-depth", || {
            let mut vm = new_storage_test_vm("https://detached-adopt-depth.test/");

            let result = vm
                .eval_json(
                    r#"
    (() => {
      const detached = document.implementation.createDocument(null, 'container', null);
      const root = document.createElement('div');
      const nodes = [root];
      let cursor = root;
      for (let i = 0; i < 514; i++) {
        const child = document.createElement('div');
        cursor.appendChild(child);
        nodes.push(child);
        cursor = child;
      }
      try {
        const returned = detached.documentElement.appendChild(root);
        return [
          returned === root,
          detached.documentElement.childNodes.length === 1,
          nodes.length === 515,
          nodes.every((node, i) => node.ownerDocument === detached &&
            node.parentNode === (i ? nodes[i - 1] : detached.documentElement) &&
            node.firstChild === (nodes[i + 1] || null))
        ].join('|');
      } catch (error) {
        return `${error.name}:${detached.documentElement.childNodes.length}`;
      }
    })()
    "#,
                )
                .expect(
                    "deep native subtree adoption should preserve identity without a JS snapshot",
                );

            assert_eq!(result, "true|true|true|true");

            vm.close().unwrap();
        });
    }
}
