use super::*;

#[test]
fn input_event_node_dispatch_releases_ranges_after_all_listeners() {
    let mut vm = new_storage_html_test_vm("https://input-range-dispatch.test/");
    assert_eq!(
        vm.eval_json(include_str!("fixtures/input-range-dispatch.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}

#[test]
fn input_event_live_ranges_validate_and_normalize_native_boundaries() {
    let mut vm = new_storage_html_test_vm("https://input-range-boundaries.test/");
    assert_eq!(
        vm.eval_json(include_str!("fixtures/input-range-boundaries.js"))
            .unwrap(),
        "true"
    );
    vm.close().unwrap();
}

#[test]
fn input_and_touch_dictionaries_convert_before_native_sequences_and_range_state() {
    let mut vm = new_storage_html_test_vm("https://input-touch-dictionary.test/");
    assert_eq!(
        vm.eval_json(include_str!("fixtures/input-touch-dictionary.js"))
            .unwrap(),
        "true"
    );
    assert_eq!(vm.eval_json(r#"(() => {
        const raw = '\ud800\0\udc00';
        if (new InputEvent('audit', {inputType: raw}).inputType !== raw) throw Error('legacy inputType UTF16');
        for (const sentinel of [{}, null, undefined, 7]) {
            const reads = [];
            let caught = Symbol();
            try {new CapturedMouseEvent('audit', {
                get bubbles() {reads.push('bubbles');return false;},
                get cancelable() {reads.push('cancelable');return false;},
                get composed() {reads.push('composed');return false;},
                get surfaceX() {reads.push('surfaceX');throw sentinel;},
                get surfaceY() {throw Error('must stop');}
            });} catch(e) {caught=e;}
            if (caught !== sentinel || reads.join() !== 'bubbles,cancelable,composed,surfaceX') throw Error('CapturedMouse abrupt completion');
        }
        return true;
    })()"#).unwrap(), "true");
    vm.close().unwrap();
}
