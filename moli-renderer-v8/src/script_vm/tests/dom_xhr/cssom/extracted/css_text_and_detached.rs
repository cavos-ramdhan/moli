use super::*;

#[test]
fn cssom_preparsed_write_preserves_mutations_and_custom_element_observations() {
    let mut vm = new_storage_test_vm("https://cssom-preparsed-write.test/");
    assert_eq!(
        vm.eval(include_str!("cssom_preparsed_write.js"))
            .expect("CSSOM writes should preserve callback-visible state"),
        "ok"
    );
}

#[test]
fn inline_cssom_defers_text_through_style_resolution_and_observation() {
    let mut vm = new_parsed_test_vm(
        "https://deferred-inline-style.test/",
        "<!doctype html><div id='box'></div>",
    );
    let handle = vm.document_runtime.get_element_by_id("box").unwrap();

    assert_eq!(
        vm.eval(
            r#"
            const box = document.getElementById('box');
            const simple = new MutationObserver(() => {});
            simple.observe(box, {attributes:true});
            box.style.width = '10px';
            box.style.height = '20px';
            JSON.stringify([
                box.hasAttribute('style'), box.matches('[style]'), box.style.width,
                getComputedStyle(box).height,
                simple.takeRecords().map(record => record.oldValue)
            ])
        "#
        )
        .unwrap(),
        r#"[true,true,"10px","20px",[null,null]]"#,
    );
    let host = vm.context_host_weak_for_test().upgrade().unwrap();
    assert!(
        !host
            .borrow()
            .element_cssom_style(handle)
            .unwrap()
            .is_serialized()
    );
    let before_update = vm.document_runtime.dom_host().dom().clone();

    assert_eq!(
        vm.eval(r#"
            box.style.width = '12px';
            const old = new MutationObserver(() => {});
            old.observe(document.body, {subtree:true, attributeOldValue:true, attributeFilter:['style']});
            box.style.width = '14px';
            box.style.height = '22px';
            JSON.stringify([
                old.takeRecords().map(record => record.oldValue),
                simple.takeRecords().length,
                box.attributes.getNamedItem('style').value, box.style.cssText
            ])
        "#).unwrap(),
        r#"[["width: 12px; height: 20px;","width: 14px; height: 20px;"],3,"width: 14px; height: 22px;","width: 14px; height: 22px;"]"#,
    );
    assert!(
        host.borrow()
            .element_cssom_style(handle)
            .unwrap()
            .is_serialized(),
        "oldValue observation must keep the declaration on the node"
    );
    assert_eq!(
        before_update.get_attribute(handle, "style").as_deref(),
        Some("width: 10px; height: 20px;"),
    );
}

#[test]
fn inline_cssom_custom_properties_use_the_node_declaration_block() {
    let mut vm = new_parsed_test_vm(
        "https://custom-inline-style.test/",
        "<!doctype html><div id='box'></div>",
    );
    let handle = vm.document_runtime.get_element_by_id("box").unwrap();
    assert_eq!(
        vm.eval(
            r#"
            const box = document.getElementById('box');
            box.style.setProperty('--Tone', 'red', 'important');
            box.style.setProperty('--alias', 'var(--Tone)');
            box.style.width = '10px';
            JSON.stringify([
                box.style.getPropertyValue('--Tone'),
                box.style.getPropertyPriority('--Tone'),
                box.style.getPropertyValue('--tone'),
                getComputedStyle(box).getPropertyValue('--alias').trim(),
            ])
        "#
        )
        .unwrap(),
        r#"["red","important","","red"]"#,
    );
    let host = vm.context_host_weak_for_test().upgrade().unwrap();
    assert!(
        host.borrow()
            .element_inline_style_declaration_state(handle)
            .unwrap()
            .compatibility
            .is_none()
    );
    assert_eq!(
        vm.eval("box.style.removeProperty('--Tone')").unwrap(),
        "red",
    );
}
