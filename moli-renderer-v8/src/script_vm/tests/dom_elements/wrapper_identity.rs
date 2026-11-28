use super::*;

#[cfg(feature = "devtools")]
#[test]
fn isolated_child_dom_wrappers_use_isolated_intrinsic_prototypes() {
    let mut vm = new_parsed_test_vm(
        "https://wrapper-isolated.test/",
        "<!doctype html><html><body></body></html>",
    );
    vm.eval(
        r#"
        globalThis.frame = document.body.appendChild(document.createElement("iframe"));
        frame.contentDocument.body.innerHTML = "<div id='shared-node'></div>";
    "#,
    )
    .expect("child document should initialize");
    let child_context_id =
        materialize_single_child_default_realm_for_test(&mut vm, "isolated wrapper setup");
    let frame_id = vm
        .child_default_frame_id_for_execution_context_id(child_context_id)
        .expect("child frame id should exist");
    let isolated_context_id = vm
        .create_isolated_world_for_frame(&frame_id, "wrapper-utility", false)
        .expect("isolated world should initialize");
    let result = vm
        .eval_in_isolated_context(
            isolated_context_id,
            r#"
        (() => {
          const element = document.getElementById("shared-node");
          const created = document.createElement("span");
          const walker = document.createTreeWalker(document, NodeFilter.SHOW_ELEMENT);
          const iterator = document.createNodeIterator(document, NodeFilter.SHOW_ELEMENT);
          const checks = {
            document: Object.getPrototypeOf(document) === HTMLDocument.prototype,
            element: Object.getPrototypeOf(element) === HTMLDivElement.prototype,
            created: Object.getPrototypeOf(created) === HTMLSpanElement.prototype,
            walker: Object.getPrototypeOf(walker) === TreeWalker.prototype,
            traversed: Object.getPrototypeOf(walker.nextNode()) === HTMLHtmlElement.prototype,
            iterator: Object.getPrototypeOf(iterator) === NodeIterator.prototype,
            iterated: Object.getPrototypeOf(iterator.nextNode()) === HTMLHtmlElement.prototype,
            attribute: Object.getPrototypeOf(document.createAttribute("test")) === Attr.prototype,
            attributeNS: Object.getPrototypeOf(document.createAttributeNS(null, "test")) === Attr.prototype,
          };
          for (const [name, passed] of Object.entries(checks)) {
            if (!passed) throw new Error(`wrong isolated-world prototype: ${name}`);
          }
          element.isolatedMarker = true;
          Object.setPrototypeOf(element, null);
          return document.getElementById("shared-node") === element &&
              Object.getPrototypeOf(element) === null;
        })()
    "#,
        )
        .expect("isolated DOM wrappers should use and preserve their own world's prototypes");
    assert_eq!(result, "true");
    assert_eq!(
        vm.eval(
            r#"
        (() => {
          const w = frame.contentWindow;
          const element = w.document.getElementById("shared-node");
          return Object.getPrototypeOf(element) === w.HTMLDivElement.prototype &&
              element.isolatedMarker === undefined;
        })()
    "#
        )
        .expect("default-world wrapper identity should remain separate"),
        "true"
    );
}
