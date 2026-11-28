use super::*;

#[test]
fn element_internals_keeps_target_element_alive_after_gc() {
    let mut vm = new_storage_test_vm("https://element-internals-gc.test/");

    let initial = vm
        .eval(
            r#"
            (() => {
              customElements.define("wpt-internals-gc", class extends HTMLElement {});
              globalThis.__heldInternals = [];
              for (let i = 0; i < 1000; i++) {
                const target = document.createElement("wpt-internals-gc");
                target.attachShadow({ mode: "open" });
                globalThis.__heldInternals.push(target.attachInternals());
              }
              return globalThis.__heldInternals.every(
                internals => internals.shadowRoot instanceof ShadowRoot
              );
            })()
            "#,
        )
        .expect("ElementInternals GC setup should evaluate");

    vm.renderer_document_isolate_ops()
        .collect_renderer_document_isolate_garbage()
        .expect("renderer isolate GC should complete");

    let after_gc = vm
        .eval(
            r#"
            globalThis.__heldInternals.every(
              internals => internals.shadowRoot instanceof ShadowRoot
            )
            "#,
        )
        .expect("ElementInternals GC probe should evaluate");

    assert_eq!(initial, "true");
    assert_eq!(after_gc, "true");
}
