use super::*;

#[test]
fn crypto_subtle_algorithm_normalization_survives_child_context_detach() {
    let mut vm = new_parsed_test_vm(
        "https://webcrypto-context-detach.test/",
        "<!doctype html><html><body></body></html>",
    );

    vm.eval(
        r#"
            (() => {
              const makeFrame = (label, body) => {
                const frame = document.createElement("iframe");
                frame.srcdoc = `<!doctype html><script>
                  function closeOnAccess(object, key) {
                    const value = object[key];
                    Object.defineProperty(object, key, {
                      get() {
                        parent.document.body.removeChild(parent.__cryptoDetachFrame);
                        return value;
                      }
                    });
                  }
                  async function run() {
                    ${body}
                  }
                <\/script>`;
                document.body.appendChild(frame);
                return { label, frame };
              };

              globalThis.__cryptoDetachFrames = [
                makeFrame("digest", `
                  const algorithm = { name: "SHA-256" };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.digest(algorithm, new Uint8Array());
                `),
                makeFrame("generateKey", `
                  const algorithm = { name: "AES-GCM", length: 128 };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.generateKey(algorithm, true, ["encrypt"]);
                `),
                makeFrame("importKey", `
                  const algorithm = { name: "AES-GCM" };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.importKey(
                    "raw",
                    new Uint8Array(16),
                    algorithm,
                    true,
                    ["encrypt"]
                  );
                `),
                makeFrame("sign", `
                  const key = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    { name: "HMAC", hash: "SHA-256" },
                    true,
                    ["sign"]
                  );
                  const algorithm = { name: "HMAC" };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.sign(algorithm, key, new Uint8Array([5]));
                `),
                makeFrame("verify", `
                  const key = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    { name: "HMAC", hash: "SHA-256" },
                    true,
                    ["sign", "verify"]
                  );
                  const data = new Uint8Array([5]);
                  const signature = await crypto.subtle.sign("HMAC", key, data);
                  const algorithm = { name: "HMAC" };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.verify(algorithm, key, signature, data);
                `),
                makeFrame("deriveBits", `
                  const baseKey = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    "HKDF",
                    false,
                    ["deriveBits"]
                  );
                  const algorithm = {
                    name: "HKDF",
                    hash: "SHA-256",
                    salt: new Uint8Array([9]),
                    info: new Uint8Array([10])
                  };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.deriveBits(algorithm, baseKey, 128);
                `),
                makeFrame("deriveKey", `
                  const baseKey = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    "HKDF",
                    false,
                    ["deriveKey"]
                  );
                  const algorithm = {
                    name: "HKDF",
                    hash: "SHA-256",
                    salt: new Uint8Array([9]),
                    info: new Uint8Array([10])
                  };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.deriveKey(
                    algorithm,
                    baseKey,
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["encrypt"]
                  );
                `),
                makeFrame("deriveKeyTarget", `
                  const baseKey = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    "HKDF",
                    false,
                    ["deriveKey"]
                  );
                  const derivedAlgorithm = { name: "AES-GCM", length: 128 };
                  closeOnAccess(derivedAlgorithm, "name");
                  return crypto.subtle.deriveKey(
                    {
                      name: "HKDF",
                      hash: "SHA-256",
                      salt: new Uint8Array([9]),
                      info: new Uint8Array([10])
                    },
                    baseKey,
                    derivedAlgorithm,
                    true,
                    ["encrypt"]
                  );
                `),
                makeFrame("encrypt", `
                  const key = await crypto.subtle.generateKey(
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["encrypt"]
                  );
                  const algorithm = { name: "AES-GCM", iv: new Uint8Array(12) };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.encrypt(algorithm, key, new Uint8Array());
                `),
                makeFrame("decrypt", `
                  const key = await crypto.subtle.generateKey(
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["decrypt"]
                  );
                  const algorithm = { name: "AES-GCM", iv: new Uint8Array(12) };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.decrypt(algorithm, key, new Uint8Array());
                `),
                makeFrame("wrapKey", `
                  const key = await crypto.subtle.importKey(
                    "raw",
                    new Uint8Array([1, 2, 3, 4]),
                    { name: "HMAC", hash: "SHA-256" },
                    true,
                    ["sign"]
                  );
                  const wrappingKey = await crypto.subtle.generateKey(
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["wrapKey"]
                  );
                  const algorithm = { name: "AES-GCM", iv: new Uint8Array(12) };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.wrapKey("raw", key, wrappingKey, algorithm);
                `),
                makeFrame("unwrapKey", `
                  const unwrappingKey = await crypto.subtle.generateKey(
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["unwrapKey"]
                  );
                  const algorithm = { name: "AES-GCM", iv: new Uint8Array(12) };
                  closeOnAccess(algorithm, "name");
                  return crypto.subtle.unwrapKey(
                    "raw",
                    new Uint8Array(),
                    unwrappingKey,
                    algorithm,
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["encrypt"]
                  );
                `),
                makeFrame("unwrapKeyTarget", `
                  const unwrappingKey = await crypto.subtle.generateKey(
                    { name: "AES-GCM", length: 128 },
                    true,
                    ["unwrapKey"]
                  );
                  const keyAlgorithm = { name: "AES-GCM", length: 128 };
                  closeOnAccess(keyAlgorithm, "name");
                  return crypto.subtle.unwrapKey(
                    "raw",
                    new Uint8Array(),
                    unwrappingKey,
                    { name: "AES-GCM", iv: new Uint8Array(12) },
                    keyAlgorithm,
                    true,
                    ["encrypt"]
                  );
                `)
              ];
            })()
            "#,
    )
    .expect("crypto subtle detached context normalization setup should evaluate");
    let ready_count_expression = "String(globalThis.__cryptoDetachFrames.filter(({ frame }) => typeof frame.contentWindow.run === 'function').length)";
    for _ in 0..128 {
        if vm
            .eval(ready_count_expression)
            .expect("WebCrypto child-realm readiness should evaluate")
            == "13"
        {
            break;
        }
        let progressed = crate::script_vm::expect_ready_child_frame_owner_source_future_for_test(
            vm.run_next_child_frame_semantic_turn_for_test(),
        )
        .is_some();
        assert!(
            progressed,
            "WebCrypto child realms should have a runnable production owner source"
        );
    }
    assert_eq!(
        vm.eval(ready_count_expression)
            .expect("final WebCrypto child-realm readiness should evaluate"),
        "13",
        "all WebCrypto context-detach child realms should materialize"
    );

    vm.eval(
        r#"
            (() => {
              globalThis.__cryptoDetachResults = ["pending"];
              const runFrame = async ({ label, frame }) => {
                globalThis.__cryptoDetachFrame = frame;
                const child = frame.contentWindow;
                let outcome = "not-called";
                try {
                  const value = child.run();
                  if (value && typeof value.then === "function") {
                    outcome = "promise";
                    await value.catch(() => {});
                  } else {
                    outcome = String(value);
                  }
                } catch (error) {
                  outcome = error.name;
                }
                const detached = frame.contentWindow === null;
                delete globalThis.__cryptoDetachFrame;
                if (frame.parentNode) {
                  frame.remove();
                }
                return `${label}:${detached}:${outcome}`;
              };

              // Chromium WPT: WebCryptoAPI/algorithm-discards-context. The
              // algorithm.name getter can detach its originating child context;
              // operations must keep using the already converted values rather
              // than synchronously throwing while normalization continues.
              (async () => {
                const results = [];
                for (const frame of globalThis.__cryptoDetachFrames) {
                  results.push(await runFrame(frame));
                }
                globalThis.__cryptoDetachResults = results;
              })();
            })()
            "#,
    )
    .expect("crypto subtle detached context normalization probe should evaluate");

    let result = vm
        .eval("JSON.stringify(globalThis.__cryptoDetachResults)")
        .expect("crypto subtle detached context normalization promise chain should settle");

    assert_eq!(
        result,
        r#"["digest:true:promise","generateKey:true:promise","importKey:true:promise","sign:true:promise","verify:true:promise","deriveBits:true:promise","deriveKey:true:promise","deriveKeyTarget:true:promise","encrypt:true:promise","decrypt:true:promise","wrapKey:true:promise","unwrapKey:true:promise","unwrapKeyTarget:true:promise"]"#
    );
}
