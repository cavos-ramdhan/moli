use super::*;

#[test]
fn form_named_lookup_checks_only_index_candidates_and_existence_stops_early() {
    use crate::native_bridge::element::take_form_lookup_work_for_test;
    let mut vm = new_parsed_test_vm(
        "https://form-index-work.test/",
        "<!doctype html><body></body>",
    );
    vm.exec(
        r#"
        globalThis.indexForm = document.body.appendChild(document.createElement('form'));
        globalThis.firstIndexed = indexForm.appendChild(document.createElement('input'));
        firstIndexed.id = firstIndexed.name = 'indexedGroup';
        for (let i = 0; i < 63; ++i) {
          indexForm.appendChild(document.createElement('input')).name = 'indexedGroup';
        }
        globalThis.otherForm = document.body.appendChild(document.createElement('form'));
        otherForm.appendChild(document.createElement('input')).name = 'otherOnly';
        for (let i = 0; i < 512; ++i) {
          const div = document.body.appendChild(document.createElement('div'));
          div.innerHTML = '<span></span><input name="unrelated">';
        }
        indexForm.absentPrimeKey;
    "#,
        None,
    )
    .unwrap();
    take_form_lookup_work_for_test();
    assert_eq!(vm.eval("'indexedGroup' in indexForm").unwrap(), "true");
    let work = take_form_lookup_work_for_test();
    assert_eq!(work.inspected_nodes, 1);
    assert_eq!((work.traversals, work.enumerations), (0, 0));
    assert_eq!(
        vm.eval("indexForm.otherOnly === undefined").unwrap(),
        "true"
    );
    let work = take_form_lookup_work_for_test();
    assert_eq!(work.inspected_nodes, 1);
    assert_eq!((work.traversals, work.enumerations), (0, 0));
    assert_eq!(
        vm.eval("globalThis.indexedList = indexForm.indexedGroup; true")
            .unwrap(),
        "true"
    );
    let work = take_form_lookup_work_for_test();
    assert_eq!(
        work.inspected_nodes, 64,
        "id/name duplicates must be inspected once"
    );
    assert_eq!((work.traversals, work.enumerations), (0, 0));
    assert_eq!(vm.eval("indexedList.length").unwrap(), "64");
    let work = take_form_lookup_work_for_test();
    assert_eq!(
        work.inspected_nodes, 64,
        "live list evaluation must also use candidates"
    );
    assert_eq!(work.traversals, 0);
}

#[test]
fn form_named_lookup_misses_do_not_enumerate_or_traverse_controls() {
    let mut vm = new_parsed_test_vm(
        "https://form-lookup-work.test/",
        "<!doctype html><html><body></body></html>",
    );
    vm.exec(
        r#"
      globalThis.lookupForms = [];
      for (let i = 0; i < 32; ++i) {
        const form = document.body.appendChild(document.createElement('form'));
        form.innerHTML = '<input name="present"><div><span>text</span></div>';
        lookupForms.push(form);
      }
      lookupForms[0].absentLookupKey;
    "#,
        None,
    )
    .expect("prepare named lookup workload");
    crate::native_bridge::element::take_form_lookup_work_for_test();
    let result = vm
        .eval(
            r#"
      (() => {
        for (const form of lookupForms) {
          for (let i = 0; i < 8; ++i) {
            if (form.absentLookupKey !== undefined) throw Error('getter');
            if ('absentLookupKey' in form) throw Error('query');
            if (Object.getOwnPropertyDescriptor(form, 'absentLookupKey') !== undefined)
              throw Error('descriptor');
          }
        }
        return 'ok';
      })()
    "#,
        )
        .expect("misses should preserve ordinary property semantics");
    assert_eq!(result, "ok");
    assert_eq!(
        crate::native_bridge::element::take_form_lookup_work_for_test(),
        Default::default()
    );

    // Positive control: the counter must observe real supported-property work.
    assert_eq!(vm.eval("lookupForms[0].present.tagName").unwrap(), "INPUT");
    let work = crate::native_bridge::element::take_form_lookup_work_for_test();
    assert!(work.inspected_nodes > 0);
    assert_eq!(work.traversals, 0);
    assert_eq!(work.enumerations, 0);
    vm.eval("Object.getOwnPropertyNames(lookupForms[0]).length")
        .unwrap();
    let work = crate::native_bridge::element::take_form_lookup_work_for_test();
    assert!(work.enumerations > 0);
    assert!(work.traversals > 0);
    assert!(work.inspected_nodes > 0);
}
