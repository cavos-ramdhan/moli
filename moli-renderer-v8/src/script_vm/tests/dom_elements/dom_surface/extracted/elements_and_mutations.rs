use super::*;

#[test]
fn assigning_top_does_not_replace_legacy_unforgeable_top_alias() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        top = { hacked: true };
        "#,
        None,
    )
    .expect("assigning top should not throw");

    let result = vm
        .eval(
            r#"
            [
                top === globalThis,
                top.hacked === true,
                Object.getOwnPropertyDescriptor(globalThis, "top")?.configurable === false
            ].join("|")
            "#,
        )
        .expect("top alias probe should evaluate");

    assert_eq!(result, "true|false|true");
}
#[test]
fn top_level_var_parent_can_replace_global_alias() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        var parent = document.createElement("div");
        parent.id = "shadow-parent";
        globalThis.__varParentProbe = [parent.id, typeof parent.appendChild].join("|");
        "#,
        None,
    )
    .expect("top-level var parent should replace the global alias");

    let result = vm
        .eval("globalThis.__varParentProbe")
        .expect("var parent probe should evaluate");

    assert_eq!(result, "shadow-parent|function");
}
#[test]
fn assigning_document_does_not_replace_legacy_unforgeable_document_alias() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        document = { hacked: true };
        "#,
        None,
    )
    .expect("assigning document should not throw");

    let result = vm
        .eval(
            r#"
            [
                document === globalThis.document,
                typeof document.createElement,
                document.hacked === true
            ].join("|")
            "#,
        )
        .expect("document alias reassignment probe should evaluate");

    assert_eq!(result, "true|function|false");
}
