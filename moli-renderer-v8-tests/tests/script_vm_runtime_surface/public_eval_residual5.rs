use super::*;

mod browser_api_misc_extracted_script_security {
    use super::*;

    #[test]
    fn webassembly_compile_obeys_document_csp_wasm_eval() {
        let mut vm = new_storage_test_vm("https://wasm-csp.test/");
        let result = vm
            .eval_json(
                r#"
                (() => {
                  const meta = document.createElement("meta");
                  meta.setAttribute("http-equiv", "Content-Security-Policy");
                  meta.setAttribute("content", "script-src 'self' 'unsafe-inline'");
                  (document.head || document.documentElement || document).appendChild(meta);

                  const events = [];
                  self.addEventListener("securitypolicyviolation", event => {
                    events.push([
                      event.violatedDirective,
                      event.effectiveDirective,
                      event.originalPolicy,
                      event.blockedURI,
                      event instanceof SecurityPolicyViolationEvent
                    ].join("|"));
                  });

                  const bytes = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
                  let thrown = "none";
                  try {
                    new WebAssembly.Module(bytes);
                  } catch (error) {
                    thrown = [
                      error && error.constructor && error.constructor.name,
                      error instanceof WebAssembly.CompileError
                    ].join("|");
                  }
                  globalThis.__wasmCspCompileResult = { thrown, events };
                  return "queued";
                })()
                "#,
            )
            .expect("wasm CSP compile probe should evaluate");

        assert_eq!(result, "queued");
        assert_eq!(vm.drain_content_security_policy_violation_tasks(), 1);
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__wasmCspCompileResult)")
                .expect("queued wasm CSP violation should be observable"),
            r#"{"thrown":"CompileError|true","events":["script-src|script-src|script-src 'self' 'unsafe-inline'|wasm-eval|true"]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn document_csp_violation_event_survives_mutated_event_globals() {
        let mut vm = new_storage_test_vm("https://wasm-csp-mutated-event.test/");
        let result = vm
            .eval_json(
                r#"
                (() => {
                  const getBlockedURI = Object.getOwnPropertyDescriptor(SecurityPolicyViolationEvent.prototype, "blockedURI").get;
                  self.Event = null;
                  Object.defineProperty(SecurityPolicyViolationEvent.prototype, "blockedURI", {
                    value: "prototype-blocked-uri",
                    writable: false,
                    configurable: true
                  });

                  const meta = document.createElement("meta");
                  meta.setAttribute("http-equiv", "Content-Security-Policy");
                  meta.setAttribute("content", "script-src 'self' 'unsafe-inline'");
                  (document.head || document.documentElement || document).appendChild(meta);

                  const events = [];
                  self.addEventListener("securitypolicyviolation", event => {
                    events.push({
                      type: event.type,
                      blockedURI: getBlockedURI.call(event),
                      publicBlockedURI: event.blockedURI,
                      bubbles: event.bubbles,
                      cancelable: event.cancelable,
                      composed: event.composed,
                      effectiveDirective: event.effectiveDirective,
                      disposition: event.disposition,
                      instance: event instanceof SecurityPolicyViolationEvent
                    });
                  });

                  const bytes = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
                  let thrown = "none";
                  try {
                    new WebAssembly.Module(bytes);
                  } catch (error) {
                    thrown = error && error.constructor && error.constructor.name;
                  }
                  globalThis.__mutatedEventCspResult = { thrown, events };
                  return "queued";
                })()
                "#,
            )
            .expect("document CSP mutated event probe should evaluate");

        assert_eq!(result, "queued");
        assert_eq!(vm.drain_content_security_policy_violation_tasks(), 1);
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__mutatedEventCspResult)")
                .expect("queued CSP event should survive mutated event globals"),
            r#"{"thrown":"CompileError","events":[{"type":"securitypolicyviolation","blockedURI":"wasm-eval","publicBlockedURI":"prototype-blocked-uri","bubbles":true,"cancelable":false,"composed":true,"effectiveDirective":"script-src","disposition":"enforce","instance":true}]}"#
        );

        vm.close().unwrap();
    }
}
