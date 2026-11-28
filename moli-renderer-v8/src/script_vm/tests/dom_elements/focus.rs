use super::*;

#[test]
fn editing_focus_skips_hidden_text_and_empty_markup_but_stops_before_noneditable_content() {
    for (prefix, at_host) in [
        ("<span style='display:none'>hidden</span>", false),
        ("<span style='visibility:hidden'>hidden</span>", false),
        (
            "<span style='display:block;content-visibility:hidden'>hidden</span>",
            false,
        ),
        ("<span inert>hidden</span>", true),
        ("<span></span>", false),
        ("<!--comment-->", false),
        ("<span contenteditable=false>skip</span>", true),
        ("<br>", true),
    ] {
        let mut vm = new_rendered_test_vm(
            "https://example.com/",
            &format!("<!doctype html><div id=editor contenteditable>{prefix}visible</div>"),
        );
        assert_eq!(vm.eval(&format!(r#"(() => {{
            const e=document.getElementById('editor');e.focus();const s=getSelection();
            return String(s.anchorNode===({at_host}?e:e.lastChild) && s.anchorOffset===0 && s.isCollapsed);
        }})()"#)).unwrap(), "true", "{prefix}");
    }
}
