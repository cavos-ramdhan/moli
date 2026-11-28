use super::*;

#[test]
fn crypto_secure_context_exposure_matches_wpt_historical_and_idl() {
    let mut non_secure_vm = new_storage_test_vm("http://example.test/");
    // Chromium WPT: WebCryptoAPI/historical.any.js plus interfaces/webcrypto.idl.
    // randomUUID(), subtle, SubtleCrypto, and CryptoKey are secure-context-only;
    // getRandomValues() remains available on ordinary HTTP origins.
    let non_secure = non_secure_vm
        .eval(
            r#"
            JSON.stringify([
              String(crypto instanceof Crypto),
              typeof crypto.getRandomValues,
              String("randomUUID" in crypto),
              typeof crypto.randomUUID,
              String("randomUUID" in Crypto.prototype),
              String("subtle" in crypto),
              typeof crypto.subtle,
              String("SubtleCrypto" in globalThis),
              typeof globalThis.SubtleCrypto,
              String("CryptoKey" in globalThis),
              typeof globalThis.CryptoKey
            ])
            "#,
        )
        .expect("non-secure WebCrypto historical probe should evaluate");
    assert_eq!(
        non_secure,
        r#"["true","function","false","undefined","false","false","undefined","false","undefined","false","undefined"]"#
    );

    let mut loopback_vm = new_storage_test_vm("http://127.0.0.1:38080/");
    let loopback = loopback_vm
        .eval(r#"String(crypto.subtle instanceof SubtleCrypto && typeof CryptoKey === "function" && typeof crypto.randomUUID === "function")"#)
        .expect("loopback WebCrypto secure-context probe should evaluate");
    assert_eq!(loopback, "true");

    let mut localhost_vm = new_storage_test_vm("http://app.localhost/");
    let localhost = localhost_vm
        .eval(r#"String(crypto.subtle instanceof SubtleCrypto && typeof CryptoKey === "function" && typeof crypto.randomUUID === "function")"#)
        .expect("localhost WebCrypto secure-context probe should evaluate");
    assert_eq!(localhost, "true");
}

#[test]
fn child_initial_about_blank_executes_dynamic_inline_script_from_parent_document() {
    let mut vm = new_storage_test_vm("https://webcrypto-context-detach.test/");

    let setup = vm
        .eval(
            r#"
            (() => {
              globalThis.__childDynamicScriptEvents = [];
              globalThis.__closeChildDynamicScriptFrame = (frame) => {
                __childDynamicScriptEvents.push("getter");
                frame.parentNode.removeChild(frame);
              };

              const frame = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(frame);

              const script = document.createElement("script");
              script.textContent = `
                top.__childDynamicScriptEvents.push(
                  "start:" + String(crypto.subtle instanceof SubtleCrypto)
                );
                const algorithm = { name: "SHA-256" };
                Object.defineProperty(algorithm, "name", {
                  get() {
                    top.__closeChildDynamicScriptFrame(frameElement);
                    return "SHA-256";
                  }
                });
                crypto.subtle.digest(algorithm, new Uint8Array());
                top.__childDynamicScriptEvents.push("after-call");
              `;
              const child = frame.contentDocument;
              child.body.appendChild(script);
              __childDynamicScriptEvents.push("returned");
              return [
                String(child.body !== null),
                String(child.getElementsByTagName("script").length),
                JSON.stringify(__childDynamicScriptEvents)
              ].join("|");
            })()
        "#,
        )
        .expect("dynamic child script setup should evaluate");
    assert_eq!(
        setup, r#"true|1|["start:true","getter","after-call","returned"]"#,
        "the child script must execute before appendChild returns, even when it removes the frame"
    );

    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval("JSON.stringify(globalThis.__childDynamicScriptEvents)")
        .expect("dynamic child script events should be readable");

    assert_eq!(result, r#"["start:true","getter","after-call","returned"]"#);
}
