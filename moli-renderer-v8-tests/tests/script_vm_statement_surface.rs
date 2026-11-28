use moli_renderer_v8::test_support::ScriptVmFixture;

fn new_storage_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_empty_document_at(url).unwrap()
}

fn new_parsed_test_vm(url: &str, markup: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, markup).unwrap()
}

mod audio_value_owner_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn audio_value_owner_interface_exposure_interfaces_have_realm_local_constructors_and_exposure()
    {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["AudioListener", "AudioParamMap"];
      const parents = {"AudioListener": null, "AudioParamMap": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod bitmap_rendering_context_interface_interfaces {
    use super::*;

    #[test]
    fn bitmap_rendering_context_interface_interfaces_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["ImageBitmapRenderingContext"];
      const parents = {"ImageBitmapRenderingContext": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod browser_api_document_domain_setter {
    use super::*;

    #[test]
    fn document_domain_preserves_trailing_dots_in_url_hosts_and_assignments() {
        for (host, value, accepted, expected) in [
            (
                "www.example.test",
                "www.example.test.",
                false,
                "www.example.test",
            ),
            (
                "www.example.test.",
                "www.example.test",
                false,
                "www.example.test.",
            ),
            (
                "www.example.test.",
                "WWW.EXAMPLE.TEST.",
                true,
                "www.example.test.",
            ),
            ("www.example.test.", "example.test.", true, "example.test."),
            (
                "www.example.test.",
                "example.test",
                false,
                "www.example.test.",
            ),
            (
                "www.example.test.",
                "example.test%2e",
                true,
                "example.test.",
            ),
            (
                "www.example.test.",
                "example.test\u{3002}",
                true,
                "example.test.",
            ),
            ("www.example.test.", "test.", false, "www.example.test."),
            ("www.example.co.uk.", "co.uk.", false, "www.example.co.uk."),
            (
                "www.example.co.uk.",
                "example.co.uk.",
                true,
                "example.co.uk.",
            ),
            (
                "www.foo.kawasaki.jp.",
                "kawasaki.jp.",
                false,
                "www.foo.kawasaki.jp.",
            ),
            (
                "www.city.kawasaki.jp.",
                "city.kawasaki.jp.",
                true,
                "city.kawasaki.jp.",
            ),
        ] {
            let mut vm = new_storage_test_vm(&format!("https://{host}/page"));
            let value = serde_json::to_string(value).unwrap();
            let actual: serde_json::Value = serde_json::from_str(
                &vm.eval_json(&format!(
                    r#"(() => {{
                        const before = document.domain;
                        let outcome = "accepted";
                        try {{ document.domain = {value}; }}
                        catch (error) {{
                            outcome = `${{error.name}}:${{error.code}}:${{error instanceof DOMException}}`;
                        }}
                        return JSON.stringify([before, outcome, document.domain]);
                    }})()"#
                ))
                .unwrap(),
            )
            .unwrap();
            assert_eq!(
                actual,
                serde_json::json!([
                    host,
                    if accepted {
                        "accepted"
                    } else {
                        "SecurityError:18:true"
                    },
                    expected,
                ]),
                "{host} assigning {value}"
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_events_selection_storage_postmessage_selection_and_errors {
    use super::*;

    #[test]
    fn document_domain_setter_respects_the_original_hosts_public_suffix() {
        for (host, domain, allowed) in [
            ("www1.localhost", "localhost", false),
            ("localhost", "localhost", true),
            (
                "www1.web-platform.localhost",
                "web-platform.localhost",
                true,
            ),
            ("www.example.compute.amazonaws.com", "amazonaws.com", false),
            (
                "www.example.compute.amazonaws.com",
                "example.compute.amazonaws.com",
                false,
            ),
            ("test.amazonaws.com", "amazonaws.com", true),
            ("www.city.kawasaki.jp", "city.kawasaki.jp", true),
        ] {
            let mut vm = new_storage_test_vm(&format!("https://{host}/path"));
            let result = vm
                .eval_json(&format!(
                    r#"((value) => {{
                    const before = document.domain;
                    let outcome;
                    try {{ document.domain = value; outcome = "accepted"; }}
                    catch (error) {{
                        outcome = `${{error.name}}:${{error instanceof DOMException}}:${{error.code}}`;
                    }}
                    return JSON.stringify([before, outcome, document.domain]);
                }})({})"#,
                    serde_json::to_string(domain).unwrap(),
                ))
                .expect("document.domain boundary probe should evaluate");
            assert_eq!(
                result,
                serde_json::json!([
                    host,
                    if allowed {
                        "accepted"
                    } else {
                        "SecurityError:true:18"
                    },
                    if allowed { domain } else { host },
                ])
                .to_string(),
                "{host} -> {domain}"
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_fonts_matching {
    use super::*;

    #[test]
    fn font_query_generic_families_do_not_match_named_font_faces() {
        for generic in ["serif", "sans-serif", "monospace", "system-ui"] {
            let mut vm = new_storage_test_vm("https://font-matching.test/");
            vm.eval_json(&format!(r#"
                globalThis.face=new FontFace('{generic}','url(data:font/ttf;base64,AA==)');
                face.loaded.catch(()=>{{}});document.fonts.add(face);
                globalThis.results=[];
                document.fonts.load('16px {generic}','A').then(faces=>results.push(faces.length),error=>results.push(error.name));
            "#)).unwrap();
            assert_eq!(
                vm.eval_json(&format!("document.fonts.check('16px {generic}','A')"))
                    .unwrap(),
                "true",
                "{generic}"
            );
            assert_eq!(
                vm.eval_json("JSON.stringify(results)").unwrap(),
                "[0]",
                "{generic}"
            );
            assert_eq!(
                vm.eval_json("face.status").unwrap(),
                "unloaded",
                "{generic}"
            );
            vm.eval_json(&format!(r#"document.fonts.load('16px "{generic}"','A').then(faces=>results.push(faces.length),error=>results.push(error.name))"#)).unwrap();
            assert_eq!(
                vm.eval_json("JSON.stringify(results)").unwrap(),
                r#"[0,"NetworkError"]"#
            );
            assert_eq!(vm.eval_json("face.status").unwrap(), "error");

            vm.close().unwrap();
        }
    }

    #[test]
    fn font_query_matches_chromium_unicode_case_folding() {
        for (family, query, matches) in [
            ("Äpfel", "äpfel", true),
            ("Σπίτι", "σπίτι", true),
            ("ΟΣ", "ος", true),
            ("K", "k", true),
            ("ẞ", "ß", true),
            ("µ", "Μ", true),
            ("Straße", "STRASSE", false),
            ("Å", "A\u{030a}", false),
            ("İ", "i", false),
            ("İ", "i\u{0307}", false),
            ("𐐀", "𐐨", false),
        ] {
            let mut vm = new_storage_test_vm("https://unicode-font-family.test/");
            vm.eval_json(&format!(
                r#"
                globalThis.face=new FontFace('{family}','url(data:font/ttf;base64,AA==)');
                face.loaded.catch(()=>{{}});document.fonts.add(face);
                globalThis.result=[];
            "#
            ))
            .unwrap();
            let font = format!("16px \"{query}\"");
            assert_eq!(
                vm.eval_json(&format!("document.fonts.check('{font}','A')"))
                    .unwrap(),
                (!matches).to_string(),
                "{family} / {query}"
            );
            vm.eval_json(&format!("document.fonts.load('{font}','A').then(faces=>result.push(faces.length),error=>result.push(error.name))")).unwrap();
            assert_eq!(
                vm.eval_json("JSON.stringify(result)").unwrap(),
                if matches {
                    r#"["NetworkError"]"#
                } else {
                    "[0]"
                },
                "{family} / {query}"
            );
            assert_eq!(
                vm.eval_json("face.status").unwrap(),
                if matches { "error" } else { "unloaded" }
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_media {
    use super::*;

    #[test]
    fn media_play_returns_a_fulfilled_promise() {
        let mut vm = new_storage_test_vm("https://media-play-promise.test/");

        vm.eval_undefined(
            r#"
    (() => {
      const video = document.createElement("video");
      const events = [];
      video.addEventListener("play", () => events.push("play"));
      video.addEventListener("playing", () => events.push("playing"));
      const promise = video.play();
      globalThis.__mediaPlayPromiseProbe = {
        promiseTag: Object.prototype.toString.call(promise),
        paused: video.paused,
        events: events.join(","),
        outcome: "pending"
      };
      promise.then(value => {
        globalThis.__mediaPlayPromiseProbe.outcome = value === undefined
          ? "fulfilled:undefined"
          : "fulfilled:other";
      });
    })()
    "#,
        )
        .expect("media play promise probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__mediaPlayPromiseProbe)")
            .expect("media play promise probe should evaluate");

        assert_eq!(
            result,
            r#"{"promiseTag":"[object Promise]","paused":false,"events":"play,playing","outcome":"fulfilled:undefined"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn zhihu_probe_media_devices_surface_exposes_promise_methods() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
                (() => {
                  globalThis.__mediaDevicesProbe = "pending";
                  const devices = navigator.mediaDevices;
                  const proto = Object.getPrototypeOf(devices);
                  const fakeDevices = Object.create(MediaDevices.prototype);
                  const summarizeMethodDescriptor = name => {
                    const descriptor = Object.getOwnPropertyDescriptor(proto, name);
                    return [
                      !!descriptor,
                      typeof descriptor?.value,
                      descriptor?.value?.name,
                      descriptor?.value?.length,
                      descriptor?.enumerable,
                      descriptor?.writable,
                      descriptor?.configurable
                    ].join(":");
                  };
                  const methodOutcome = async (method, receiver, ...args) => {
                    let value;
                    try {
                      value = devices[method].call(receiver, ...args);
                    } catch (error) {
                      return `throw:${error && error.name}`;
                    }
                    const isPromise = value instanceof Promise;
                    try {
                      await value;
                      return `resolved:${isPromise}`;
                    } catch (error) {
                      return `rejected:${isPromise}:${error && error.name}`;
                    }
                  };
                  const enumeratePromise = devices.enumerateDevices();
                  const userMediaPromise = devices.getUserMedia({ audio: true }).catch(() => null);
                  return Promise.all([
                    methodOutcome("enumerateDevices", fakeDevices),
                    methodOutcome("getUserMedia", fakeDevices, { audio: true })
                  ]).then((fakeOutcomes) => {
                    globalThis.__mediaDevicesProbe = JSON.stringify({
                      ctorType: typeof MediaDevices,
                      ctorName: devices.constructor && devices.constructor.name,
                      tag: Object.prototype.toString.call(devices),
                      protoCtor: proto && proto.constructor && proto.constructor.name,
                      enumerateDevicesType: typeof devices.enumerateDevices,
                      enumerateDevicesName: devices.enumerateDevices && devices.enumerateDevices.name,
                      enumerateDevicesLength: devices.enumerateDevices && devices.enumerateDevices.length,
                      enumerateDevicesDescriptor: summarizeMethodDescriptor("enumerateDevices"),
                      enumerateDevicesPromiseTag: Object.prototype.toString.call(enumeratePromise),
                      enumerateDevicesThenType: typeof enumeratePromise.then,
                      getUserMediaType: typeof devices.getUserMedia,
                      getUserMediaName: devices.getUserMedia && devices.getUserMedia.name,
                      getUserMediaLength: devices.getUserMedia && devices.getUserMedia.length,
                      getUserMediaDescriptor: summarizeMethodDescriptor("getUserMedia"),
                      getUserMediaPromiseTag: Object.prototype.toString.call(userMediaPromise),
                      getUserMediaThenType: typeof userMediaPromise.then,
                      fakeOutcomes: fakeOutcomes.join("|")
                    });
                  });
                })()
                "#)
        .expect("mediaDevices probe should schedule");

        let result = vm
            .eval_json("String(globalThis.__mediaDevicesProbe)")
            .expect("mediaDevices probe should evaluate");

        assert_eq!(
            result,
            r#"{"ctorType":"function","ctorName":"MediaDevices","tag":"[object MediaDevices]","protoCtor":"MediaDevices","enumerateDevicesType":"function","enumerateDevicesName":"enumerateDevices","enumerateDevicesLength":0,"enumerateDevicesDescriptor":"true:function:enumerateDevices:0:true:true:true","enumerateDevicesPromiseTag":"[object Promise]","enumerateDevicesThenType":"function","getUserMediaType":"function","getUserMediaName":"getUserMedia","getUserMediaLength":1,"getUserMediaDescriptor":"true:function:getUserMedia:1:true:true:true","getUserMediaPromiseTag":"[object Promise]","getUserMediaThenType":"function","fakeOutcomes":"rejected:true:TypeError|rejected:true:TypeError"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn zhihu_probe_offline_audio_context_supports_fingerprintjs2_audio_flow() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            (() => {
              const Ctor = window.OfflineAudioContext || window.webkitOfflineAudioContext;
              if (!Ctor) {
                globalThis.__audioProbe = { available: false };
                return;
              }
              const ctx = new Ctor(1, 44100, 44100);
              const osc = ctx.createOscillator();
              osc.type = "triangle";
              osc.frequency.setValueAtTime(10000, ctx.currentTime);
              const comp = ctx.createDynamicsCompressor();
              for (const [name, value] of [["threshold", -50], ["knee", 40], ["ratio", 12], ["reduction", -20], ["attack", 0], ["release", 0.25]]) {
                if (comp[name] !== undefined && typeof comp[name].setValueAtTime === "function") {
                  comp[name].setValueAtTime(value, ctx.currentTime);
                }
              }
              osc.connect(comp);
              comp.connect(ctx.destination);
              osc.start(0);
              globalThis.__audioProbe = {
                available: true,
                offlineType: typeof window.OfflineAudioContext,
                webkitType: typeof window.webkitOfflineAudioContext,
                sharedCtor: window.OfflineAudioContext === window.webkitOfflineAudioContext,
                done: false,
                sum: null,
                promiseTag: null,
                ctxCtor: ctx.constructor && ctx.constructor.name,
                oscCtor: osc.constructor && osc.constructor.name,
                compCtor: comp.constructor && comp.constructor.name,
                destinationCtor: ctx.destination && ctx.destination.constructor && ctx.destination.constructor.name,
                reductionType: typeof comp.reduction,
                frequencyValue: osc.frequency && osc.frequency.value,
                thresholdValue: comp.threshold && comp.threshold.value,
                length: ctx.length,
                sampleRate: ctx.sampleRate,
                stateBefore: ctx.state,
              };
              ctx.oncomplete = (event) => {
                const data = event.renderedBuffer.getChannelData(0);
                globalThis.__audioProbe.done = true;
                globalThis.__audioProbe.sum = data.slice(4500, 5000).reduce((acc, value) => acc + Math.abs(value), 0);
                globalThis.__audioProbe.bufferCtor = event.renderedBuffer.constructor && event.renderedBuffer.constructor.name;
                globalThis.__audioProbe.stateAfter = ctx.state;
              };
              const rendering = ctx.startRendering();
              globalThis.__audioProbe.promiseTag = Object.prototype.toString.call(rendering);
            })()
            "#)
        .expect("offline audio probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__audioProbe)")
            .expect("offline audio probe should be readable");

        let value: serde_json::Value =
            serde_json::from_str(&result).expect("offline audio probe should return valid json");
        assert_eq!(value["available"], true);
        assert_eq!(value["offlineType"], "function");
        assert_eq!(value["webkitType"], "undefined");
        assert_eq!(value["sharedCtor"], false);
        assert_eq!(value["done"], true);
        assert_eq!(value["promiseTag"], "[object Promise]");
        assert_eq!(value["ctxCtor"], "OfflineAudioContext");
        assert_eq!(value["oscCtor"], "OscillatorNode");
        assert_eq!(value["compCtor"], "DynamicsCompressorNode");
        assert_eq!(value["destinationCtor"], "AudioDestinationNode");
        assert_eq!(value["bufferCtor"], "AudioBuffer");
        assert_eq!(value["reductionType"], "number");
        assert_eq!(value["length"], 44100);
        assert_eq!(value["sampleRate"], 44100.0);
        assert_eq!(value["stateBefore"], "suspended");
        assert_eq!(value["stateAfter"], "closed");
        let sum = value["sum"]
            .as_f64()
            .expect("offline audio sum should be numeric");
        assert!(
            (sum - 124.04347527516074).abs() < 0.001,
            "unexpected offline audio fingerprint sum: {sum}"
        );

        vm.close().unwrap();
    }

    #[test]
    fn offline_audio_context_without_connected_sources_renders_silence() {
        let mut vm = new_storage_test_vm("https://short-audio-fingerprint.test/");

        vm.eval_undefined(
            r#"
            globalThis.__shortAudioProbe = { done: false };
            const ctx = new OfflineAudioContext(1, 500, 44100);
            ctx.oncomplete = event => {
              const data = event.renderedBuffer.getChannelData(0);
              const nonzero = Array.from(data).filter(value => value !== 0);
              globalThis.__shortAudioProbe = {
                done: true,
                length: data.length,
                nonzero: nonzero.length,
                sum: nonzero.reduce((acc, value) => acc + Math.abs(value), 0)
              };
            };
            ctx.startRendering();
            "#,
        )
        .expect("short offline audio probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__shortAudioProbe)")
            .expect("short offline audio probe should be readable");
        let value: serde_json::Value = serde_json::from_str(&result)
            .expect("short offline audio probe should return valid json");
        assert_eq!(value["done"], true);
        assert_eq!(value["length"], 500);
        assert_eq!(value["nonzero"], 0, "an empty graph must render silence");
        assert_eq!(value["sum"], 0);

        vm.close().unwrap();
    }

    #[test]
    fn offline_audio_context_updates_compressor_reduction_on_complete() {
        let mut vm = new_storage_test_vm("https://compressor-reduction.test/");

        vm.eval_undefined(
            r#"
            const ctx = new OfflineAudioContext(1, 500, 44100);
            const osc = ctx.createOscillator();
            const comp = ctx.createDynamicsCompressor();
            osc.connect(comp);
            comp.connect(ctx.destination);
            osc.start(0);
            globalThis.__compressorReductionProbe = {
              before: comp.reduction,
              afterStart: null,
              oncomplete: null,
              afterPromise: null
            };
            ctx.oncomplete = () => {
              globalThis.__compressorReductionProbe.oncomplete = comp.reduction;
            };
            const rendering = ctx.startRendering();
            globalThis.__compressorReductionProbe.afterStart = comp.reduction;
            rendering.then(() => {
              globalThis.__compressorReductionProbe.afterPromise = comp.reduction;
            });
            "#,
        )
        .expect("compressor reduction timing probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__compressorReductionProbe)")
            .expect("compressor reduction timing probe should be readable");
        let value: serde_json::Value = serde_json::from_str(&result)
            .expect("compressor reduction probe should return valid json");
        assert_eq!(value["before"], 0);
        assert_eq!(value["afterStart"], 0);
        assert!(
            value["oncomplete"].as_f64().unwrap_or_default() < 0.0,
            "compressor reduction should update before oncomplete: {result}"
        );
        assert!(
            value["afterPromise"].as_f64().unwrap_or_default() < 0.0,
            "compressor reduction should stay updated after rendering promise settles: {result}"
        );

        vm.close().unwrap();
    }

    #[test]
    fn zhihu_probe_offline_audio_oncomplete_runs_after_start_rendering_returns() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            globalThis.__audioPhases = [];
            const Ctor = window.OfflineAudioContext || window.webkitOfflineAudioContext;
            const ctx = new Ctor(1, 44100, 44100);
            const osc = ctx.createOscillator();
            const comp = ctx.createDynamicsCompressor();
            osc.connect(comp);
            comp.connect(ctx.destination);
            ctx.startRendering();
            globalThis.__audioPhases.push("after-start");
            ctx.oncomplete = () => globalThis.__audioPhases.push("complete");
            globalThis.__audioPhases.push("after-handler");
            "#,
        )
        .expect("offline audio async ordering probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__audioPhases)")
            .expect("offline audio phases should be readable");
        assert_eq!(result, r#"["after-start","after-handler","complete"]"#);

        vm.close().unwrap();
    }

    #[test]
    fn web_audio_declared_objects_keep_brands_and_hidden_properties() {
        let mut vm = new_storage_test_vm("https://audio-declared-objects.test/");

        vm.eval_undefined(
            r#"
    (() => {
      const ctx = new OfflineAudioContext(1, 32, 8000);
      const osc = ctx.createOscillator();
      const comp = ctx.createDynamicsCompressor();
      globalThis.__webAudioDeclaredProbe = { completion: null };
      ctx.oncomplete = event => {
        globalThis.__webAudioDeclaredProbe.completion = {
          tag: Object.prototype.toString.call(event),
          ctor: event.constructor && event.constructor.name,
          type: event.type,
          renderedBufferTag: Object.prototype.toString.call(event.renderedBuffer),
          renderedBufferCtor: event.renderedBuffer.constructor && event.renderedBuffer.constructor.name,
          renderedBufferLength: event.renderedBuffer.length,
          renderedBufferSampleRate: event.renderedBuffer.sampleRate,
          renderedBufferDuration: event.renderedBuffer.duration,
          renderedBufferEnumerable: Object.prototype.propertyIsEnumerable.call(event, "renderedBuffer"),
          targetIsContext: event.target === ctx,
          currentTargetIsContext: event.currentTarget === ctx
        };
      };
      const rendering = ctx.startRendering();
      osc.frequency.setValueAtTime(123, 0);
      Object.assign(globalThis.__webAudioDeclaredProbe, {
        ctxTag: Object.prototype.toString.call(ctx),
        ctxCtor: ctx.constructor && ctx.constructor.name,
        ctxLength: ctx.length,
        ctxSampleRate: ctx.sampleRate,
        ctxState: ctx.state,
        lengthEnumerable: Object.prototype.propertyIsEnumerable.call(ctx, "length"),
        destinationTag: Object.prototype.toString.call(ctx.destination),
        destinationCtor: ctx.destination.constructor && ctx.destination.constructor.name,
        destinationKeys: Object.keys(ctx.destination).join(","),
        oscTag: Object.prototype.toString.call(osc),
        oscCtor: osc.constructor && osc.constructor.name,
        oscKeys: Object.keys(osc).join(","),
        oscType: osc.type,
        frequencyTag: Object.prototype.toString.call(osc.frequency),
        frequencyCtor: osc.frequency.constructor && osc.frequency.constructor.name,
        frequencyValue: osc.frequency.value,
        frequencyEnumerable: Object.prototype.propertyIsEnumerable.call(osc, "frequency"),
        setValueAtTimeType: typeof osc.frequency.setValueAtTime,
        compTag: Object.prototype.toString.call(comp),
        compCtor: comp.constructor && comp.constructor.name,
        compKeys: Object.keys(comp).join(","),
        thresholdTag: Object.prototype.toString.call(comp.threshold),
        reduction: comp.reduction,
        reductionOwn: Object.prototype.hasOwnProperty.call(comp, "reduction"),
        promiseTag: Object.prototype.toString.call(rendering)
      });
    })()
    "#)
        .expect("web audio declared object probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__webAudioDeclaredProbe)")
            .expect("web audio declared object probe should evaluate");

        assert_eq!(
            result,
            r#"{"completion":{"tag":"[object OfflineAudioCompletionEvent]","ctor":"OfflineAudioCompletionEvent","type":"complete","renderedBufferTag":"[object AudioBuffer]","renderedBufferCtor":"AudioBuffer","renderedBufferLength":32,"renderedBufferSampleRate":8000,"renderedBufferDuration":0.004,"renderedBufferEnumerable":false,"targetIsContext":true,"currentTargetIsContext":true},"ctxTag":"[object OfflineAudioContext]","ctxCtor":"OfflineAudioContext","ctxLength":32,"ctxSampleRate":8000,"ctxState":"closed","lengthEnumerable":false,"destinationTag":"[object AudioDestinationNode]","destinationCtor":"AudioDestinationNode","destinationKeys":"","oscTag":"[object OscillatorNode]","oscCtor":"OscillatorNode","oscKeys":"","oscType":"sine","frequencyTag":"[object AudioParam]","frequencyCtor":"AudioParam","frequencyValue":123,"frequencyEnumerable":false,"setValueAtTimeType":"function","compTag":"[object DynamicsCompressorNode]","compCtor":"DynamicsCompressorNode","compKeys":"","thresholdTag":"[object AudioParam]","reduction":0,"reductionOwn":false,"promiseTag":"[object Promise]"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn web_audio_private_backing_slots_ignore_public_spoofing() {
        let mut vm = new_storage_test_vm("https://audio-private-backing-slots.test/");

        vm.eval_undefined(
            r#"
    (() => {
      const internalNames = object => Object.getOwnPropertyNames(object)
        .filter(name => name.startsWith("__moliOfflineAudio") || name === "__moliDynamicsCompressorReduction")
        .sort()
        .join(",");
      const ctx = new OfflineAudioContext(1, 32, 8000);
      const comp = ctx.createDynamicsCompressor();
      const ctxOwnInternalBefore = internalNames(ctx);
      const compOwnInternalBefore = internalNames(comp);
      ctx.__moliOfflineAudioLength = 999;
      ctx.__moliOfflineAudioSampleRate = 123;
      ctx.__moliOfflineAudioChannelCount = 7;
      ctx.__moliOfflineAudioCompressors = [];
      Object.prototype.__moliOfflineAudioCompleteContext = { spoof: "prototype-context" };
      Object.prototype.__moliOfflineAudioCompleteBuffer = { spoof: "prototype-buffer" };
      ctx.__moliOfflineAudioCompleteContext = { spoof: "context" };
      ctx.__moliOfflineAudioCompleteBuffer = { spoof: "buffer" };
      comp.__moliDynamicsCompressorReduction = 99;
      globalThis.__webAudioPrivateProbe = {
        ctxOwnInternalBefore,
        compOwnInternalBefore,
        ctxOwnInternalAfterSpoof: internalNames(ctx),
        reductionBefore: comp.reduction,
        complete: null
      };
      ctx.oncomplete = event => {
        const buffer = event.renderedBuffer;
        const bufferOwnInternalBefore = internalNames(buffer);
        buffer.__moliOfflineAudioBuffer = { length: 1, 0: 999 };
        const data = buffer.getChannelData(0);
        globalThis.__webAudioPrivateProbe.complete = {
          bufferOwnInternalBefore,
          bufferOwnInternalAfterSpoof: internalNames(buffer),
          targetStable: event.target === ctx,
          currentTargetStable: event.currentTarget === ctx,
          renderedBufferStable: buffer instanceof AudioBuffer,
          bufferLength: buffer.length,
          bufferSampleRate: buffer.sampleRate,
          dataTag: Object.prototype.toString.call(data),
          dataLength: data.length,
          reductionAfter: comp.reduction
        };
      };
      ctx.startRendering();
    })()
    "#)
        .expect("web audio private backing slot probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__webAudioPrivateProbe)")
            .expect("web audio private backing slot probe should evaluate");

        assert_eq!(
            result,
            r#"{"ctxOwnInternalBefore":"","compOwnInternalBefore":"","ctxOwnInternalAfterSpoof":"__moliOfflineAudioChannelCount,__moliOfflineAudioCompleteBuffer,__moliOfflineAudioCompleteContext,__moliOfflineAudioCompressors,__moliOfflineAudioLength,__moliOfflineAudioSampleRate","reductionBefore":0,"complete":{"bufferOwnInternalBefore":"","bufferOwnInternalAfterSpoof":"__moliOfflineAudioBuffer","targetStable":true,"currentTargetStable":true,"renderedBufferStable":true,"bufferLength":32,"bufferSampleRate":8000,"dataTag":"[object Float32Array]","dataLength":32,"reductionAfter":0}}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn web_audio_internal_maps_and_errors_ignore_public_primordial_overrides() {
        let mut vm = new_storage_test_vm("https://audio-primordial-overrides.test/");

        vm.eval_undefined(
            r#"
    (() => {
      const IntrinsicMap = Map;
      const IntrinsicError = Error;
      const IntrinsicTypeError = TypeError;
      globalThis.Map = function() {
        throw new IntrinsicError("WebAudio must not construct the public Map");
      };
      globalThis.Error = function() {
        throw new IntrinsicError("WebAudio must not construct the public Error");
      };
      globalThis.TypeError = function() {
        throw new IntrinsicError("WebAudio must not construct the public TypeError");
      };

      const context = new AudioContext();
      const rejected = context.audioWorklet.addModule.call({}, "data:text/javascript,");
      const closed = context.close();
      globalThis.__webAudioPrimordialProbe = {
        contextTag: Object.prototype.toString.call(context),
        closedTag: Object.prototype.toString.call(closed),
        closedState: context.state,
        rejection: "pending"
      };
      rejected.catch(error => {
        globalThis.__webAudioPrimordialProbe.rejection =
          `${error.name}:${error instanceof IntrinsicTypeError}`;
      });

      globalThis.Map = IntrinsicMap;
      globalThis.Error = IntrinsicError;
      globalThis.TypeError = IntrinsicTypeError;
    })()
    "#,
        )
        .expect("WebAudio primordial override probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__webAudioPrimordialProbe)")
            .expect("WebAudio primordial override probe should evaluate");
        assert_eq!(
            result,
            r#"{"contextTag":"[object AudioContext]","closedTag":"[object Promise]","closedState":"closed","rejection":"TypeError:true"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn audio_worklet_context_store_ignores_reflection_and_spoofing() {
        let mut vm = new_storage_test_vm("https://audio-worklet-private-context.test/");

        vm.eval_undefined(
            r#"
    (() => {
      const context = new AudioContext();
      const worklet = context.audioWorklet;
      const internal = "__moliContext";
      const internalNames = object => Object.getOwnPropertyNames(object)
        .filter(name => name === internal)
        .join(",");
      const initialNames = internalNames(worklet);
      Object.getPrototypeOf(worklet)[internal] = { spoof: "prototype" };
      worklet[internal] = { spoof: "own" };
      const fake = Object.create(worklet);
      const fakeResult = worklet.addModule.call(fake, "data:text/javascript,");
      globalThis.__audioWorkletContextProbe = {
        initialNames,
        spoofedNames: internalNames(worklet),
        publicSpoof: worklet[internal] && worklet[internal].spoof,
        fakePromiseTag: Object.prototype.toString.call(fakeResult),
        fakeOutcome: "pending"
      };
      fakeResult.then(
        () => { globalThis.__audioWorkletContextProbe.fakeOutcome = "resolved"; },
        error => { globalThis.__audioWorkletContextProbe.fakeOutcome = error && error.name; }
      );
    })()
    "#,
        )
        .expect("audio worklet private context probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__audioWorkletContextProbe)")
            .expect("audio worklet private context probe should evaluate");

        assert_eq!(
            result,
            r#"{"initialNames":"","spoofedNames":"__moliContext","publicSpoof":"own","fakePromiseTag":"[object Promise]","fakeOutcome":"TypeError"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn web_audio_numeric_entrypoints_parse_webidl_arguments() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            (() => {
              const results = {};
              function record(name, callback) {
                try {
                  callback();
                  results[name] = "no throw";
                } catch (error) {
                  results[name] = error && error.name;
                }
              }

              record("ctorMissing", () => new OfflineAudioContext(1, 16));
              record("ctorSymbol", () => new OfflineAudioContext(Symbol("channels"), 16, 44100));

              const ctx = new OfflineAudioContext("1.9", "16.9", "44100");
              results.length = ctx.length;
              results.sampleRate = ctx.sampleRate;

              const osc = ctx.createOscillator();
              record("setMissingTime", () => osc.frequency.setValueAtTime(1));
              record("setSymbol", () => osc.frequency.setValueAtTime(Symbol("value"), 0));
              osc.frequency.setValueAtTime("123.5", ctx.currentTime);
              results.frequency = osc.frequency.value;

              ctx.oncomplete = (event) => {
                const buffer = event.renderedBuffer;
                record("channelMissing", () => buffer.getChannelData());
                record("channelSymbol", () => buffer.getChannelData(Symbol("channel")));
                record("channelRange", () => buffer.getChannelData(1));
                results.channel0 = Object.prototype.toString.call(buffer.getChannelData("0.9"));
              };
              ctx.startRendering();
              globalThis.__audioWebIdlProbe = results;
            })()
            "#,
        )
        .expect("audio WebIDL argument probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__audioWebIdlProbe)")
            .expect("audio WebIDL argument probe should be readable");

        assert_eq!(
            result,
            r#"{"ctorMissing":"TypeError","ctorSymbol":"TypeError","length":16,"sampleRate":44100,"setMissingTime":"TypeError","setSymbol":"TypeError","frequency":123.5,"channelMissing":"TypeError","channelSymbol":"TypeError","channelRange":"IndexSizeError","channel0":"[object Float32Array]"}"#
        );

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_animations {
    use super::*;

    #[test]
    fn css_animation_interfaces_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["CSSAnimation", "CSSTransition"];
      const parents = {"CSSAnimation": "Animation", "CSSTransition": "Animation"};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod browser_api_misc_extracted_css_surface {
    use super::*;

    #[test]
    fn dom_quad_factories_and_default_to_json_use_the_function_realm() {
        let mut vm = new_storage_test_vm("https://domquad-function-realm.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "domquad-function-realm";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("DOMQuad factory child frame should be created");
        vm.materialize_single_child_default_realm("DOMQuad factory child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const other = document.getElementById("domquad-function-realm").contentWindow;
      const quad = other.DOMQuad.fromRect({x: 1, y: 2, width: 3, height: 4});
      const source = new DOMQuad({x: 7, y: 8});
      const json = other.DOMQuad.prototype.toJSON.call(source);
      return [
        quad instanceof other.DOMQuad,
        quad instanceof DOMQuad,
        quad.p1 instanceof other.DOMPoint,
        quad.p1 instanceof DOMPoint,
        quad.getBounds() instanceof other.DOMRect,
        quad.getBounds() instanceof DOMRect,
        Object.getPrototypeOf(json) === other.Object.prototype,
        json.p1 === source.p1,
        json.p1 instanceof DOMPoint,
        json.p1 instanceof other.DOMPoint
      ].join("|");
    })()
    "#,
            )
            .expect("DOMQuad function realm probe should evaluate");

        assert_eq!(
            result,
            "true|false|true|false|true|false|true|true|true|false"
        );

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_document_navigator {
    use super::*;

    #[test]
    fn dom_point_readonly_from_point_uses_dictionary_conversion_and_function_realm() {
        let mut vm = new_storage_test_vm("https://dompoint-readonly-from-point.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "dompoint-from-point-realm";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("DOMPointReadOnly factory child frame should be created");
        vm.materialize_single_child_default_realm("DOMPointReadOnly factory child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const other = document.getElementById("dompoint-from-point-realm").contentWindow;
      const point = other.DOMPointReadOnly.fromPoint({x: "1", z: 3, w: 4});
      const empty = other.DOMPointReadOnly.fromPoint(null);
      return [
        other.DOMPointReadOnly.fromPoint.length,
        point instanceof other.DOMPointReadOnly,
        point instanceof other.DOMPoint,
        point instanceof DOMPointReadOnly,
        [point.x, point.y, point.z, point.w].join(","),
        [empty.x, empty.y, empty.z, empty.w].join(",")
      ].join("|");
    })()
    "#,
            )
            .expect("DOMPointReadOnly.fromPoint should evaluate");

        assert_eq!(result, "0|true|false|false|1,0,3,4|0,0,0,1");

        vm.close().unwrap();
    }

    #[test]
    fn dom_point_matrix_transform_validates_matrix_init_and_returns_in_the_function_realm() {
        let mut vm = new_storage_test_vm("https://dompoint-matrix-transform.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "dompoint-matrix-transform-realm";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("DOMPoint matrixTransform child frame should be created");
        vm.materialize_single_child_default_realm("DOMPoint matrixTransform child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const other = document.getElementById("dompoint-matrix-transform-realm").contentWindow;
      const source = new DOMPointReadOnly(5, 4, 3, 2);
      const transformed = other.DOMPointReadOnly.prototype.matrixTransform.call(source, {
        a: 2, m11: 2, d: 3, e: 10, f: 20, m33: 4, m44: 5
      });
      const outcome = init => {
        try {
          source.matrixTransform(init);
          return "no throw";
        } catch (error) {
          return error.name;
        }
      };
      return [
        other.DOMPointReadOnly.prototype.matrixTransform.length,
        transformed instanceof other.DOMPoint,
        transformed instanceof DOMPoint,
        [transformed.x, transformed.y, transformed.z, transformed.w].join(","),
        outcome({a: 1, m11: 2}),
        outcome({is2D: true, m33: 1.0000001}),
        outcome({a: NaN, m11: NaN}),
        outcome({a: 0, m11: -0})
      ].join("|");
    })()
    "#,
            )
            .expect("DOMPoint matrixTransform should evaluate");

        assert_eq!(
            result,
            "0|true|false|30,52,12,10|TypeError|TypeError|no throw|no throw"
        );

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_fonts {
    use super::*;

    #[test]
    fn stylesheet_font_faces_use_intrinsics_after_public_constructor_replacement() {
        for materialize_first in [false, true] {
            for replacement in [
                "{ configurable: true, get() { calls++; throw new Error('public getter'); } }",
                "{ configurable: true, value: function() { calls++; throw new Error('public constructor'); } }",
            ] {
                let mut vm = new_storage_test_vm("https://font-face-intrinsic.test/");
                let result = vm.eval_json(&format!(r#"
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

                vm.close().unwrap();
            }
        }
    }
}

mod browser_api_misc_extracted_window_surface {
    use super::*;

    #[test]
    fn assigning_window_does_not_replace_legacy_unforgeable_window_alias() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            window = { hacked: true };
            "#,
        )
        .expect("assigning window should not throw");

        let result = vm
            .eval_json(
                r##"
                [
                    window === globalThis,
                    typeof window.addEventListener,
                    typeof window.removeEventListener,
                    window.hacked === true
                ].join("|")
                "##,
            )
            .expect("window alias probe should evaluate");

        assert_eq!(result, "true|function|function|false");

        vm.close().unwrap();
    }

    #[test]
    fn assigning_replaceable_window_aliases_shadows_self_parent_and_frames_only() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            self = { hacked: true };
            parent = { hacked: true };
            frames = { hacked: true };
            "#,
        )
        .expect("assigning replaceable aliases should not throw");

        let result = vm
            .eval_json(
                r#"
                [
                    self === globalThis,
                    parent === globalThis,
                    frames === globalThis,
                    self.hacked === true,
                    parent.hacked === true,
                    frames.hacked === true,
                    Object.getOwnPropertyDescriptor(globalThis, "self")?.configurable === true,
                    Object.getOwnPropertyDescriptor(globalThis, "parent")?.configurable === true,
                    Object.getOwnPropertyDescriptor(globalThis, "frames")?.configurable === true
                ].join("|")
                "#,
            )
            .expect("replaceable alias reassignment probe should evaluate");

        assert_eq!(result, "false|false|false|true|true|true|true|true|true");

        vm.close().unwrap();
    }

    #[test]
    fn window_is_secure_context_reflects_document_trustworthiness() {
        for (url, expected) in [
            ("http://insecure-context.test/", "boolean|false"),
            ("https://secure-context.test/", "boolean|true"),
            ("http://localhost/", "boolean|true"),
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(
                vm.eval_json("`${typeof isSecureContext}|${isSecureContext}`")
                    .expect("isSecureContext probe should evaluate"),
                expected,
                "unexpected secure-context signal for {url}"
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_navigation_navigate_event {
    use super::*;

    #[test]
    fn navigation_handlers_use_webidl_callback_realms_proxies_and_promise_errors() {
        let mut vm = new_storage_test_vm("https://example.com/base");
        vm.eval_json(
            r#"
            (() => {
              const root =
                document.documentElement ||
                document.appendChild(document.createElement("html"));
              const body =
                document.body ||
                root.appendChild(document.createElement("body"));
              const frame = document.createElement("iframe");
              frame.id = "navigation-callback-frame";
              body.appendChild(frame);
              return "created";
            })()
            "#,
        )
        .expect("Navigation callback child Realm should be created");
        vm.materialize_single_child_default_realm(
            "Navigation callback child Realm should materialize",
        )
        .unwrap();

        let during_navigation = vm
            .eval_json(
                r##"
                (() => {
                  const frame = document.getElementById("navigation-callback-frame");
                  const child = frame.contentWindow;
                  globalThis.__lmNavigationCallbackFrame = frame;
                  globalThis.__lmNavigationCallbackFacts = [];
                  globalThis.__lmNavigationCallbackProxyCalls = [];
                  globalThis.__lmNavigationCallbackError = null;

                  const added = child.Function(`
                    return new Proxy(
                      function() {
                        "use strict";
                        parent.__lmNavigationCallbackFacts.push({
                          name: "added",
                          callbackRealm:
                            globalThis === parent.__lmNavigationCallbackFrame.contentWindow,
                          receiver: this === parent.__lmNavigationCallbackEvent,
                          argumentCount: arguments.length
                        });
                      },
                      {
                        apply(target, receiver, args) {
                          parent.__lmNavigationCallbackProxyCalls.push("added");
                          return Reflect.apply(target, receiver, args);
                        }
                      }
                    );
                  `)();
                  const precommit = child.Function("added", `
                    return new Proxy(
                      function(controller) {
                        "use strict";
                        parent.__lmNavigationCallbackFacts.push({
                          name: "precommit",
                          callbackRealm:
                            globalThis === parent.__lmNavigationCallbackFrame.contentWindow,
                          receiver: this === parent.__lmNavigationCallbackEvent,
                          argumentCount: arguments.length
                        });
                        controller.addHandler(added);
                      },
                      {
                        apply(target, receiver, args) {
                          parent.__lmNavigationCallbackProxyCalls.push("precommit");
                          return Reflect.apply(target, receiver, args);
                        }
                      }
                    );
                  `)(added);
                  const handler = child.Function(`
                    return new Proxy(
                      function() {
                        "use strict";
                        parent.__lmNavigationCallbackFacts.push({
                          name: "handler",
                          callbackRealm:
                            globalThis === parent.__lmNavigationCallbackFrame.contentWindow,
                          receiver: this === parent.__lmNavigationCallbackEvent,
                          argumentCount: arguments.length
                        });
                        throw new Error("navigation-callback-realm-error");
                      },
                      {
                        apply(target, receiver, args) {
                          parent.__lmNavigationCallbackProxyCalls.push("handler");
                          return Reflect.apply(target, receiver, args);
                        }
                      }
                    );
                  `)();

                  navigation.onnavigate = event => {
                    globalThis.__lmNavigationCallbackEvent = event;
                    event.intercept({
                      precommitHandler: precommit,
                      handler
                    });
                  };
                  navigation.navigate("#callback-realm").finished.catch(error => {
                    globalThis.__lmNavigationCallbackError = {
                      callbackRealm:
                        error instanceof child.Error && !(error instanceof Error),
                      message: error.message
                    };
                  });
                  return JSON.stringify({
                    facts: __lmNavigationCallbackFacts,
                    proxyCalls: __lmNavigationCallbackProxyCalls,
                    error: __lmNavigationCallbackError
                  });
                })()
                "##,
            )
            .expect("Navigation callback-function semantics should queue");

        assert_eq!(
            during_navigation,
            r#"{"facts":[{"name":"precommit","callbackRealm":true,"receiver":true,"argumentCount":1}],"proxyCalls":["precommit"],"error":null}"#
        );
        assert_eq!(
            vm.eval_json(
                r#"JSON.stringify({
                  facts: __lmNavigationCallbackFacts,
                  proxyCalls: __lmNavigationCallbackProxyCalls,
                  error: __lmNavigationCallbackError
                })"#
            )
            .expect("Navigation callback-function Promise rejection should settle"),
            r#"{"facts":[{"name":"precommit","callbackRealm":true,"receiver":true,"argumentCount":1},{"name":"handler","callbackRealm":true,"receiver":true,"argumentCount":0},{"name":"added","callbackRealm":true,"receiver":true,"argumentCount":0}],"proxyCalls":["precommit","handler","added"],"error":{"callbackRealm":true,"message":"navigation-callback-realm-error"}}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn navigation_handlers_skip_a_retired_callback_window_without_aborting_navigation() {
        let mut vm = new_storage_test_vm("https://example.com/base");
        vm.eval_json(
            r#"
            (() => {
              const root =
                document.documentElement ||
                document.appendChild(document.createElement("html"));
              const body =
                document.body ||
                root.appendChild(document.createElement("body"));
              const frame = document.createElement("iframe");
              frame.id = "retired-navigation-callback-frame";
              body.appendChild(frame);
              return "created";
            })()
            "#,
        )
        .expect("retired Navigation callback child Realm should be created");
        vm.materialize_single_child_default_realm(
            "retired Navigation callback child Realm should materialize",
        )
        .unwrap();

        let during_navigation = vm
            .eval_json(
                r##"
                (() => {
                  const frame = document.getElementById("retired-navigation-callback-frame");
                  const child = frame.contentWindow;
                  globalThis.__lmRetiredNavigationCallbackRuns = [];
                  globalThis.__lmRetiredNavigationSettlements = [];
                  const precommit = child.Function(
                    `parent.__lmRetiredNavigationCallbackRuns.push("precommit");`
                  );
                  const handler = child.Function(
                    `parent.__lmRetiredNavigationCallbackRuns.push("handler");`
                  );
                  navigation.addEventListener("navigate", event => {
                    event.intercept({ precommitHandler: precommit, handler });
                  }, { once: true });
                  navigation.addEventListener("navigate", () => {
                    frame.remove();
                  }, { once: true });
                  const result = navigation.navigate("#retired-callback-realm");
                  result.committed.then(
                    () => __lmRetiredNavigationSettlements.push("committed"),
                    error => __lmRetiredNavigationSettlements.push(`committed:${error.name}`)
                  );
                  result.finished.then(
                    () => __lmRetiredNavigationSettlements.push("finished"),
                    error => __lmRetiredNavigationSettlements.push(`finished:${error.name}`)
                  );
                  return JSON.stringify({
                    runs: __lmRetiredNavigationCallbackRuns,
                    settlements: __lmRetiredNavigationSettlements
                  });
                })()
                "##,
            )
            .expect("retired Navigation callbacks should queue");

        assert_eq!(during_navigation, r#"{"runs":[],"settlements":[]}"#);
        assert_eq!(
            vm.eval_json(
                "JSON.stringify({ runs: __lmRetiredNavigationCallbackRuns, settlements: __lmRetiredNavigationSettlements })"
            )
            .expect("retired Navigation callbacks should settle without running"),
            r#"{"runs":[],"settlements":["committed","finished"]}"#
        );

        vm.close().unwrap();
    }
}

mod browser_api_opaque_document_cookie {
    use super::*;

    #[test]
    fn cookie_averse_documents_do_not_throw_for_an_opaque_origin() {
        for url in ["about:blank", "data:text/html,opaque"] {
            let mut vm = new_storage_test_vm(url);
            let result = vm
                .eval_json(
                    r#"JSON.stringify((() => {
                const detached = new DOMParser().parseFromString('<p>Detached</p>', 'text/html');
                const snapshot = document => {
                    let converted = 0;
                    document.cookie = {toString() { ++converted; return 'averse_cookie_probe=1'; }};
                    return {value:document.cookie, converted};
                };
                return [snapshot(document), snapshot(detached)];
            })())"#,
                )
                .unwrap();
            assert_eq!(
                result,
                r#"[{"value":"","converted":1},{"value":"","converted":1}]"#
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_web_audio {
    use super::*;

    #[test]
    fn offline_audio_silence_depends_on_reachable_started_sources() {
        let mut vm = new_storage_test_vm("https://audio-graph-silence.test/");
        vm.eval_undefined(r#"
    globalThis.__audioSilenceResults = [];
    for (const mode of ['empty', 'unconnected', 'not-started', 'future', 'disconnected-source', 'disconnected-sink', 'cycle', 'connected', 'duplicate', 'selected-disconnect']) {
      const ctx = new OfflineAudioContext(1, 100, 44100);
      const osc = ctx.createOscillator(), comp = ctx.createDynamicsCompressor();
      if (mode !== 'empty' && mode !== 'unconnected') {
        osc.connect(comp);
        comp.connect(ctx.destination);
      }
      if (mode !== 'empty' && mode !== 'not-started') osc.start(mode === 'future' ? 1 : 0);
      if (mode === 'disconnected-source') osc.disconnect();
      if (mode === 'disconnected-sink') comp.disconnect(ctx.destination);
      if (mode === 'cycle') { osc.disconnect(); const a = ctx.createAnalyser(); comp.connect(a); a.connect(comp); }
      if (mode === 'duplicate') { osc.connect(comp); osc.connect(comp); }
      if (mode === 'selected-disconnect') { const a = ctx.createAnalyser(); osc.connect(a); osc.disconnect(a); }
      ctx.startRendering().then(buffer => {
        __audioSilenceResults.push([mode, buffer.getChannelData(0).some(x => x !== 0), comp.reduction < 0]);
      });
    }
    "#).expect("offline graph scenarios should render without hanging on a cycle");
        let result = vm
            .eval_json("JSON.stringify(__audioSilenceResults)")
            .unwrap();
        assert_eq!(
            result,
            r#"[["empty",false,false],["unconnected",false,false],["not-started",false,false],["future",false,false],["disconnected-source",false,false],["disconnected-sink",false,false],["cycle",false,false],["connected",true,true],["duplicate",true,true],["selected-disconnect",true,true]]"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn offline_analyser_starts_silent_and_retains_the_rendered_input_snapshot() {
        let mut vm = new_storage_test_vm("https://audio-analyser-silence.test/");
        vm.eval_undefined(r#"
    const ctx = new OfflineAudioContext(1, 5000, 44100);
    const osc = ctx.createOscillator(), comp = ctx.createDynamicsCompressor();
    const analyser = ctx.createAnalyser(), silent = ctx.createAnalyser();
    const isSilent = node => { const data = new Float32Array(16); node.getFloatFrequencyData(data); return data.every(x => x === -Infinity); };
    globalThis.__analyserSilence = [isSilent(analyser)];
    osc.connect(comp); comp.connect(analyser); comp.connect(ctx.destination); osc.start();
    __analyserSilence.push(isSilent(analyser));
    ctx.oncomplete = () => {
      comp.disconnect(); osc.disconnect();
      __analyserSilence.push(isSilent(analyser), isSilent(silent));
    };
    ctx.startRendering();
    "#).expect("analyser silence and retained rendering state should evaluate");
        assert_eq!(
            vm.eval_json("JSON.stringify(__analyserSilence)").unwrap(),
            "[true,true,false,true]"
        );

        vm.close().unwrap();
    }
}

mod browser_api_web_mcp {
    use super::*;

    #[test]
    fn web_mcp_is_exposed_only_in_secure_window_contexts() {
        for (url, expected) in [
            ("https://tools.test/", "true"),
            ("http://tools.test/", "false"),
            ("http://localhost/", "true"),
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json("'modelContext' in Document.prototype && typeof ModelContext === 'function' && typeof ToolActivatedEvent === 'function' && typeof ToolCancelEvent === 'function'").unwrap(), expected);

            vm.close().unwrap();
        }
    }
}

mod browser_api_window_focus {
    use super::*;

    #[test]
    fn window_focus_and_blur_validate_the_receiver_in_the_callee_realm() {
        let mut vm = new_storage_test_vm("https://window-focus-native.test/");
        vm.eval_json(r#"(() => {
            const root = document.documentElement || document.appendChild(document.createElement('html'));
            const body = document.body || root.appendChild(document.createElement('body'));
            const frame = document.createElement('iframe');
            frame.id = 'focus-native-child';
            body.append(frame);
        })()"#).unwrap();
        vm.materialize_single_child_default_realm("Window focus child realm")
            .unwrap();
        assert_eq!(
            vm.eval_json(
                r#"(() => {
            const frame = document.getElementById('focus-native-child');
            const other = frame.contentWindow;
            const fake = Object.create(Object.getPrototypeOf(other));
            for (const name of ['focus', 'blur']) {
                for (const receiver of [fake, Object.create(other), new Proxy(other, {})]) {
                    let error;
                    try { Reflect.apply(other[name], receiver, []); } catch (caught) { error = caught; }
                    if (!(error instanceof other.TypeError) || error instanceof TypeError)
                        throw Error(name + ' callee realm brand check');
                }
                if (Reflect.apply(other[name], window, []) !== undefined)
                    throw Error(name + ' genuine cross-realm Window');
            }
            const focus = other.focus;
            if (focus() !== undefined || document.activeElement !== frame)
                throw Error('extracted focus must select its child browsing context');
            if (other.blur.call(null) !== undefined) throw Error('null global receiver');
            frame.remove();
            if (other.focus() !== undefined || other.blur() !== undefined)
                throw Error('retired genuine Window should be a safe no-op');
            return true;
        })()"#
            )
            .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod canvas_paths {
    use super::*;

    #[test]
    fn canvas_resize_resets_all_implemented_drawing_state_without_replacing_context() {
        for constructor in [
            "document.createElement('canvas')",
            "new OffscreenCanvas(96,96)",
        ] {
            let mut vm = new_storage_test_vm("https://canvas-state.test/");
            let result=vm.eval_json(&format!(r#"(() => {{
              const canvas={constructor},ctx=canvas.getContext('2d');
              ctx.fillStyle='red';ctx.strokeStyle='blue';ctx.font='30px serif';
              ctx.lineWidth=8;ctx.miterLimit=4;ctx.lineCap='round';ctx.lineJoin='bevel';
              ctx.lineDashOffset=3;ctx.setLineDash([2,3]);ctx.globalAlpha=.5;
              ctx.globalCompositeOperation='copy';ctx.imageSmoothingEnabled=false;
              ctx.imageSmoothingQuality='high';ctx.translate(20,0);
              canvas.height=canvas.height;
              return JSON.stringify([ctx===canvas.getContext('2d'),ctx.fillStyle,ctx.strokeStyle,ctx.font,
                ctx.lineWidth,ctx.miterLimit,ctx.lineCap,ctx.lineJoin,ctx.lineDashOffset,ctx.getLineDash(),
                ctx.globalAlpha,ctx.globalCompositeOperation,ctx.imageSmoothingEnabled,ctx.imageSmoothingQuality]);
            }})()"#)).unwrap();
            assert_eq!(
                result,
                r##"[true,"#000000","#000000","10px sans-serif",1,10,"butt","miter",0,[],1,"source-over",true,"low"]"##
            );

            vm.close().unwrap();
        }
    }
}

mod canvas_webgl {
    use super::*;

    #[test]
    fn create_image_bitmap_matches_chromium_offscreen_canvas_and_close_contract() {
        let mut vm = new_storage_test_vm("https://image-bitmap-surface.test/");

        vm.eval_undefined(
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
        )
        .expect("createImageBitmap probe should execute");

        let result = vm
            .eval_json("JSON.stringify(globalThis.__imageBitmapProbe)")
            .expect("createImageBitmap probe should be readable");
        assert_eq!(
            result,
            r#"{"functionShape":["function","createImageBitmap",1,false,true,true,true,"TypeError","TypeError"],"constructorShape":["function","ImageBitmap",0,"[object ImageBitmap]",true,"TypeError"],"settled":true,"blankOutcome":"rejected:InvalidStateError","bitmapOutcome":[["[object ImageBitmap]",true,true,0,16,9,"function"],"undefined",0,0]}"#
        );

        vm.close().unwrap();
    }
}

mod credential_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn credential_interface_exposure_interfaces_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["AuthenticatorAssertionResponse", "AuthenticatorAttestationResponse", "AuthenticatorResponse", "PublicKeyCredential", "Credential", "CredentialsContainer"];
      const parents = {"AuthenticatorAssertionResponse": "AuthenticatorResponse", "AuthenticatorAttestationResponse": "AuthenticatorResponse", "AuthenticatorResponse": null, "PublicKeyCredential": "Credential", "Credential": null, "CredentialsContainer": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          if (!isSecureContext) {
            assert(!(name in realm), name + ' unavailable outside secure contexts');
            continue;
          }
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod device_events {
    use super::*;

    #[test]
    fn device_event_exposure_and_legacy_creation_use_native_realm_metadata() {
        for (url, exposed) in [
            ("https://device-events.test/", true),
            ("http://device-events.test/", false),
            ("http://localhost/", true),
        ] {
            let mut vm = new_parsed_test_vm(url, "<!doctype html><body></body>");
            let types = vm
                .eval_json(
                    r#"['DeviceMotionEvent', 'DeviceOrientationEvent',
              'DeviceMotionEventAcceleration', 'DeviceMotionEventRotationRate']
              .map(name => typeof globalThis[name]).join(',')"#,
                )
                .unwrap();
            assert_eq!(
                types,
                if exposed {
                    "function,function,function,function"
                } else {
                    "undefined,undefined,undefined,undefined"
                },
                "{url}"
            );
            let result = vm.eval_json(r#"(() => {
              const rows = [];
              for (const name of ['Event', 'BeforeUnloadEvent', 'TextEvent', 'DeviceMotionEvent', 'DeviceOrientationEvent']) {
                Object.defineProperty(globalThis, name, {configurable: true, get() {throw new Error('public constructor');}});
                try {
                  const event = document.createEvent(name);
                  rows.push(Object.prototype.toString.call(event) + ':' + event.type);
                } catch(error) { rows.push(error.name); }
              }
              return JSON.stringify(rows);
            })()"#).unwrap();
            assert_eq!(
                result,
                if exposed {
                    r#"["[object Event]:","[object BeforeUnloadEvent]:","[object TextEvent]:","[object DeviceMotionEvent]:","[object DeviceOrientationEvent]:"]"#
                } else {
                    r#"["[object Event]:","[object BeforeUnloadEvent]:","[object TextEvent]:","NotSupportedError","NotSupportedError"]"#
                },
                "{url}"
            );

            vm.close().unwrap();
        }
    }
}

mod dom_elements_detached_document_lifecycle_and_adoption {
    use super::*;

    #[test]
    fn document_clone_preserves_inherited_about_base_url_for_relative_base_elements() {
        let mut vm = new_parsed_test_vm(
            "https://document-clone-about-base.test/path/page.html",
            "<!doctype html><head><base href='https://inherited.test/dir/page.html'></head><body><iframe id='source'></iframe>",
        );
        vm.materialize_single_child_default_realm("about base URL clone source")
            .unwrap();
        let result = vm
            .eval_json(
                r#"
    (() => {
      const source = document.getElementById('source').contentDocument;
      const sourceBase = source.createElement('base');
      sourceBase.href = 'https://cdn.example/assets/';
      source.head.appendChild(sourceBase);
      const results = [];
      for (const deep of [false, true]) {
        const clone = source.cloneNode(deep);
        const initialBase = clone.baseURI;
        if (deep) clone.querySelector('base').remove();
        const base = clone.createElement('base');
        base.href = 'fonts/';
        (clone.head || clone).appendChild(base);
        const relativeBase = clone.baseURI;
        const anchor = clone.createElement('a');
        anchor.href = 'icon.svg';
        const anchorURL = anchor.href;
        const repeated = clone.cloneNode(false);
        const repeatedBase = repeated.createElement('base');
        repeatedBase.href = 'images/';
        repeated.appendChild(repeatedBase);
        const repeatedRelativeBase = repeated.baseURI;
        repeatedBase.remove();
        base.remove();
        results.push([source.URL, initialBase, relativeBase, anchorURL,
          repeatedRelativeBase, repeated.baseURI, clone.baseURI]);
      }
      return JSON.stringify(results);
    })()
    "#,
            )
            .expect(
                "about base URL and computed override should survive document cloning independently",
            );
        let row = r#"["about:blank","https://cdn.example/assets/","https://inherited.test/dir/fonts/","https://inherited.test/dir/fonts/icon.svg","https://inherited.test/dir/images/","https://inherited.test/dir/fonts/","https://cdn.example/assets/"]"#;
        assert_eq!(result, format!("[{row},{row}]"));

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_elements_and_mutations {
    use super::*;

    #[test]
    fn assigning_top_does_not_replace_legacy_unforgeable_top_alias() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            top = { hacked: true };
            "#,
        )
        .expect("assigning top should not throw");

        let result = vm
            .eval_json(
                r#"
                [
                    top === globalThis,
                    top.hacked === true,
                    Object.getOwnPropertyDescriptor(globalThis, "top")?.configurable === false
                ].join("|")
                "#,
            )
            .expect("top alias probe should evaluate");

        assert_eq!(result, "true|false|true");

        vm.close().unwrap();
    }

    #[test]
    fn top_level_var_parent_can_replace_global_alias() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            var parent = document.createElement("div");
            parent.id = "shadow-parent";
            globalThis.__varParentProbe = [parent.id, typeof parent.appendChild].join("|");
            "#,
        )
        .expect("top-level var parent should replace the global alias");

        let result = vm
            .eval_json("globalThis.__varParentProbe")
            .expect("var parent probe should evaluate");

        assert_eq!(result, "shadow-parent|function");

        vm.close().unwrap();
    }

    #[test]
    fn assigning_document_does_not_replace_legacy_unforgeable_document_alias() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            document = { hacked: true };
            "#,
        )
        .expect("assigning document should not throw");

        let result = vm
            .eval_json(
                r#"
                [
                    document === globalThis.document,
                    typeof document.createElement,
                    document.hacked === true
                ].join("|")
                "#,
            )
            .expect("document alias reassignment probe should evaluate");

        assert_eq!(result, "true|function|false");

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_frame_navigation_and_history {
    use super::*;

    #[test]
    fn top_level_lexical_bindings_can_shadow_replaceable_window_alias_names() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_undefined(
            r#"
            const self = "self-shadow";
            const parent = "parent-shadow";
            const frames = "frames-shadow";
            globalThis.__aliasShadowProbe = [self, parent, frames].join("|");
            "#,
        )
        .expect("top-level lexical declarations should not conflict with replaceable aliases");

        let result = vm
            .eval_json("globalThis.__aliasShadowProbe")
            .expect("shadow probe should evaluate");

        assert_eq!(result, "self-shadow|parent-shadow|frames-shadow");

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_inline_layout {
    use super::*;

    #[test]
    fn inline_end_border_preserves_tall_atomic_content() {
        for doctype in ["", "<!doctype html>"] {
            let mut vm = new_parsed_test_vm(
                "https://inline-end-border-height.test/",
                &format!(
                    r#"{doctype}<style>.line{{font:50px/80px monospace}}.atom{{display:inline-block;width:10px;height:200px}}</style><div class=line><span style="border-left:1px solid"><i class=atom></i></span></div><div class=line><span style="border-right:1px solid"><i class=atom></i></span></div>"#
                ),
            );
            let result = vm.eval_json("JSON.stringify(Array.from(document.querySelectorAll('.line'), e=>e.getBoundingClientRect().height))").unwrap();
            let heights: Vec<f64> = serde_json::from_str(&result).unwrap();
            assert!(heights[0] >= 200.0, "{result}");
            assert_eq!(
                heights[0], heights[1],
                "an end edge must retain earlier content bounds"
            );

            vm.close().unwrap();
        }
    }
}

mod dom_elements_live_document_document_write {
    use super::*;

    #[test]
    fn document_visibility_and_default_view_follow_receiver_across_realms() {
        let mut vm = new_storage_test_vm("https://document-visibility-realms.test/");

        vm.eval_json(
            r#"
    (() => {
      const frame = document.createElement("iframe");
      frame.id = "visibility-live-frame";
      (document.body || document.documentElement || document).appendChild(frame);
    })()
    "#,
        )
        .expect("visibility child frame should be created");
        vm.materialize_single_child_default_realm(
            "document visibility and defaultView child Realm",
        )
        .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const errors = [];
      const check = (condition, message) => { if (!condition) errors.push(message); };
      const childWindow = document.getElementById("visibility-live-frame").contentWindow;
      const child = childWindow.document;
      const parentView = Object.getOwnPropertyDescriptor(Document.prototype, "defaultView").get;
      const childView = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "defaultView").get;
      const parentHidden = Object.getOwnPropertyDescriptor(Document.prototype, "hidden").get;
      const childHidden = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "hidden").get;
      const parentVisibility = Object.getOwnPropertyDescriptor(Document.prototype, "visibilityState").get;
      const childVisibility = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "visibilityState").get;
      check(parentView.call(document) === window, "parent defaultView");
      check(parentView.call(child) === childWindow, "parent getter on child defaultView");
      check(childView.call(document) === window, "child getter on parent defaultView");
      check(childView.call(child) === childWindow, "child defaultView");
      check(!parentHidden.call(child) && parentVisibility.call(child) === "visible", "child is visible through parent getters");
      check(!childHidden.call(document) && childVisibility.call(document) === "visible", "parent is visible through child getters");
      const windowless = child.implementation.createHTMLDocument("");
      check(childView.call(windowless) === null, "windowless defaultView through child getter");
      check(parentHidden.call(windowless) && parentVisibility.call(windowless) === "hidden", "windowless remains hidden through parent getters");
      const popup = window.open("about:blank", "visibility-popup");
      check(popup !== null, "popup created");
      try {
        check(!popup.document.hidden && popup.document.visibilityState === "visible", "live popup is visible");
        check(parentView.call(popup.document) === popup, "popup defaultView through parent getter");
      } finally {
        popup.close();
      }
      return JSON.stringify(errors);
    })()
    "#,
            )
            .expect("cross-realm document visibility and view probe should evaluate");

        assert_eq!(result, "[]");

        vm.close().unwrap();
    }
}

mod dom_xhr_forms {
    use super::*;

    #[test]
    fn labels_follow_connected_controls_owner_document_across_child_frames() {
        for depth in [1, 2] {
            let mut vm = new_parsed_test_vm(
                "https://child-labels.test/",
                "<!doctype html><label for=note>Parent</label><input id=note>",
            );
            let result = vm.eval_json(&format!(r#"
    (() => {{
      const assert = (condition, message) => {{ if (!condition) throw new Error(message); }};
      let child = document;
      for (let i = 0; i < {depth}; ++i) {{
        const frame = child.createElement('iframe');
        frame.srcdoc = '<!doctype html><body></body>';
        child.body.appendChild(frame);
        child = frame.contentDocument;
      }}
      child.body.innerHTML = '<label id=explicit for=note>Note</label><label id=implicit>Implicit<input id=note></label>';
      const input = child.getElementById('note');
      const labels = input.labels;
      assert(Array.from(labels, label => label.id).join(',') === 'explicit,implicit', 'child labels in tree order');
      assert(child.getElementById('explicit').control === input, 'reverse association');
      assert(document.getElementById('note').labels[0].textContent === 'Parent', 'parent association stays separate');
      child.getElementById('explicit').htmlFor = 'other';
      assert(labels.length === 1 && labels[0].id === 'implicit', 'existing NodeList updates after htmlFor mutation');
      input.type = 'hidden';
      assert(input.labels === null && labels.length === 0, 'non-labelable input');
      input.type = 'text';
      assert(labels.length === 1, 'restored labelability');
      const host = child.createElement('div');
      child.body.appendChild(host);
      const shadow = host.attachShadow({{mode:'open'}});
      shadow.innerHTML = '<label for=note>Shadow</label><input id=note>';
      const shadowInput = shadow.querySelector('input');
      assert(shadowInput.labels.length === 1 && shadowInput.labels[0].textContent === 'Shadow', 'shadow tree association');
      assert(input.labels.length === 1, 'shadow labels do not cross tree scopes');
      child.body.appendChild(input);
      assert(labels.length === 0, 'moving out of the implicit label updates the existing NodeList');
      child.getElementById('explicit').htmlFor = 'note';
      assert(labels.length === 1 && labels[0].id === 'explicit', 'association stays in the child Document after moving');
      return 'ok';
    }})()
    "#)).expect("child frame label lists must use the control's current Document");
            assert_eq!(result, "ok");

            vm.close().unwrap();
        }
    }

    #[test]
    fn html_form_indexed_properties_shadow_prototype_and_reject_delete() {
        let mut vm = new_parsed_test_vm(
            "https://form-indexed-properties.test/",
            r#"
    <!doctype html>
    <form id="form">
      <input type="radio" name="radio1" id="r1" value="1">
      <input type="radio" name="radio2" id="r2" value="2">
    </form>
    "#,
        );

        vm.eval_undefined(
            r#"
    (() => {
      const form = document.getElementById("form");
      const oldItem = form[0];
      const oldDesc = Object.getOwnPropertyDescriptor(form, 0);
      Object.prototype[0] = 5;
      try {
        const deleteResult = delete form[0];
        let strictDelete = "missing";
        try {
          (function () {
            "use strict";
            delete form[0];
          })();
          strictDelete = "no-throw";
        } catch (error) {
          strictDelete = error.name;
        }
        globalThis.__moliFormIndexedDeleteProbe = JSON.stringify({
          initial: oldItem && oldItem.id,
          descriptorValue: oldDesc && oldDesc.value && oldDesc.value.id,
          enumerable: oldDesc && oldDesc.enumerable,
          configurable: oldDesc && oldDesc.configurable,
          writable: oldDesc && oldDesc.writable,
          afterProto: form[0] === oldItem,
          deleteResult,
          afterDelete: form[0] === oldItem,
          strictDelete,
          afterStrictDelete: form[0] === oldItem
        });
      } finally {
        delete Object.prototype[0];
      }
    })()
    "#,
        )
        .expect("HTMLFormElement indexed property deletion probe should execute");

        let result = vm
            .eval_json("globalThis.__moliFormIndexedDeleteProbe")
            .expect("HTMLFormElement indexed property deletion probe result should evaluate");

        assert_eq!(
            result,
            r#"{"initial":"r1","descriptorValue":"r1","enumerable":true,"configurable":true,"writable":false,"afterProto":true,"deleteResult":false,"afterDelete":true,"strictDelete":"TypeError","afterStrictDelete":true}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn html_form_indexed_properties_match_wpt_sequence() {
        let mut vm = new_parsed_test_vm(
            "https://form-indexed-properties-wpt-sequence.test/",
            r#"
    <!doctype html>
    <div id="test">
    <form id=form>
    <input type="radio" name="radio1" id="r1" value=1>
    <input type="radio" name="radio2" id="r2" value=2>
    </form>
    </div>
    "#,
        );

        vm.eval_undefined(
            r#"
    (() => {
      const out = [];
      function check(condition, label) {
        out.push(condition ? label + ":ok" : label + ":fail");
      }
      var form = document.getElementById("form");
      check(form[0] === document.getElementById("r1"), "first-index-0");
      check(form[1] === document.getElementById("r2"), "first-index-1");
      check(form[2] === undefined, "first-index-2");
      check(form[-1] === undefined, "first-index-negative");

      form = document.getElementById("form");
      var old_item = form[0];
      var old_desc = Object.getOwnPropertyDescriptor(form, 0);
      check(old_desc.value === old_item, "desc-value");
      check(old_desc.enumerable, "desc-enumerable");
      check(old_desc.configurable, "desc-configurable");
      check(!old_desc.writable, "desc-writable");

      Object.prototype[0] = 5;
      const harnessLikeThis = {
        cleanup_callbacks: [],
        _user_defined_cleanup_count: 0,
        _add_cleanup(callback) {
          this.cleanup_callbacks.push(callback);
        },
        add_cleanup(callback) {
          this._user_defined_cleanup_count += 1;
          this._add_cleanup(callback);
        }
      };
      try {
        harnessLikeThis.add_cleanup(function () { delete Object.prototype[0]; });
        check(form[0] === old_item, "after-prototype");
        delete form[0];
        check(form[0] === old_item, "after-delete");
        let strictDelete = "no-throw";
        try {
          (function() { "use strict"; delete form[0]; })();
        } catch (error) {
          strictDelete = error.name;
        }
        check(strictDelete === "TypeError", "strict-delete");
        check(form[0] === old_item, "after-strict-delete");
      } finally {
        delete Object.prototype[0];
      }
      globalThis.__moliFormIndexedWptSequence = out.join("|");
    })()
    "#,
        )
        .expect("HTMLFormElement WPT indexed sequence should execute");

        let result = vm
            .eval_json("globalThis.__moliFormIndexedWptSequence")
            .expect("HTMLFormElement WPT indexed sequence result should evaluate");

        assert_eq!(
            result,
            "first-index-0:ok|first-index-1:ok|first-index-2:ok|first-index-negative:ok|desc-value:ok|desc-enumerable:ok|desc-configurable:ok|desc-writable:ok|after-prototype:ok|after-delete:ok|strict-delete:ok|after-strict-delete:ok"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_forms_event_activation {
    use super::*;

    #[test]
    fn canceled_script_click_keeps_focus_and_rolls_back_activation() {
        for dispatch in [false, true] {
            for target in ["check", "radio", "submit"] {
                let mut vm = new_parsed_test_vm(
                    "https://script-click-cancel-focus.test/",
                    r#"<html><body><form><input id="origin">
    <input id="check" type="checkbox"><input id="radio" type="radio">
    <input id="submit" type="submit"></form></body></html>"#,
                );
                let result = vm.eval_json(&format!(r#"(() => {{
    const origin = document.getElementById('origin'); const target = document.getElementById('{target}');
    const seen = []; const submissions = [];
    document.querySelector('form').addEventListener('submit', e => {{e.preventDefault(); submissions.push(e.submitter.id)}});
    target.addEventListener('click', e => {{seen.push([target.checked, e.isTrusted]); e.preventDefault()}});
    origin.focus();
    if ({dispatch}) target.dispatchEvent(new MouseEvent('click', {{bubbles:true,cancelable:true}})); else target.click();
    return JSON.stringify({{active:document.activeElement.id, checked:target.checked, seen, submissions}});
    }})()"#)).unwrap();
                let actual: serde_json::Value = serde_json::from_str(&result).unwrap();
                assert_eq!(
                    actual,
                    serde_json::json!({"active":"origin", "checked":false,
                    "seen":[[target != "submit",false]], "submissions":[]}),
                    "target={target}, dispatch={dispatch}"
                );

                vm.close().unwrap();
            }
        }
    }

    #[test]
    fn script_label_activation_keeps_its_independent_control_focus_rule() {
        for dispatch in [false, true] {
            for target in ["label", "nested"] {
                let mut vm = new_parsed_test_vm(
                    "https://script-label-focus.test/",
                    r#"<html><body><input id="origin"><label id="label" for="check">
    Label <span id="nested">Nested</span></label><input id="check" type="checkbox"></body></html>"#,
                );
                let result = vm.eval_json(&format!(r#"(() => {{
    const origin = document.getElementById('origin'); const check = document.getElementById('check');
    const target = document.getElementById('{target}'); const seen = [];
    check.addEventListener('click', () => seen.push(document.activeElement === check));
    origin.focus();
    if ({dispatch}) target.dispatchEvent(new MouseEvent('click', {{bubbles:true,cancelable:true}})); else target.click();
    return JSON.stringify({{active:document.activeElement.id, checked:check.checked, seen}});
    }})()"#)).unwrap();
                assert_eq!(
                    result, r#"{"active":"check","checked":true,"seen":[true]}"#,
                    "target={target}, dispatch={dispatch}"
                );

                vm.close().unwrap();
            }
        }
    }
}

mod dom_xhr_misc {
    use super::*;

    #[test]
    fn window_status_uses_native_accessors_and_preserves_dom_strings() {
        let mut vm = new_parsed_test_vm("https://window-status.test/", "<!doctype html><body>");
        vm.eval_json(
            "globalThis.frame = document.body.appendChild(document.createElement('iframe'))",
        )
        .unwrap();
        vm.materialize_single_child_default_realm("Window.status child Realm")
            .unwrap();
        assert_eq!(
            vm.eval_json(
                r#"(() => {
          const check = (value, label) => { if (!value) throw new Error(label); };
          const other = frame.contentWindow;
          const descriptor = Object.getOwnPropertyDescriptor(other, 'status');
          check(typeof descriptor.get === 'function' && typeof descriptor.set === 'function' &&
            descriptor.enumerable && descriptor.configurable && !('value' in descriptor), 'descriptor');
          check(status === '' && other.status === '', 'defaults');
          status = 'parent';
          descriptor.set.call(other, '\ud800');
          check(other.status === '\ud800' && status === 'parent', 'separate UTF-16 state');
          descriptor.set.call(self, null);
          check(status === 'null', 'borrowed setter conversion');
          let conversions = 0;
          const value = {toString() { conversions++; return 'converted'; }};
          for (const receiver of [{}, Object.create(other), new Proxy(other, {})]) {
            let error;
            try { descriptor.set.call(receiver, value); } catch (caught) { error = caught; }
            check(error instanceof other.TypeError, 'callee realm receiver error');
          }
          check(conversions === 0, 'validation before conversion');
          const sentinel = {};
          let error;
          try { other.status = {toString() { throw sentinel; }}; } catch (caught) { error = caught; }
          check(error === sentinel && other.status === '\ud800', 'conversion exception');
          descriptor.set.call(null, 'child');
          check(descriptor.get.call(undefined) === 'child', 'global interface receiver');
          frame.remove();
          return true;
        })()"#
            )
            .expect("Window.status fixture should evaluate"),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn cross_realm_window_members_apply_global_interface_receiver_semantics() {
        let mut vm = new_storage_test_vm("https://window-global-receiver.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "global-receiver-frame";
      frame.name = "dummy";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("cross-realm Window receiver child frame should be created");
        vm.materialize_single_child_default_realm("cross-realm Window receiver child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const frame = document.getElementById("global-receiver-frame");
      const other = frame.contentWindow;
      const notWindow = Object.create(Object.getPrototypeOf(other));
      const throwsOtherTypeError = callback => {
        try {
          callback();
          return false;
        } catch (error) {
          return error instanceof other.TypeError && !(error instanceof TypeError);
        }
      };

      const invalidGetters = [
        () => { Object.create(other).window; },
        () => Object.getOwnPropertyDescriptor(other, "history").get.call(notWindow),
        () => Reflect.get(other, "screen", notWindow),
        () => new Proxy(other, {}).onclick
      ].every(throwsOtherTypeError);

      let conversions = 0;
      const nameValue = {toString() {conversions++; return "ignored";}};
      const timerValue = {valueOf() {conversions++; return 0;}};
      const invalidSetters = [
        () => { Object.create(other).name = nameValue; },
        () => Object.getOwnPropertyDescriptor(other, "status").set.call(notWindow, "ignored"),
        () => Reflect.set(other, "parent", window, notWindow),
        () => { new Proxy(other, {}).location = location; }
      ].every(throwsOtherTypeError);

      const invalidOperations = [
        () => Object.create(other).focus(),
        () => other.clearInterval.call(notWindow, timerValue),
        () => Reflect.apply(other.blur, notWindow, []),
        () => new Proxy(other, {}).removeEventListener("foo", () => {})
      ].every(throwsOtherTypeError);

      const nameGetter = Object.getOwnPropertyDescriptor(other, "name").get;
      const statusDescriptor = Object.getOwnPropertyDescriptor(other, "status");
      const nullGetters =
        Reflect.get(other, "self", null) === other &&
        Reflect.get(other, "document", undefined) === other.document &&
        nameGetter.call(null) === "dummy";

      const newSelf = {};
      const nullSetters =
        Reflect.set(other, "self", newSelf, null) &&
        Reflect.set(other, "name", "newName", undefined);
      statusDescriptor.set.call(null, "ready");

      const extractedFocus = other.focus;
      extractedFocus();

      let caughtEvent;
      const eventListener = event => {
        caughtEvent = event;
      };
      other.addEventListener.call(null, "global-receiver", eventListener);
      const dispatchedEvent = new other.Event("global-receiver");
      const extractedDispatch = other.dispatchEvent;
      const dispatchResult = extractedDispatch(dispatchedEvent);
      const focusedChild = document.activeElement === frame;
      frame.remove();
      let detachedCleanup = true;
      try {
        other.removeEventListener("global-receiver", eventListener);
      } catch (error) {
        detachedCleanup = false;
      }

      return [
        invalidGetters,
        invalidSetters,
        invalidOperations && conversions === 0,
        nullGetters,
        nullSetters,
        other.self === newSelf,
        other.name === "newName",
        statusDescriptor.get.call(null) === "ready",
        focusedChild,
        dispatchResult,
        caughtEvent === dispatchedEvent,
        detachedCleanup
      ].join("|");
    })()
    "#,
            )
            .expect("cross-realm Window receiver semantics should evaluate");

        assert_eq!(
            result,
            std::iter::repeat_n("true", 12)
                .collect::<Vec<_>>()
                .join("|")
        );

        vm.close().unwrap();
    }

    #[test]
    fn dom_rect_readonly_is_constructible_and_to_json_uses_the_function_realm() {
        let mut vm = new_storage_test_vm("https://domrect-readonly-constructor.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "domrect-readonly-realm";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("DOMRectReadOnly child frame should be created");
        vm.materialize_single_child_default_realm("DOMRectReadOnly toJSON child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const other = document.getElementById("domrect-readonly-realm").contentWindow;
      const rect = new DOMRectReadOnly(1, 2, 3, 4);
      const json = other.DOMRectReadOnly.prototype.toJSON.call(rect);
      let callError;
      try {
        other.DOMRectReadOnly();
      } catch (error) {
        callError = [error.name, error instanceof other.TypeError].join(":");
      }
      return [
        rect instanceof DOMRectReadOnly,
        rect instanceof DOMRect,
        [rect.x, rect.y, rect.width, rect.height, rect.top, rect.right,
          rect.bottom, rect.left].join(","),
        Object.getPrototypeOf(json) === other.Object.prototype,
        Object.getPrototypeOf(json) === Object.prototype,
        JSON.stringify(json),
        callError
      ].join("|");
    })()
    "#,
            )
            .expect("DOMRectReadOnly constructor and cross-Realm toJSON should evaluate");

        assert_eq!(
            result,
            "true|false|1,2,3,4,2,4,6,1|true|false|{\"x\":1,\"y\":2,\"width\":3,\"height\":4,\"top\":2,\"right\":4,\"bottom\":6,\"left\":1}|TypeError:true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn dom_rect_from_rect_factories_create_their_declared_interface_in_the_function_realm() {
        let mut vm = new_storage_test_vm("https://domrect-from-rect.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      frame.id = "domrect-from-rect-realm";
      body.appendChild(frame);
    })()
    "#,
        )
        .expect("DOMRect factory child frame should be created");
        vm.materialize_single_child_default_realm("DOMRect factory child Realm")
            .unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const other = document.getElementById("domrect-from-rect-realm").contentWindow;
      const mutable = other.DOMRect.fromRect({x: "1", y: 2, width: 3, height: 4});
      const readonly = other.DOMRectReadOnly.fromRect(mutable);
      const empty = other.DOMRectReadOnly.fromRect(null);
      return [
        other.DOMRect.fromRect.length,
        other.DOMRectReadOnly.fromRect.length,
        mutable instanceof other.DOMRect,
        mutable instanceof DOMRect,
        readonly instanceof other.DOMRectReadOnly,
        readonly instanceof other.DOMRect,
        readonly instanceof DOMRectReadOnly,
        [readonly.x, readonly.y, readonly.width, readonly.height].join(","),
        [empty.x, empty.y, empty.width, empty.height].join(",")
      ].join("|");
    })()
    "#,
            )
            .expect("DOMRect factories should evaluate");

        assert_eq!(result, "0|0|true|false|true|false|false|1,2,3,4|0,0,0,0");

        vm.close().unwrap();
    }
}

mod dom_xhr_xhr {
    use super::*;

    #[test]
    fn xhr_open_inactive_document_errors_use_the_invoked_method_realm() {
        for callee_is_child in [false, true] {
            for retire_during_conversion in [false, true] {
                let mut vm = new_parsed_test_vm(
                    "https://xhr-open-exception-realm.test/",
                    "<!doctype html><body><iframe id='xhr-owner'></iframe></body>",
                );
                vm.materialize_single_child_default_realm("XHR exception realm")
                    .unwrap();
                let result = vm
                    .eval_json(&format!(
                        r#"
    (() => {{
      const frame = document.getElementById('xhr-owner');
      const owner = frame.contentWindow;
      const xhr = new owner.XMLHttpRequest();
      const callee = {callee_is_child} ? owner : window;
      const open = callee.XMLHttpRequest.prototype.open;
      const expectedPrototype = callee.DOMException.prototype;
      let conversions = 0;
      const url = {{toString() {{
        conversions++;
        if ({retire_during_conversion}) frame.remove();
        return '/resource';
      }}}};
      if (!{retire_during_conversion}) frame.remove();
      let caught;
      try {{ open.call(xhr, 'GET', url); }} catch (error) {{ caught = error; }}
      return JSON.stringify([
        caught && caught.name, caught && caught.code,
        !!caught && Object.getPrototypeOf(caught) === expectedPrototype,
        conversions, xhr.readyState
      ]);
    }})()
    "#
                    ))
                    .expect("retired XHR owner probe should run");
                assert_eq!(
                    result, r#"["InvalidStateError",11,true,1,0]"#,
                    "callee_is_child={callee_is_child}, retire_during_conversion={retire_during_conversion}",
                );

                vm.close().unwrap();
            }
        }
    }

    #[test]
    fn xhr_open_live_document_errors_use_the_invoked_method_realm() {
        let mut vm = new_parsed_test_vm(
            "https://xhr-open-live-exception-realm.test/",
            "<!doctype html><body><iframe id='xhr-owner'></iframe></body>",
        );
        vm.materialize_single_child_default_realm("live XHR exception realm")
            .unwrap();
        let result = vm.eval_json(r#"
    (() => {
      const child = document.getElementById('xhr-owner').contentWindow;
      for (const callee of [window, child]) {
        for (const owner of [window, child]) {
          const xhr = new owner.XMLHttpRequest();
          xhr.timeout = 1;
          let caught;
          try {
            callee.XMLHttpRequest.prototype.open.call(xhr, 'GET', 'https://example.test/resource', false);
          } catch (error) { caught = error; }
          if (!caught || caught.name !== 'InvalidAccessError' || caught.code !== 15 ||
              Object.getPrototypeOf(caught) !== callee.DOMException.prototype || xhr.readyState !== 0) {
            throw new Error('synchronous open errors must retain the method realm and unopened state');
          }
        }
      }
      return 'ok';
    })()
    "#).expect("live XHR exception realm probe should run");
        assert_eq!(result, "ok");

        vm.close().unwrap();
    }
}

mod eme_owner_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn eme_owner_interface_exposure_interfaces_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["MediaKeySession", "MediaKeyStatusMap", "MediaKeySystemAccess", "MediaKeys"];
      const parents = {"MediaKeySession": "EventTarget", "MediaKeyStatusMap": null, "MediaKeySystemAccess": null, "MediaKeys": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          if (!isSecureContext) {
            assert(!(name in realm), name + ' unavailable outside secure contexts');
            continue;
          }
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod extracted_script_execution {
    use super::*;

    #[test]
    fn dynamic_import_invalid_attribute_key_rejects_with_type_error() {
        let mut vm = new_storage_test_vm("https://dynamic-import-attributes.test/page.html");

        vm.eval_undefined(
            r#"
            globalThis.__invalidDynamicImportAttribute = "pending";
            import("data:text/javascript,export%20default%201", { with: { foo: "bar" } })
              .then(() => {
                globalThis.__invalidDynamicImportAttribute = "unexpected";
              }, (error) => {
                globalThis.__invalidDynamicImportAttribute = JSON.stringify({
                  name: error && error.name,
                  type: error instanceof TypeError,
                  message: String(error && error.message),
                });
              });
            "#,
        )
        .expect("dynamic import rejection setup should run");

        assert_eq!(
            vm.eval_json("globalThis.__invalidDynamicImportAttribute")
                .expect("dynamic import rejection should be observable"),
            r#"{"name":"TypeError","type":true,"message":"Invalid attribute key \"foo\"."}"#
        );

        vm.close().unwrap();
    }
}

mod lazy_window_surfaces {
    use super::*;

    #[test]
    fn detached_child_screen_keeps_identity_and_zeros_geometry() {
        let mut vm = new_storage_test_vm("https://detached-child-screen.test/");
        vm.eval_json(
            r#"
            (() => {
              const root = document.documentElement ||
                document.appendChild(document.createElement("html"));
              const body = document.body || root.appendChild(document.createElement("body"));
              const frame = document.createElement("iframe");
              frame.id = "detached-screen-frame";
              body.appendChild(frame);
              globalThis.__heldChildWindow = frame.contentWindow;
              globalThis.__heldChildScreen = __heldChildWindow.screen;
            })()
            "#,
        )
        .expect("child Screen should materialize before frame removal");
        vm.materialize_single_child_default_realm("detached child Screen")
            .unwrap();

        assert_eq!(
            vm.eval_json(
                r#"
                (() => {
                  document.getElementById("detached-screen-frame").remove();
                  const value = __heldChildWindow.screen;
                  return JSON.stringify({
                    same: value === __heldChildScreen,
                    width: value.width,
                    height: value.height,
                    availWidth: value.availWidth,
                    availHeight: value.availHeight,
                    availLeft: value.availLeft,
                    availTop: value.availTop,
                    colorDepth: value.colorDepth,
                    pixelDepth: value.pixelDepth
                  });
                })()
                "#,
            )
            .expect("retained child Screen should remain readable after frame removal"),
            r#"{"same":true,"width":0,"height":0,"availWidth":0,"availHeight":0,"availLeft":0,"availTop":0,"colorDepth":24,"pixelDepth":24}"#
        );

        vm.close().unwrap();
    }
}

mod media_source_buffer_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn media_source_buffer_interface_exposure_interfaces_have_realm_local_constructors_and_exposure()
     {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["MediaSourceHandle", "SourceBuffer", "SourceBufferList"];
      const parents = {"MediaSourceHandle": null, "SourceBuffer": "EventTarget", "SourceBufferList": "EventTarget"};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod offline_audio_float {
    use super::*;

    #[test]
    fn offline_audio_sample_rate_uses_restricted_float_conversion() {
        let mut vm = new_storage_test_vm("https://offline-float.test/");
        vm.eval_undefined(
            r#"
    globalThis.__offlineFloatRenderChecks = [];
    (() => {
      function assert(ok, message) { if (!ok) throw new Error(message); }
      const iframe = document.createElement('iframe');
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      document.body.appendChild(iframe);
      for (const realm of [window, iframe.contentWindow]) {
        for (const value of [NaN, Infinity, -Infinity, 1e100, Symbol(), 1n]) {
          let caught;
          try { new realm.OfflineAudioContext(1, 16, value); } catch (error) { caught = error; }
          assert(caught instanceof realm.TypeError, 'restricted float rejects ' + typeof value);
        }
        for (const value of [44100.1, 48000.01]) {
          const context = new realm.OfflineAudioContext(1, 16, value);
          assert(context.sampleRate === Math.fround(value), 'sample rate preserves Float32 rounding');
          const rate = context.sampleRate;
          context.startRendering().then(buffer => {
            __offlineFloatRenderChecks.push(buffer.sampleRate === rate && buffer.length === 16);
          });
        }
        let reads = 0;
        const context = new realm.OfflineAudioContext(1, 16, {valueOf() { ++reads; return 44100.1; }});
        assert(reads === 1 && context.sampleRate === Math.fround(44100.1), 'single numeric conversion');
        const sentinel = new realm.Error('sample rate conversion');
        let caught;
        try { new realm.OfflineAudioContext(1, 16, {valueOf() { throw sentinel; }}); }
        catch (error) { caught = error; }
        assert(caught === sentinel, 'numeric exception identity');
      }
    })()
    "#)
        .expect("offline sample rate conversion");
        assert_eq!(
            vm.eval_json(
                "__offlineFloatRenderChecks.length === 4 && __offlineFloatRenderChecks.every(Boolean)"
            )
            .unwrap(),
            "true",
            "rendered buffers retain the converted rate in both realms"
        );

        vm.close().unwrap();
    }
}

mod performance_timing_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn event_timing_observer_types_match_interface_exposure_in_each_window() {
        for url in ["https://event-timing.test/", "http://event-timing.test/"] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(
                vm.eval_json(
                    r#"
    (() => {
      const root = document.documentElement || document.appendChild(document.createElement('html'));
      const frame = root.appendChild(document.createElement('iframe'));
      for (const realm of [window, frame.contentWindow]) {
        const exposed = 'PerformanceEventTiming' in realm;
        for (const type of ['event', 'first-input']) {
          if (realm.PerformanceObserver.supportedEntryTypes.includes(type) !== exposed) {
            throw Error(type + ' does not match PerformanceEventTiming exposure');
          }
        }
      }
      return 'passed';
    })()
    "#,
                )
                .unwrap(),
                "passed",
                "{url}",
            );

            vm.close().unwrap();
        }
    }

    #[test]
    fn performance_timing_interface_exposure_interfaces_have_realm_local_constructors_and_exposure()
    {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["LargestContentfulPaint", "PerformanceEventTiming", "PerformancePaintTiming", "PerformanceServerTiming"];
      const parents = {"LargestContentfulPaint": "PerformanceEntry", "PerformanceEventTiming": "PerformanceEntry", "PerformancePaintTiming": "PerformanceEntry", "PerformanceServerTiming": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod queue_microtask {
    use super::*;

    #[test]
    fn window_queue_microtask_separates_target_and_callback_realms() {
        let mut vm = new_storage_test_vm("https://queue-microtask-realms.test/");
        vm.eval_json(
            r#"
    (() => {
      const root =
        document.documentElement ||
        document.appendChild(document.createElement("html"));
      const body = document.body || root.appendChild(document.createElement("body"));
      const frame = document.createElement("iframe");
      body.appendChild(frame);
      globalThis.__queueMicrotaskFrame = frame;
      globalThis.__queueMicrotaskRealmEvents = [];
    })()
    "#,
        )
        .expect("queueMicrotask child Realm setup should evaluate");
        vm.materialize_single_child_default_realm("queueMicrotask child Realm setup")
            .unwrap();

        vm.eval_json(
            r#"
    (() => {
      const child = __queueMicrotaskFrame.contentWindow;
      child.onerror = child.Function(
        "message",
        "source",
        "line",
        "column",
        "error",
        `parent.__queueMicrotaskRealmEvents.push(
           "child-error:" + (error && error.message)
         );
         return true;`
      );
      onerror = () => {
        __queueMicrotaskRealmEvents.push("wrong-parent-error");
        return true;
      };

      const parentCallback = function() {
        "use strict";
        __queueMicrotaskRealmEvents.push(
          `parent-callback:${globalThis === window}:${this === undefined}:${arguments.length}`
        );
      };
      const childThrow = child.Function(
        `"use strict";
         parent.__queueMicrotaskRealmEvents.push(
           "child-callback:" + (globalThis === parent.__queueMicrotaskFrame.contentWindow)
         );
         throw new Error("child-microtask");
        `
      );

      child.queueMicrotask(parentCallback);
      queueMicrotask(childThrow);
    })()
    "#,
        )
        .expect("cross-Realm queueMicrotask callbacks should queue");

        assert_eq!(
            vm.eval_json("JSON.stringify(__queueMicrotaskRealmEvents)")
                .expect("cross-Realm queueMicrotask callbacks should settle"),
            r#"["parent-callback:true:true:0","child-callback:true","child-error:child-microtask"]"#
        );

        vm.eval_json(
            r#"
    (() => {
      const frame = __queueMicrotaskFrame;
      const child = frame.contentWindow;
      const retiredCallback = child.Function(
        `parent.__queueMicrotaskRealmEvents.push("retired-callback-ran");`
      );
      queueMicrotask(retiredCallback);
      child.queueMicrotask(() => {
        __queueMicrotaskRealmEvents.push("live-callback-after-target-retirement");
      });
      frame.remove();
    })()
    "#,
        )
        .expect("queueMicrotask retirement callbacks should queue");

        assert_eq!(
            vm.eval_json("JSON.stringify(__queueMicrotaskRealmEvents)")
                .expect("queueMicrotask retirement callbacks should settle"),
            r#"["parent-callback:true:true:0","child-callback:true","child-error:child-microtask","live-callback-after-target-retirement"]"#
        );

        vm.close().unwrap();
    }
}

mod report_body_interface_exposure {
    use super::*;

    #[test]
    fn report_body_interface_exposure_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["ReportBody"];
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === realm.Object.prototype, name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod web_lock_interface_exposure_interfaces {
    use super::*;

    #[test]
    fn web_lock_interface_exposure_interfaces_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["Lock", "LockManager"];
      const parents = {"Lock": null, "LockManager": null};
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          if (!isSecureContext) {
            assert(!(name in realm), name + ' unavailable outside secure contexts');
            continue;
          }
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === (parents[name] ? realm[parents[name]].prototype : realm.Object.prototype), name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}

mod webidl_receivers_dom {
    use super::*;

    #[test]
    fn dom_receiver_templates_preserve_cross_realm_native_identity() {
        let mut vm = new_storage_test_vm("https://dom-receiver-realms.test/");
        vm.eval_json(
            r#"
    const root = document.appendChild(document.createElement('html'));
    const body = root.appendChild(document.createElement('body'));
    body.appendChild(document.createElement('iframe')).id = 'receiver-frame';
    "#,
        )
        .unwrap();
        vm.materialize_single_child_default_realm("DOM receiver template child Realm")
            .unwrap();
        let result = vm.eval_json(r#"
    (() => {
      const child = document.getElementById('receiver-frame').contentWindow;
      const failures = [];
      for (const [callee, owner] of [[window, child], [child, window]]) {
        const doc = owner.document.implementation.createHTMLDocument('original');
        const title = Object.getOwnPropertyDescriptor(callee.Document.prototype, 'title');
        const data = Object.getOwnPropertyDescriptor(callee.CharacterData.prototype, 'data');
        const length = Object.getOwnPropertyDescriptor(callee.CharacterData.prototype, 'length').get;
        const text = doc.createTextNode('a');
        const button = doc.createElement('button');
        const click = callee.HTMLElement.prototype.click;
        const hidden = Object.getOwnPropertyDescriptor(callee.HTMLElement.prototype, 'hidden');
        Object.setPrototypeOf(text, null);
        Object.setPrototypeOf(button, null);
        Object.setPrototypeOf(doc, null);
        title.set.call(doc, 'changed');
        if (title.get.call(doc) !== 'changed') failures.push('Document native identity');
        data.set.call(text, 'a\uD800');
        callee.CharacterData.prototype.appendData.call(text, 'b');
        if (data.get.call(text) !== 'a\uD800b' || length.call(text) !== 3) failures.push('CharacterData native identity');
        hidden.set.call(button, true);
        if (hidden.get.call(button) !== true) failures.push('HTMLElement native identity');
        click.call(button);
        for (const invoke of [
          () => title.set.call({}, 'bad'),
          () => length.call({}),
          () => callee.CharacterData.prototype.appendData.call({}, 'bad'),
          () => click.call({})
        ]) {
          try { invoke(); failures.push('accepted invalid cross-realm receiver'); }
          catch (error) {
            if (!(error instanceof callee.TypeError) || error instanceof owner.TypeError) failures.push('wrong error realm');
          }
        }
      }
      return JSON.stringify(failures);
    })()
    "#).unwrap();
        assert_eq!(result, "[]");

        vm.close().unwrap();
    }
}

mod webtransport_stream_interface_exposure {
    use super::*;

    #[test]
    fn webtransport_stream_interface_exposure_have_realm_local_constructors_and_exposure() {
        for url in [
            "https://interface-exposure.test/",
            "http://interface-exposure.test/",
        ] {
            let mut vm = new_storage_test_vm(url);
            assert_eq!(vm.eval_json(r#"
    (() => {
      const assert = (ok, message) => { if (!ok) throw Error(message); };
      const names = ["WebTransportBidirectionalStream", "WebTransportDatagramDuplexStream"];
      if (!document.documentElement) document.appendChild(document.createElement('html'));
      if (!document.body) document.documentElement.appendChild(document.createElement('body'));
      const child = document.createElement('iframe');
      document.body.appendChild(child);
      const other = child.contentWindow;
      for (const realm of [window, other]) {
        for (const name of names) {
          if (!realm.isSecureContext) {
            assert(!(name in realm), name + ' unavailable outside secure contexts');
            continue;
          }
          const C = realm[name];
          assert(typeof C === 'function' && C.name === name && C.length === 0, name + ' constructor');
          assert(C.prototype.constructor === C, name + ' prototype identity');
          assert(Object.getPrototypeOf(C.prototype) === realm.Object.prototype, name + ' prototype inheritance');
          assert(realm[name] === C, name + ' stable lazy materialization');
          for (const invoke of [() => C(), () => new C(), () => Reflect.construct(C, [], function Subclass() {})]) {
            let error;
            try { invoke(); } catch (caught) { error = caught; }
            assert(error instanceof realm.TypeError, name + ' rejects construction in callee realm');
          }
          assert(C !== (realm === window ? other[name] : window[name]), name + ' distinct realm constructors');
        }
      }
      return 'passed';
    })()
    "#).unwrap(), "passed", "{url}");

            vm.close().unwrap();
        }
    }
}
