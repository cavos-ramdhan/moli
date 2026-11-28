use super::*;

#[test]
fn fragment_html_skips_redundant_default_registry_associations() {
    let mut vm = new_storage_test_vm("https://example.com/");

    let setup = vm
        .eval(
            r#"
            (() => {
              const container = document.createElement("div");
              window.__moliDefaultRegistryContainer = container;
              return container.customElementRegistry === customElements;
            })()
            "#,
        )
        .expect("default registry fragment setup should evaluate");
    assert_eq!(setup, "true");
    let associations_before = vm.custom_element_registry_association_count_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const container = window.__moliDefaultRegistryContainer;
              container.innerHTML = "<div></div>".repeat(128);
              return [
                container.children.length,
                Array.from(container.children).every(
                  child => child.customElementRegistry === customElements
                )
              ].join("|");
            })()
            "#,
        )
        .expect("default registry fragment should evaluate");

    assert_eq!(result, "128|true");
    assert_eq!(
        vm.custom_element_registry_association_count_for_test(),
        associations_before,
        "fragment roots using their owner document's default registry should not need explicit associations"
    );
}

#[test]
fn custom_element_registry_associations_survive_with_retained_detached_nodes() {
    let mut vm = new_storage_test_vm("https://example.com/");
    let initial_associations = vm.custom_element_registry_association_count_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              const documentTarget = document.body || document.documentElement || document;
              documentTarget.appendChild(frame);
              const frameTarget = frame.contentDocument.body ||
                frame.contentDocument.appendChild(frame.contentDocument.createElement("body"));

              const adopted = frame.contentDocument.createElement(
                "div",
                { customElementRegistry: null }
              );
              frameTarget.appendChild(adopted);
              window.__moliRegistryCleanupFrame = frame;
              window.__moliRegistryCleanupAdopted = adopted;
              return adopted.customElementRegistry === null;
            })()
            "#,
        )
        .expect("custom element registry child teardown setup should evaluate");

    assert_eq!(result, "true");
    assert!(
        vm.custom_element_registry_association_count_for_test() > initial_associations,
        "child document element should create an explicit registry association"
    );

    let retained_registry = vm
        .eval(
            r#"
            (() => {
              const frame = window.__moliRegistryCleanupFrame;
              frame.parentNode.removeChild(frame);
              return window.__moliRegistryCleanupAdopted.customElementRegistry === null;
            })()
            "#,
        )
        .expect("custom element registry child teardown removal should evaluate");

    assert_eq!(retained_registry, "true");

    assert_eq!(
        vm.custom_element_registry_association_count_for_test(),
        initial_associations + 2,
        "the detached document registry and retained element's explicit null registry must survive"
    );
}
