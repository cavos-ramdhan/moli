use moli_renderer_v8::test_support::PageVmFixture;

fn fixture() -> PageVmFixture {
    PageVmFixture::new_html_at(
        "https://example.test/",
        "<!doctype html><html><head></head><body></body></html>",
    )
    .unwrap()
}

#[test]
fn markdown_content_visibility_excludes_locked_contents() {
    let mut page = fixture();
    page.eval_json("document.head.innerHTML = '<style>.locked{content-visibility:hidden}</style>'")
        .unwrap();
    for (source, expected) in [
        (
            "<div class=locked>Hidden text<p>Hidden child</p></div><p>Visible article</p>",
            "Visible article",
        ),
        (
            "<div class=locked><p style='content-visibility:visible'>Still locked</p></div><p>Visible article</p>",
            "Visible article",
        ),
        ("<span class=locked>Inline content</span>", "Inline content"),
        (
            "<div class=locked style='display:contents'>Contents content</div>",
            "Contents content",
        ),
        (
            "<div style='content-visibility:auto'>Auto content</div>",
            "Auto content",
        ),
        (
            "<div class=locked style='display:inline-block'><span>Hidden atomic content</span></div><p>Visible article</p>",
            "Visible article",
        ),
        (
            "<pre class=locked><code>Hidden source</code></pre><p>Visible article</p>",
            "Visible article",
        ),
        (
            "<table><tr><th>A</th><th>B</th><th>C</th></tr><tr><td>Left</td><td class=locked>Hidden cell</td><td>Right</td></tr></table>",
            "| A | B | C |\n| --- | --- | --- |\n| Left |  | Right |",
        ),
    ] {
        page.eval_json(&format!(
            "document.body.innerHTML = {}",
            serde_json::to_string(source).unwrap()
        ))
        .unwrap();
        for strip_css in [false, true] {
            assert_eq!(
                page.render_markdown(strip_css).unwrap(),
                expected,
                "{source}; strip_css={strip_css}"
            );
        }
    }
    page.close().unwrap();
}

#[test]
fn markdown_content_visibility_retains_disclosure_and_source_exceptions() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.head.innerHTML = '<style>.locked{content-visibility:hidden}</style>';
            document.body.innerHTML = `
                <section role=tabpanel class=locked>Tab content</section>
                <div hidden=until-found>Searchable content</div>
                <details><summary>Summary</summary>Native disclosure</details>
                <button aria-expanded=false aria-controls=more>More</button>
                <section id=more class=locked>Controlled disclosure</section>
                <div class=locked>Hidden ancestor text<div><section role=tabpanel>Nested panel</section></div><p>Hidden sibling</p></div>
                <pre><code>Source before<span class=locked style='display:block'>Collapsed source</span>Source after</code></pre>`;
        "#,
    )
    .unwrap();
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        for kept in [
            "Tab content",
            "Searchable content",
            "Native disclosure",
            "Controlled disclosure",
            "Nested panel",
            "Source before",
            "Collapsed source",
            "Source after",
        ] {
            assert!(
                output.contains(kept),
                "missing {kept}; strip_css={strip_css}: {output}"
            );
        }
        for omitted in ["Hidden ancestor text", "Hidden sibling"] {
            assert!(
                !output.contains(omitted),
                "leaked {omitted}; strip_css={strip_css}: {output}"
            );
        }
    }
    page.close().unwrap();
}

#[test]
fn markdown_popup_controllers_do_not_recover_hidden_sections() {
    let mut page = fixture();
    for (popup, recover) in [
        ("true", false),
        ("menu", false),
        ("listbox", false),
        ("tree", false),
        ("grid", false),
        ("dialog", false),
        ("false", true),
        ("", true),
        ("invalid", true),
    ] {
        let source = format!(
            "<button aria-expanded=false aria-haspopup='{popup}' aria-controls=panel>Open</button><section id=panel style='display:none'>Controlled content</section><p>Visible article</p>"
        );
        page.eval_json(&format!(
            "document.body.innerHTML = {}",
            serde_json::to_string(&source).unwrap()
        ))
        .unwrap();
        for strip_css in [false, true] {
            let output = page.render_markdown(strip_css).unwrap();
            assert_eq!(
                output.contains("Controlled content"),
                recover,
                "aria-haspopup={popup}; strip_css={strip_css}: {output}"
            );
            assert!(output.contains("Visible article"), "{output}");
        }
        page.eval_json("document.getElementById('panel').style.display = 'block'")
            .unwrap();
        assert!(
            page.render_markdown(false)
                .unwrap()
                .contains("Controlled content"),
            "visible popup content should remain readable"
        );
    }
    page.close().unwrap();
}

#[test]
fn markdown_preserves_large_json_in_visible_source() {
    let mut page = fixture();
    let payload = format!(r#"{{"value":"{}"}}"#, "a".repeat(600));
    for hidden in ["hidden", "style='display:none'"] {
        let source = format!(
            "<pre><code>before\n<span {hidden}>{payload}</span>\nafter</code></pre><div hidden>{payload}</div>"
        );
        page.eval_json(&format!(
            "document.body.innerHTML = {}",
            serde_json::to_string(&source).unwrap()
        ))
        .unwrap();
        for strip_css in [false, true] {
            let output = page.render_markdown(strip_css).unwrap();
            assert!(
                output.contains(&format!("before\n{payload}\nafter")),
                "source was changed; {hidden}; strip_css={strip_css}: {output}"
            );
            assert_eq!(
                output.matches(&payload).count(),
                1,
                "ordinary hidden state must remain omitted: {output}"
            );
        }
    }
    page.close().unwrap();
}
