use super::*;

#[test]
fn iframe_document_navigation_replaces_custom_elements_registry() {
    let mut vm = new_storage_test_vm("https://example.com/");

    let setup = vm
        .eval(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              const documentTarget = document.body || document.documentElement || document;
              documentTarget.appendChild(frame);
              window.__cePerDocumentFrame = frame;
              window.__cePerDocumentBefore = frame.contentWindow.customElements;
              frame.srcdoc = "<title>child</title>";
              return frame.contentWindow.customElements === window.__cePerDocumentBefore;
            })()
            "#,
        )
        .expect("iframe customElements navigation setup should evaluate");

    assert_eq!(
        setup, "true",
        "setting the first srcdoc must not eagerly replace the initial-empty LocalWindow registry"
    );
    vm.drain_pending_child_frame_work_for_test();

    let first_commit = vm
        .eval(
            r#"
            (() => {
              const frame = window.__cePerDocumentFrame;
              const childWindow = frame.contentWindow;
              const afterFirstNavigation = childWindow.customElements;
              window.__ceFirstCommittedRegistry = afterFirstNavigation;
              window.__ceRetainedChildWindow = childWindow;
              const firstNavigationReplaced =
                afterFirstNavigation !== window.__cePerDocumentBefore;
              childWindow.document.open();
              const afterOpen = childWindow.customElements === afterFirstNavigation;
              childWindow.document.close();
              frame.srcdoc = "<title>later child</title>";
              return JSON.stringify({firstNavigationReplaced, afterOpen});
            })()
            "#,
        )
        .expect("iframe customElements srcdoc result should evaluate");

    assert_eq!(
        first_commit,
        r#"{"firstNavigationReplaced":true,"afterOpen":true}"#
    );
    vm.drain_pending_child_frame_work_for_test();

    let later_navigation = vm
        .eval(
            r#"
            (() => {
              const frame = window.__cePerDocumentFrame;
              const childWindow = window.__ceRetainedChildWindow;
              const afterLaterNavigation = childWindow.customElements;
              const laterNavigationReplaced =
                afterLaterNavigation !== window.__ceFirstCommittedRegistry;
              frame.remove();
              const afterRemove = childWindow.customElements === afterLaterNavigation;
              return JSON.stringify({laterNavigationReplaced, afterRemove});
            })()
            "#,
        )
        .expect("later iframe customElements navigation result should evaluate");
    assert_eq!(
        later_navigation,
        r#"{"laterNavigationReplaced":true,"afterRemove":true}"#
    );
}

#[test]
fn scoped_registry_compaction_removes_orphaned_store() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.eval(
        r#"
        (() => {
          const registry = new CustomElementRegistry();
          class ScopedElement extends HTMLElement {}
          registry.define("wpt-scoped-compact", ScopedElement);
        })()
        "#,
    )
    .expect("scoped registry setup should evaluate");

    vm.with_default_context_scope_and_checkpoint_for_test(|_scope, host_ptr| {
        let host = unsafe { &mut *host_ptr };
        assert_eq!(
            host.scoped_custom_element_registry_wrapper_count_for_test(),
            1
        );
        assert_eq!(host.scoped_custom_elements_store_count_for_test(), 1);

        host.remove_scoped_custom_element_registry_wrapper_for_test(1);
        host.compact_scoped_custom_element_registry_wrappers_for_test();

        assert_eq!(
            host.scoped_custom_element_registry_wrapper_count_for_test(),
            0
        );
        assert_eq!(host.scoped_custom_elements_store_count_for_test(), 0);
        Ok(())
    })
    .expect("scoped registry compaction probe should run");
}

#[test]
fn scoped_registry_lookup_cleanup_removes_orphaned_store() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.eval(
        r#"
        (() => {
          const registry = new CustomElementRegistry();
          class ScopedElement extends HTMLElement {}
          registry.define("wpt-scoped-lookup", ScopedElement);
        })()
        "#,
    )
    .expect("scoped registry setup should evaluate");

    vm.with_default_context_scope_and_checkpoint_for_test(|scope, host_ptr| {
        let host = unsafe { &mut *host_ptr };
        assert_eq!(
            host.scoped_custom_element_registry_wrapper_count_for_test(),
            1
        );
        assert_eq!(host.scoped_custom_elements_store_count_for_test(), 1);

        host.remove_scoped_custom_element_registry_wrapper_for_test(1);
        assert!(
            host.custom_element_registry_object_for_key(scope, CustomElementRegistryKey::Scoped(1))
                .is_none()
        );

        assert_eq!(
            host.scoped_custom_element_registry_wrapper_count_for_test(),
            0
        );
        assert_eq!(host.scoped_custom_elements_store_count_for_test(), 0);
        Ok(())
    })
    .expect("scoped registry lookup cleanup probe should run");
}
