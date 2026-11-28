use super::*;

#[test]
fn window_identifier_in_domcontentloaded_listener_still_resolves_to_global_this() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        if (!document.documentElement) {
            const html = document.createElement("html");
            document.appendChild(html);
        }
        if (!document.body) {
            const body = document.createElement("body");
            document.documentElement.appendChild(body);
        }
        for (const id of ["window", "self", "top", "parent", "frames"]) {
            const node = document.createElement("div");
            node.id = id;
            document.body.appendChild(node);
        }
        document.addEventListener("DOMContentLoaded", function onReady() {
            window.__domcontentloadedWindowProbe = [
                window === globalThis,
                self === globalThis,
                top === globalThis,
                parent === globalThis,
                frames === globalThis,
                typeof window.addEventListener,
                typeof window.removeEventListener,
                typeof window.dispatchEvent
            ].join("|");
            window.removeEventListener("error", onReady);
        });
        "#,
        None,
    )
    .expect("listener registration should succeed");

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded dispatch should succeed");

    let result = vm
        .eval("window.__domcontentloadedWindowProbe")
        .expect("DOMContentLoaded listener probe should be readable");

    assert_eq!(
        result,
        "true|true|true|true|true|function|function|function"
    );
}
#[test]
fn assigning_window_does_not_replace_legacy_unforgeable_window_alias() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        window = { hacked: true };
        "#,
        None,
    )
    .expect("assigning window should not throw");

    let result = vm
        .eval(
            r##"
            [
                window === globalThis,
                typeof window.addEventListener,
                typeof window.removeEventListener,
                window.hacked === true
            ].join("|")
            "##,
        )
        .expect("window alias probe should evaluate");

    assert_eq!(result, "true|function|function|false");
}
#[test]
fn assigning_replaceable_window_aliases_shadows_self_parent_and_frames_only() {
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        self = { hacked: true };
        parent = { hacked: true };
        frames = { hacked: true };
        "#,
        None,
    )
    .expect("assigning replaceable aliases should not throw");

    let result = vm
        .eval(
            r#"
            [
                self === globalThis,
                parent === globalThis,
                frames === globalThis,
                self.hacked === true,
                parent.hacked === true,
                frames.hacked === true,
                Object.getOwnPropertyDescriptor(globalThis, "self")?.configurable === true,
                Object.getOwnPropertyDescriptor(globalThis, "parent")?.configurable === true,
                Object.getOwnPropertyDescriptor(globalThis, "frames")?.configurable === true
            ].join("|")
            "#,
        )
        .expect("replaceable alias reassignment probe should evaluate");

    assert_eq!(result, "false|false|false|true|true|true|true|true|true");
}

#[test]
fn window_and_visual_viewport_follow_renderer_viewport_surface_changes() {
    let mut vm = new_storage_test_vm("https://window-live-viewport-surface.test/");
    let surface = |inner_width, inner_height| crate::protocol_types::ViewportSurface {
        inner_width,
        inner_height,
        outer_width: inner_width,
        outer_height: inner_height,
        device_pixel_ratio: 1.0,
        screen_width: 1920,
        screen_height: 1080,
        screen_avail_width: 1920,
        screen_avail_height: 1040,

        ..Default::default()
    };

    vm.set_viewport_surface(Some(surface(800, 600)))
        .expect("initial viewport surface should update");
    let initial = vm
        .eval(
            r#"
            (() => {
              globalThis.__cachedVisualViewport = window.visualViewport;
              return JSON.stringify({
                innerWidth,
                innerHeight,
                visualWidth: __cachedVisualViewport.width,
                visualHeight: __cachedVisualViewport.height
              });
            })()
            "#,
        )
        .expect("initial viewport dimensions should evaluate");
    assert_eq!(
        initial,
        r#"{"innerWidth":800,"innerHeight":600,"visualWidth":800,"visualHeight":600}"#
    );

    vm.set_viewport_surface(Some(surface(1024, 768)))
        .expect("replacement viewport surface should update");
    let updated = vm
        .eval(
            r#"
            JSON.stringify({
              innerWidth,
              innerHeight,
              sameVisualViewport: visualViewport === __cachedVisualViewport,
              visualWidth: visualViewport.width,
              visualHeight: visualViewport.height
            })
            "#,
        )
        .expect("updated viewport dimensions should evaluate");
    assert_eq!(
        updated,
        r#"{"innerWidth":1024,"innerHeight":768,"sameVisualViewport":true,"visualWidth":1024,"visualHeight":768}"#
    );

    vm.set_viewport_surface(None)
        .expect("cleared viewport surface should update");
    let restored = vm
        .eval(
            r#"
            JSON.stringify({
              innerWidth,
              innerHeight,
              sameVisualViewport: visualViewport === __cachedVisualViewport,
              visualWidth: visualViewport.width,
              visualHeight: visualViewport.height
            })
            "#,
        )
        .expect("restored viewport dimensions should evaluate");
    assert_eq!(
        restored,
        r#"{"innerWidth":1920,"innerHeight":1080,"sameVisualViewport":true,"visualWidth":1920,"visualHeight":1080}"#
    );
}

#[test]
fn window_is_secure_context_reflects_document_trustworthiness() {
    for (url, expected) in [
        ("http://insecure-context.test/", "boolean|false"),
        ("https://secure-context.test/", "boolean|true"),
        ("http://localhost/", "boolean|true"),
    ] {
        let mut vm = new_storage_test_vm(url);
        assert_eq!(
            vm.eval("`${typeof isSecureContext}|${isSecureContext}`")
                .expect("isSecureContext probe should evaluate"),
            expected,
            "unexpected secure-context signal for {url}"
        );
    }
}
