use super::*;

#[test]
fn document_has_focus_checks_every_live_ancestor_in_the_native_focus_chain() {
    let mut vm = new_storage_test_vm("https://document-focus-chain.test/");
    let result = vm.eval(r#"(() => {
        const root = document.documentElement || document.appendChild(document.createElement('html'));
        const body = document.body || root.appendChild(document.createElement('body'));
        body.innerHTML = '<input id=top><iframe id=outer></iframe>';
        const outer = document.getElementById('outer');
        const middle = outer.contentDocument;
        middle.body.innerHTML = '<input id=middle><iframe id=inner></iframe>';
        const inner = middle.getElementById('inner');
        const deep = inner.contentDocument;
        deep.body.innerHTML = '<input id=deep>';
        const state = () => [document.hasFocus(), middle.hasFocus(), deep.hasFocus()].join(',');
        const states = [state()];
        deep.getElementById('deep').focus();
        states.push(state());
        document.getElementById('top').focus();
        states.push(state());
        middle.getElementById('middle').focus();
        states.push(state());
        deep.getElementById('deep').focus();
        states.push(state());
        outer.remove();
        states.push(state());
        if (document.implementation.createHTMLDocument('').hasFocus()) throw Error('detached Document focused');
        window.checkFocusState = state;
        return states.join('|');
    })()"#).unwrap();
    assert_eq!(
        result,
        "true,false,false|true,true,true|true,false,false|true,true,false|true,true,true|true,false,false"
    );
    vm.set_document_activity(moli_page_types::DocumentActivity::new(false, true))
        .unwrap();
    assert_eq!(vm.eval("checkFocusState()").unwrap(), "false,false,false");
}
