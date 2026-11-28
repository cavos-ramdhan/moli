use moli_renderer_v8::test_support::PageVmFixture;

fn fixture() -> PageVmFixture {
    PageVmFixture::new_html_at(
        "https://example.test/",
        "<!doctype html><html><head></head><body></body></html>",
    )
    .unwrap()
}

fn fixture_at(url: &str) -> PageVmFixture {
    PageVmFixture::new_html_at(
        url,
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

#[test]
fn markdown_keeps_code_after_custom_element_upgrade() {
    let mut page = fixture_at("https://example.test/docs/page");
    page.eval_json(
        r#"
            document.body.innerHTML = '<h1>Files</h1><mdn-code-example id="example"><pre><code class="language-js">const file = "note.txt";\nconsole.log(file);</code></pre></mdn-code-example>';
        "#,
    )
    .unwrap();
    let before = page.render_markdown(false).unwrap();
    assert!(
        before.contains("```js\nconst file = \"note.txt\";\nconsole.log(file);\n```"),
        "{before}"
    );
    page.eval_json(
        r#"
            customElements.define('mdn-code-example', class extends HTMLElement {
                connectedCallback() {
                    this.attachShadow({mode: 'open'}).append(this.querySelector('pre'));
                }
            });
        "#,
    )
    .unwrap();
    assert_eq!(
        page.eval_json("document.querySelectorAll('pre').length")
            .unwrap(),
        "0"
    );
    let snapshot = "JSON.stringify([document.body.innerHTML, document.getElementById('example').shadowRoot.innerHTML])";
    let live = page.eval_json(snapshot).unwrap();
    for strip_css in [false, true] {
        assert_eq!(
            page.render_markdown(strip_css).unwrap(),
            before,
            "strip_css={strip_css}"
        );
        assert_eq!(
            page.eval_json(snapshot).unwrap(),
            live,
            "export must preserve the live light and shadow trees"
        );
    }
    page.eval_json(
        r#"
            document.body.innerHTML = '<p>Plain document after shadow removal</p>';
        "#,
    )
    .unwrap();
    for strip_css in [false, true] {
        assert_eq!(
            page.render_markdown(strip_css).unwrap(),
            "Plain document after shadow removal"
        );
    }
    page.close().unwrap();
}

#[test]
fn markdown_uses_slot_order_and_fallback_without_duplicate_light_content() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.body.innerHTML = `<p>Before</p><x-article id=host>
                <p>Default content</p><p slot=lead>Named content</p>
                <pre slot=unused>Unassigned code</pre>
            </x-article><p>After</p>`;
            document.getElementById('host').attachShadow({mode: 'open'}).innerHTML = `
                <h2>Shadow heading</h2>
                <slot name=lead>Wrong named fallback</slot>
                <slot>Wrong default fallback</slot>
                <slot name=absent><p>Empty slot fallback</p></slot>
                <slot name=lead><p>Second slot fallback</p></slot>`;
        "#,
    )
    .unwrap();
    let snapshot = "JSON.stringify([document.body.innerHTML, document.getElementById('host').shadowRoot.innerHTML])";
    let live = page.eval_json(snapshot).unwrap();
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        let mut previous = 0;
        for text in [
            "Before",
            "Shadow heading",
            "Named content",
            "Default content",
            "Empty slot fallback",
            "Second slot fallback",
            "After",
        ] {
            assert_eq!(output.matches(text).count(), 1, "{text}: {output}");
            let position = output.find(text).unwrap();
            assert!(position >= previous, "slot composition order: {output}");
            previous = position;
        }
        for text in [
            "Wrong named fallback",
            "Wrong default fallback",
            "Unassigned code",
        ] {
            assert!(
                !output.contains(text),
                "unrendered light/fallback content leaked: {output}"
            );
        }
        assert_eq!(page.eval_json(snapshot).unwrap(), live);
    }
    page.close().unwrap();
}

#[test]
fn markdown_reads_nested_closed_shadow_roots_and_resolves_resource_urls() {
    let mut page = fixture_at("https://example.test/docs/page");
    page.eval_json(
        r#"
            document.body.innerHTML = '<x-outer id=outer>Unassigned outer text</x-outer>';
            {
                const outer = document.getElementById('outer').attachShadow({mode: 'closed'});
                outer.innerHTML = '<section><x-inner>Unassigned inner text</x-inner></section>';
                const inner = outer.querySelector('x-inner').attachShadow({mode: 'closed'});
                inner.innerHTML = '<pre><code class=language-js>console.log("nested");</code></pre><p><a href=../reference>Reference</a></p>';
            }
        "#,
    )
    .unwrap();
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        assert!(
            output.contains("```js\nconsole.log(\"nested\");\n```"),
            "{output}"
        );
        assert_eq!(output.matches("console.log").count(), 1, "{output}");
        assert!(
            output.contains("[Reference](https://example.test/reference)"),
            "{output}"
        );
        assert!(!output.contains("Unassigned"), "{output}");
        assert_eq!(
            page.eval_json("document.getElementById('outer').shadowRoot === null")
                .unwrap(),
            "true"
        );
    }
    page.close().unwrap();
}

#[test]
fn markdown_uses_shadow_styles_and_live_host_visibility() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.body.innerHTML = '<x-example id=host></x-example><p>Outside</p>';
            document.getElementById('host').attachShadow({mode: 'open'}).innerHTML = `
                <style>.hidden { display: none }</style>
                <pre><code>Visible source</code></pre>
                <p class=hidden>Hidden shadow text</p>`;
        "#,
    )
    .unwrap();
    assert_eq!(
        page.eval_json("getComputedStyle(document.getElementById('host').shadowRoot.querySelector('.hidden')).display")
            .unwrap(),
        "none"
    );
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        assert!(output.contains("Visible source"), "{output}");
        assert!(!output.contains("Hidden shadow text"), "{output}");
    }
    page.eval_json("document.getElementById('host').style.display = 'none'")
        .unwrap();
    for strip_css in [false, true] {
        assert_eq!(page.render_markdown(strip_css).unwrap(), "Outside");
    }
    page.eval_json(
        r#"
            document.getElementById('host').style.display = 'block';
            document.getElementById('host').shadowRoot.querySelector('.hidden').style.display = 'block';
        "#,
    )
    .unwrap();
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        assert!(output.contains("Visible source"), "{output}");
        assert!(output.contains("Hidden shadow text"), "{output}");
    }
    page.close().unwrap();
}

#[test]
fn markdown_tracks_manual_slot_reassignment() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.body.innerHTML = '<x-manual id=host><pre id=source>Assigned source</pre><p>Unassigned text</p></x-manual>';
            {
                const host = document.getElementById('host');
                const root = host.attachShadow({mode: 'open', slotAssignment: 'manual'});
                root.innerHTML = '<slot id=first><p>First fallback</p></slot><slot id=second><p>Second fallback</p></slot>';
                root.getElementById('first').assign(document.getElementById('source'));
            }
        "#,
    )
    .unwrap();
    let first = page.render_markdown(false).unwrap();
    assert_eq!(first.matches("Assigned source").count(), 1, "{first}");
    assert!(first.contains("Second fallback"), "{first}");
    assert!(
        !first.contains("First fallback") && !first.contains("Unassigned text"),
        "{first}"
    );
    page.eval_json("document.getElementById('host').shadowRoot.getElementById('second').assign(document.getElementById('source'))")
        .unwrap();
    for strip_css in [false, true] {
        let output = page.render_markdown(strip_css).unwrap();
        assert_eq!(output.matches("Assigned source").count(), 1, "{output}");
        assert!(output.contains("First fallback"), "{output}");
        assert!(
            !output.contains("Second fallback") && !output.contains("Unassigned text"),
            "{output}"
        );
    }
    assert_eq!(
        page.eval_json("document.getElementById('source').parentNode.id")
            .unwrap(),
        "host"
    );
    page.close().unwrap();
}

#[test]
fn markdown_shadow_visibility_follows_slots_and_shadow_hosts() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.body.innerHTML = `<div id=host><span slot=restored style="visibility:visible">Restored</span><span><span>Inherited hidden</span></span></div><p>Outside</p>`;
            globalThis.markdownShadow = document.querySelector('#host').attachShadow({mode:'open'});
            markdownShadow.innerHTML = `<section style="display:none"><slot name=restored></slot><slot></slot></section>`;
        "#,
    )
    .unwrap();
    for strip_css in [false, true] {
        assert_eq!(page.render_markdown(strip_css).unwrap(), "Outside");
    }
    page.eval_json("markdownShadow.querySelector('section').style = 'visibility:hidden'")
        .unwrap();
    for strip_css in [false, true] {
        assert_eq!(
            page.render_markdown(strip_css).unwrap(),
            "Restored\n\nOutside"
        );
    }
    page.eval_json("document.querySelector('#host').style = 'display:none'")
        .unwrap();
    assert_eq!(page.render_markdown(false).unwrap(), "Outside");
    page.close().unwrap();
}

#[test]
fn markdown_manual_slots_preserve_order_nested_roots_and_fallback() {
    let mut page = fixture();
    page.eval_json(
        r#"
            document.body.innerHTML = `<div id=host><p id=first>First</p><p id=second>Second</p><div id=nested>Unassigned nested text</div><p>Unassigned</p></div>`;
            globalThis.markdownShadow = document.querySelector('#host').attachShadow({mode:'closed', slotAssignment:'manual'});
            markdownShadow.innerHTML = '<slot><p>Fallback</p></slot>';
            document.querySelector('#nested').attachShadow({mode:'open'}).innerHTML = '<p>Nested</p>';
            markdownShadow.querySelector('slot').assign(document.querySelector('#second'), document.querySelector('#nested'), document.querySelector('#first'));
        "#,
    )
    .unwrap();
    assert_eq!(
        page.render_markdown(false).unwrap(),
        "Second\n\nNested\n\nFirst"
    );
    page.eval_json("markdownShadow.querySelector('slot').assign(document.querySelector('#first'), document.querySelector('#second'))")
        .unwrap();
    assert_eq!(page.render_markdown(true).unwrap(), "First\n\nSecond");
    page.eval_json("markdownShadow.querySelector('slot').assign()")
        .unwrap();
    assert_eq!(page.render_markdown(false).unwrap(), "Fallback");
    page.close().unwrap();
}
