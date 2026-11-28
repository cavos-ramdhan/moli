use super::*;

#[test]
fn window_onerror_null_assignment_supersedes_uncompiled_body_attribute() {
    let mut vm = new_storage_test_vm("https://window-onerror-null-override.test/");
    vm.eval(
        r#"
        (() => {
          if (!document.documentElement) {
            document.appendChild(document.createElement("html"));
          }
          if (!document.body) {
            document.documentElement.appendChild(document.createElement("body"));
          }
          globalThis.__bodyErrorAttributeRan = false;
          document.body.setAttribute("onerror", "globalThis.__bodyErrorAttributeRan = true");
          window.onerror = null;
          addEventListener("error", event => event.preventDefault(), { once: true });
        })()
        "#,
    )
    .expect("body onerror null override setup should evaluate");

    vm.report_window_script_failure_and_checkpoint_for_test(
        "window onerror null override probe",
        Some("https://window-onerror-null-override.test/probe.js"),
        None,
    );

    let result = vm
        .eval("JSON.stringify([globalThis.__bodyErrorAttributeRan, window.onerror === null])")
        .expect("body onerror null override result should evaluate");
    assert_eq!(result, "[false,true]");
}

#[test]
fn window_script_failure_report_does_not_infer_constructor_from_message_text() {
    let mut vm = new_storage_test_vm("https://window-script-failure-report.test/");
    vm.eval(
        r#"
        (() => {
          const OriginalError = Error;
          function FakeError() {}
          globalThis.Error = FakeError;
          globalThis.__windowScriptFailureReports = [];
          addEventListener("error", event => {
            __windowScriptFailureReports.push([
              event.error && event.error.constructor && event.error.constructor.name,
              event.error instanceof OriginalError,
              event.error instanceof FakeError,
              event.error instanceof SyntaxError,
              event.error instanceof WebAssembly.LinkError,
              event.message
            ].join("|"));
            event.preventDefault();
          });
          return "ready";
        })()
        "#,
    )
    .expect("window error listener setup should evaluate");

    vm.report_window_script_failure_and_checkpoint_for_test(
        "CompileError LinkError SyntaxError user-controlled text",
        Some("https://window-script-failure-report.test/script.js"),
        None,
    );

    let result = vm
        .eval("__windowScriptFailureReports.join(',')")
        .expect("window script failure report result should evaluate");
    assert_eq!(
        result,
        "Error|true|false|false|false|CompileError LinkError SyntaxError user-controlled text"
    );
}

#[test]
fn window_script_failure_error_event_is_trusted_without_trusting_synthetic_events() {
    let mut vm = new_storage_test_vm("https://window-error-trusted.test/");
    vm.eval(
        r#"
        (() => {
          globalThis.__windowErrorTrust = [];
          addEventListener("error", event => {
            __windowErrorTrust.push(event.isTrusted);
            event.preventDefault();
          });
        })()
        "#,
    )
    .expect("window error trust listener setup should evaluate");

    vm.report_window_error_body_best_effort(
        "trusted browser-generated error",
        Some("https://window-error-trusted.test/script.js"),
        None,
        None,
    );
    let result = vm
        .eval(
            r#"
            window.dispatchEvent(new ErrorEvent("error", { cancelable: true }));
            JSON.stringify(globalThis.__windowErrorTrust)
            "#,
        )
        .expect("window error trust result should evaluate");

    assert_eq!(result, "[true,false]");
}

#[test]
fn cross_realm_listener_throw_reports_listener_global_not_target_global() {
    let mut vm = new_storage_html_test_vm("https://event-listener-multiple-globals.test/");

    vm.eval(
        r#"
        (() => {
          const host = document.body || document.documentElement || document;
          const frameA = document.createElement("iframe");
          frameA.srcdoc = `<script>
            function listener() { throw new Error(); }
            objectListener = {};
          <\/script>`;
          const frameB = document.createElement("iframe");
          frameB.srcdoc = `<script>
            function handleEvent() { throw new Error(); }
          <\/script>`;
          const frameC = document.createElement("iframe");
          host.appendChild(frameA);
          host.appendChild(frameB);
          host.appendChild(frameC);
          globalThis.__crossRealmFrames = [frameA, frameB, frameC];
          return "ready";
        })()
        "#,
    )
    .expect("cross-realm multiple global frame setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const [frameA, frameB, frameC] = globalThis.__crossRealmFrames;
              const w = frameA.contentWindow;
              const w2 = frameB.contentWindow;
              const w3 = frameC.contentWindow;
              const results = [];

              function nextError(windows, callback) {
                function listener(event) {
                  results.push(callback(event));
                  event.preventDefault();
                }
                for (const current of windows) current.addEventListener("error", listener);
                return () => {
                  for (const current of windows) current.removeEventListener("error", listener);
                };
              }

              const functionTarget = new w2.EventTarget();
              functionTarget.addEventListener("party", w.listener);
              let cleanup = nextError([window, w, w2], event => [
                "function",
                event.target === w,
                !!event.error && event.error.constructor === w.Error
              ]);
              functionTarget.dispatchEvent(new Event("party"));
              results.push([
                "function-window-event-restored",
                typeof event === "undefined"
              ]);
              cleanup();

              const objectListener = w.objectListener;
              objectListener.handleEvent = w2.handleEvent;
              const objectTarget = new w3.EventTarget();
              objectTarget.addEventListener("party", objectListener);
              cleanup = nextError([window, w, w2, w3], event => [
                "object",
                event.target === w,
                !!event.error && event.error.constructor === w2.Error
              ]);
              objectTarget.dispatchEvent(new Event("party"));
              results.push([
                "object-window-event-restored",
                typeof event === "undefined"
              ]);
              cleanup();

              return JSON.stringify(results);
            })()
            "#,
        )
        .expect("cross-realm multiple global listener errors should evaluate");

    assert_eq!(
        result,
        r#"[["function",true,true],["function-window-event-restored",true],["object",true,true],["object-window-event-restored",true]]"#
    );
}

#[test]
fn pointer_event_sequences_preserve_identity_and_secure_context_exposure() {
    let mut secure_vm = new_storage_test_vm("https://pointer-event-sequences.test/");
    let secure = secure_vm
        .eval(
            r#"
            (() => {
              try {
                Object.defineProperty(globalThis, "isSecureContext", { value: false });
              } catch {}
              const publicSecureContextSpoofed = isSecureContext === false;
              const predicted = new PointerEvent("pointermove", { clientX: 20 });
              const coalesced = new PointerEvent("pointermove", { clientX: 5 });
              const event = new PointerEvent("pointermove", {
                predictedEvents: [predicted],
                coalescedEvents: [coalesced]
              });
              const firstPredicted = event.getPredictedEvents();
              const secondPredicted = event.getPredictedEvents();
              const firstCoalesced = event.getCoalescedEvents();
              const secondCoalesced = event.getCoalescedEvents();
              firstPredicted.length = 0;
              firstCoalesced.length = 0;
              let invalidEntry = "accepted";
              try {
                new PointerEvent("pointermove", { predictedEvents: [{}] });
              } catch (error) {
                invalidEntry = error && error.name;
              }
              let fakeReceiver = "accepted";
              try {
                PointerEvent.prototype.getPredictedEvents.call({});
              } catch (error) {
                fakeReceiver = error && error.name;
              }
              return JSON.stringify({
                methods: [
                  typeof event.getPredictedEvents,
                  typeof event.getCoalescedEvents,
                  event.getPredictedEvents.length,
                  event.getCoalescedEvents.length
                ],
                predictedIdentity: secondPredicted[0] === predicted,
                coalescedIdentity: secondCoalesced[0] === coalesced,
                arraysAreFresh: firstPredicted !== secondPredicted &&
                  firstCoalesced !== secondCoalesced,
                mutationIsolated: secondPredicted.length === 1 &&
                  secondCoalesced.length === 1,
                nestedDefaults: [
                  predicted.getPredictedEvents().length,
                  predicted.getCoalescedEvents().length
                ],
                secureBindingIndependent: !publicSecureContextSpoofed ||
                  "getCoalescedEvents" in event,
                invalidEntry,
                fakeReceiver
              });
            })()
            "#,
        )
        .expect("secure PointerEvent sequence probe should evaluate");
    assert_eq!(
        secure,
        r#"{"methods":["function","function",0,0],"predictedIdentity":true,"coalescedIdentity":true,"arraysAreFresh":true,"mutationIsolated":true,"nestedDefaults":[0,0],"secureBindingIndependent":true,"invalidEntry":"TypeError","fakeReceiver":"TypeError"}"#
    );

    let mut insecure_vm = new_storage_test_vm("http://pointer-event-sequences.test/");
    let insecure = insecure_vm
        .eval(
            r#"
            (() => {
              const originalSecureContext = isSecureContext;
              try {
                Object.defineProperty(globalThis, "isSecureContext", { value: true });
              } catch {}
              const publicSecureContextSpoofed = isSecureContext === true;
              const event = new PointerEvent("pointermove");
              return [
                originalSecureContext,
                typeof event.getPredictedEvents,
                "getCoalescedEvents" in event,
                !publicSecureContextSpoofed ||
                  !("getCoalescedEvents" in event)
              ].join("|");
            })()
            "#,
        )
        .expect("insecure PointerEvent exposure probe should evaluate");
    assert_eq!(insecure, "false|function|false|true");
}

#[test]
fn live_ranges_survive_initialization_of_child_and_sibling_realms() {
    let mut vm = new_storage_test_vm("https://range-realm-lifetime.test/");
    assert_eq!(
        vm.eval(include_str!(
            "../../../../../tests/fixtures/range-realm-lifetime.js"
        ))
        .expect("new realms must preserve live ranges in existing documents"),
        ""
    );
}

#[test]
fn selection_record_handle_ignores_legacy_slot_name_property() {
    let mut vm = new_storage_test_vm("https://selection-record-internal-field.test/");

    vm.eval(
        r#"
            (() => {
              const container = document.body || document.documentElement || document;
              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              container.appendChild(host);

globalThis.__readFixture = () => {
              const selection = getSelection();
              selection.__moliSelectionRecordId = 0n;
              selection.setBaseAndExtent(text, 1, text, 3);
              const range = selection.getRangeAt(0);

              return [
                selection.__moliSelectionRecordId === 0n,
                selection.anchorNode === text,
                selection.anchorOffset,
                selection.focusNode === text,
                selection.focusOffset,
                range.startContainer === text,
                range.startOffset,
                range.endContainer === text,
                range.endOffset,
                selection.toString()
              ].join("|");
            };
})()
            "#,
    )
    .expect("Selection native record handle should ignore public legacy-slot-name spoofing");
    vm.publish_layout_for_test()
        .expect("publish prepared fixture");
    let result = vm
        .eval("__readFixture()")
        .expect("Selection native record handle should ignore public legacy-slot-name spoofing");

    assert_eq!(result, "true|true|1|true|3|true|1|true|3|bc");
}

#[test]
fn range_prototype_methods_are_declared_operations() {
    let mut vm = new_storage_test_vm("https://range-prototype-methods.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
            (function* () {
              const methods = [
                ["setStart", 2],
                ["setEnd", 2],
                ["selectNodeContents", 1],
                ["cloneContents", 0],
                ["collapse", 0],
                ["selectNode", 1],
                ["setStartBefore", 1],
                ["setStartAfter", 1],
                ["setEndBefore", 1],
                ["setEndAfter", 1],
                ["cloneRange", 0],
                ["toString", 0],
                ["comparePoint", 2],
                ["isPointInRange", 2],
                ["intersectsNode", 1],
                ["compareBoundaryPoints", 2],
                ["insertNode", 1],
                ["createContextualFragment", 1],
                ["deleteContents", 0],
                ["extractContents", 0],
                ["surroundContents", 1],
                ["getBoundingClientRect", 0],
                ["getClientRects", 0],
                ["detach", 0]
              ];
              const range = document.createRange();
              const descriptors = methods.map(([name, length]) => {
                const descriptor = Object.getOwnPropertyDescriptor(Range.prototype, name);
                return [
                  name,
                  !!descriptor,
                  typeof descriptor?.value,
                  descriptor?.value?.name,
                  descriptor?.value?.length,
                  descriptor?.enumerable,
                  descriptor?.writable,
                  descriptor?.configurable,
                  Object.hasOwn(range, name),
                  descriptor?.value === range[name],
                  descriptor?.value?.length === length
                ].join(":");
              });
              const enumerableMethods = Object.keys(Range.prototype)
                .filter((name) => methods.some(([method]) => method === name))
                .join(",");

              const host = document.createElement("div");
              host.append("abcdef");
              (document.body || document.documentElement || document).append(host);
              const text = host.firstChild;
              range.setStart(text, 1);
              range.setEnd(text, 4);
              const clone = range.cloneRange();
              yield; // Publish this scene before reading its geometry.
const rect = range.getBoundingClientRect();
              const rects = range.getClientRects();
              const behavior = [
                range.toString(),
                clone.toString(),
                range.comparePoint(text, 2),
                range.isPointInRange(text, 2),
                range.intersectsNode(text),
                rect && rect.constructor && rect.constructor.name,
                rects.length
              ].join(":");
              range.collapse(true);
              range.detach();
              return JSON.stringify({
                descriptors,
                enumerableMethods,
                behavior,
                afterCollapse: [
                  range.collapsed,
                  range.startContainer === text,
                  range.startOffset,
                  range.endContainer === text,
                  range.endOffset
                ].join(":")
              });
            })()
            "#,
    )
    .expect("Range prototype method descriptor probe should evaluate");

    assert_eq!(
        result,
        r#"{"descriptors":["setStart:true:function:setStart:2:true:true:true:false:true:true","setEnd:true:function:setEnd:2:true:true:true:false:true:true","selectNodeContents:true:function:selectNodeContents:1:true:true:true:false:true:true","cloneContents:true:function:cloneContents:0:true:true:true:false:true:true","collapse:true:function:collapse:0:true:true:true:false:true:true","selectNode:true:function:selectNode:1:true:true:true:false:true:true","setStartBefore:true:function:setStartBefore:1:true:true:true:false:true:true","setStartAfter:true:function:setStartAfter:1:true:true:true:false:true:true","setEndBefore:true:function:setEndBefore:1:true:true:true:false:true:true","setEndAfter:true:function:setEndAfter:1:true:true:true:false:true:true","cloneRange:true:function:cloneRange:0:true:true:true:false:true:true","toString:true:function:toString:0:true:true:true:false:true:true","comparePoint:true:function:comparePoint:2:true:true:true:false:true:true","isPointInRange:true:function:isPointInRange:2:true:true:true:false:true:true","intersectsNode:true:function:intersectsNode:1:true:true:true:false:true:true","compareBoundaryPoints:true:function:compareBoundaryPoints:2:true:true:true:false:true:true","insertNode:true:function:insertNode:1:true:true:true:false:true:true","createContextualFragment:true:function:createContextualFragment:1:true:true:true:false:true:true","deleteContents:true:function:deleteContents:0:true:true:true:false:true:true","extractContents:true:function:extractContents:0:true:true:true:false:true:true","surroundContents:true:function:surroundContents:1:true:true:true:false:true:true","getBoundingClientRect:true:function:getBoundingClientRect:0:true:true:true:false:true:true","getClientRects:true:function:getClientRects:0:true:true:true:false:true:true","detach:true:function:detach:0:true:true:true:false:true:true"],"enumerableMethods":"setStart,setEnd,selectNodeContents,cloneContents,collapse,selectNode,setStartBefore,setStartAfter,setEndBefore,setEndAfter,cloneRange,toString,comparePoint,isPointInRange,intersectsNode,compareBoundaryPoints,insertNode,createContextualFragment,deleteContents,extractContents,surroundContents,getBoundingClientRect,getClientRects,detach","behavior":"bcd:bcd:0:true:true:DOMRect:1","afterCollapse":"true:true:1:true:1"}"#
    );
}
