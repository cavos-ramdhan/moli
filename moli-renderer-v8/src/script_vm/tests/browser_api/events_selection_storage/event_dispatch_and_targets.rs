use super::*;

#[test]
fn event_trusted_slot_ignores_legacy_reflection_and_spoofing() {
    let mut vm = new_storage_test_vm("https://event-trusted-private-slot.test/");

    let result = vm
        .eval(
            r#"
            (() => {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }

              const descriptorShape = (object, name) => {
                const descriptor = Object.getOwnPropertyDescriptor(object, name);
                return [
                  name,
                  typeof descriptor.get,
                  descriptor.get && descriptor.get.name,
                  descriptor.get && descriptor.get.length,
                  typeof descriptor.set,
                  descriptor.set && descriptor.set.name,
                  descriptor.set && descriptor.set.length,
                  descriptor.enumerable,
                  descriptor.configurable,
                  Object.prototype.hasOwnProperty.call(object, name)
                ].map(value => value === undefined ? "undefined" : String(value)).join(":");
              };
              const event = new Event("plain", { cancelable: true });
              const accessorDescriptors = [
                "returnValue",
                "cancelBubble",
                "isTrusted"
              ].map(name => descriptorShape(
                name === "isTrusted" ? event : Event.prototype,
                name
              ));
              const keys = Object.keys(event).join(",");
              const returnValueBefore = event.returnValue;
              event.returnValue = false;
              const returnValueAfter = event.returnValue;
              const defaultPreventedAfterReturnValue = event.defaultPrevented;
              const cancelBubbleBefore = event.cancelBubble;
              event.cancelBubble = true;
              const cancelBubbleAfter = event.cancelBubble;
              const reinitialized = new Event("before", { cancelable: true });
              reinitialized.initEvent("after", true, true);
              const reinitializedShape = {
                keys: Object.keys(reinitialized).join(","),
                accessors: [
                  "returnValue",
                  "cancelBubble",
                  "isTrusted"
                ].map(name => descriptorShape(
                  name === "isTrusted" ? reinitialized : Event.prototype,
                  name
                )),
                type: reinitialized.type,
                bubbles: reinitialized.bubbles,
                cancelable: reinitialized.cancelable,
                defaultPrevented: reinitialized.defaultPrevented,
                trusted: reinitialized.isTrusted
              };
              const plainOwnBefore = Object.getOwnPropertyNames(event).includes("__lmTrusted");
              event.__lmTrusted = true;
              const trustedGetter = Object.getOwnPropertyDescriptor(event, "isTrusted").get;
              let fakeTrusted;
              try {
                trustedGetter.call({ __lmTrusted: true });
                fakeTrusted = "none";
              } catch (error) {
                fakeTrusted = error.name;
              }

              const button = document.createElement("button");
              document.body.appendChild(button);
              button.focus();
              let trustedDispatch = null;
              button.addEventListener("keydown", dispatched => {
                const ownBefore = Object.getOwnPropertyNames(dispatched).includes("__lmTrusted");
                dispatched.__lmTrusted = false;
                trustedDispatch = {
                  ownBefore,
                  trustedAfterSpoof: dispatched.isTrusted,
                  spoofedOwnValue: dispatched.__lmTrusted
                };
              }, { once: true });
              const dispatched = __moliDispatchTrustedKey(
                "keydown",
                "Tab",
                "Tab",
                false,
                false,
                false,
                false
              );

              return JSON.stringify({
                accessorDescriptors,
                keys,
                returnValueBefore,
                returnValueAfter,
                defaultPreventedAfterReturnValue,
                cancelBubbleBefore,
                cancelBubbleAfter,
                reinitializedShape,
                plainOwnBefore,
                plainTrustedAfterSpoof: event.isTrusted,
                plainSpoofedOwnValue: event.__lmTrusted,
                fakeTrusted,
                dispatched,
                trustedDispatch
              });
            })()
            "#,
        )
        .expect("event trusted private slot spoofing probe should evaluate");

    assert_eq!(
        result,
        r#"{"accessorDescriptors":["returnValue:function:get returnValue:0:function:set returnValue:1:true:true:true","cancelBubble:function:get cancelBubble:0:function:set cancelBubble:1:true:true:true","isTrusted:function:get isTrusted:0:undefined:undefined:undefined:true:false:true"],"keys":"isTrusted","returnValueBefore":true,"returnValueAfter":false,"defaultPreventedAfterReturnValue":true,"cancelBubbleBefore":false,"cancelBubbleAfter":true,"reinitializedShape":{"keys":"isTrusted","accessors":["returnValue:function:get returnValue:0:function:set returnValue:1:true:true:true","cancelBubble:function:get cancelBubble:0:function:set cancelBubble:1:true:true:true","isTrusted:function:get isTrusted:0:undefined:undefined:undefined:true:false:true"],"type":"after","bubbles":true,"cancelable":true,"defaultPrevented":false,"trusted":false},"plainOwnBefore":false,"plainTrustedAfterSpoof":false,"plainSpoofedOwnValue":true,"fakeTrusted":"TypeError","dispatched":true,"trustedDispatch":{"ownBefore":false,"trustedAfterSpoof":true,"spoofedOwnValue":false}}"#
    );
}

#[test]
fn child_document_open_retires_window_and_document_event_callbacks() {
    let mut vm = new_storage_test_vm("https://child-document-open-event-callbacks.test/");
    vm.eval(
        r#"
        globalThis.__childDocumentOpenEventCalls = [];
        const frame = document.createElement("iframe");
        frame.srcdoc = "<!doctype html><body>child</body>";
        (document.body || document.documentElement || document).appendChild(frame);
        "queued"
        "#,
    )
    .expect("child document setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const child = document.querySelector("iframe").contentWindow;
              const oldDocument = child.document;
              child.addEventListener(
                "click",
                () => __childDocumentOpenEventCalls.push("window-listener")
              );
              child.onclick = () => __childDocumentOpenEventCalls.push("window-handler");
              oldDocument.addEventListener(
                "click",
                () => __childDocumentOpenEventCalls.push("document-listener")
              );

              child.document.open();
              child.dispatchEvent(new child.Event("click"));
              oldDocument.dispatchEvent(new child.Event("click"));
              return JSON.stringify({
                calls: __childDocumentOpenEventCalls,
                windowOnclick: child.onclick
              });
            })()
            "#,
        )
        .expect("child document.open callback retirement probe should evaluate");

    assert_eq!(result, r#"{"calls":[],"windowOnclick":null}"#);
}

#[test]
fn relative_range_boundaries_share_selection_updates() {
    let mut vm = new_parsed_test_vm(
        "https://shared-binding-regression.test/",
        "<!doctype html><body></body>",
    );
    let result = vm
        .eval(
            r#"
      (() => {
        document.body.innerHTML = '<div><i>a</i><b>b</b><em>c</em></div>';
        const parent = document.body.firstChild;
        const selection = getSelection();
        const results = [];
        for (const method of ['setStartBefore', 'setStartAfter', 'setEndBefore', 'setEndAfter']) {
          const range = document.createRange();
          range.selectNodeContents(parent);
          selection.removeAllRanges();
          selection.addRange(range);
          range[method](parent.children[1]);
          results.push(selection.anchorNode === range.startContainer,
            selection.anchorOffset === range.startOffset,
            selection.focusNode === range.endContainer,
            selection.focusOffset === range.endOffset);
        }
        return results.every(Boolean);
      })()
    "#,
        )
        .unwrap();
    assert_eq!(result, "true");
}

#[test]
fn selection_endpoints_follow_associated_live_range_mutations() {
    let mut vm = new_storage_test_vm("https://selection-live-mutations.test/");
    assert_eq!(
        vm.eval(include_str!(
            "../../../../../tests/fixtures/selection-live-range-mutations.js"
        ))
        .expect("Selection endpoints should follow their live Range"),
        ""
    );
}

#[test]
fn selection_tracks_associated_range_document_across_realms() {
    let mut vm = new_storage_test_vm("https://selection-range-owner.test/");
    assert_eq!(
        vm.eval(include_str!(
            "../../../../../tests/fixtures/selection-range-ownership.js"
        ))
        .expect("associated Range mutations should update their owning Selection"),
        ""
    );
}

#[test]
fn selection_syncs_all_associations_after_shadow_host_adoption() {
    for child_first in [false, true] {
        let mut vm = new_storage_test_vm("https://selection-range-adoption.test/");
        vm.eval(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/selection-range-adoption.js"
        )))
        .unwrap();
        let result: serde_json::Value = serde_json::from_str(
            &vm.eval(&format!(
                "JSON.stringify(adoptedSelectionAssociations({child_first}))"
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(result["cases"], 40, "{result}");
        assert_eq!(result["failures"], serde_json::json!([]), "{result}");
    }
}
