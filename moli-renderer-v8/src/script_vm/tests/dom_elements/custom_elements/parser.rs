use super::*;

#[tokio::test]
async fn child_parser_connected_write_resumes_after_external_script_load() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (release, released) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            let read = stream.read(&mut buffer).await.unwrap();
            assert_ne!(read, 0, "external script request must complete");
            request.extend_from_slice(&buffer[..read]);
        }
        assert!(request.starts_with(b"GET /blocked.js "));
        released.await.unwrap();
        let body = "externalRuns++; trace.push('external');";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    });
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let mut vm = new_page_task_executor_test_vm_with_loader(&format!("http://{address}/"), &loader);
    vm.eval(
        r#"
      globalThis.childParserLoaded = false;
      globalThis.childParserFrame = document.createElement('iframe');
      (document.body || document.documentElement || document).appendChild(childParserFrame);
      const w = childParserFrame.contentWindow, d = w.document;
      d.open(); d.write('<!doctype html><body>');
      w.externalRuns = 0; w.tailConstructions = 0; w.outerScriptRuns = 0; w.trace = [];
      class A extends w.HTMLElement {
        connectedCallback() {
          d.write('<script src="/blocked.js"></script><i id=inner></i>');
          d.write('<p id=queued>queued while loading</p>');
        }
      }
      class B extends w.HTMLElement { constructor() { super(); w.tailConstructions++; } }
      w.customElements.define('x-a', A);
      w.customElements.define('x-b', B);
      childParserFrame.onload = () => { childParserLoaded = true; };
      d.write('<x-a></x-a><script>outerScriptRuns++;trace.push("outer")</script><x-b></x-b>');
      d.close();
      'queued';
    "#,
    )
    .unwrap();
    assert_eq!(vm.eval(r#"JSON.stringify({scripts:w.outerScriptRuns, inner:!!d.getElementById('inner'), queued:!!d.getElementById('queued')})"#).unwrap(),
        r#"{"scripts":1,"inner":false,"queued":false}"#,
        "every active parser feed must stop behind the unreleased external script");
    release.send(()).unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(childParserLoaded)",
        "true",
        "nested parser external script",
    )
    .await;
    assert_eq!(
        vm.eval(
            r#"JSON.stringify({runs:w.externalRuns, outerScripts:w.outerScriptRuns, constructors:w.tailConstructions,
      innerParent:d.getElementById('inner').parentElement.localName,
      outer:!!d.querySelector('x-b'), queued:d.getElementById('queued').textContent, trace:w.trace})"#
        )
        .unwrap(),
        r#"{"runs":1,"outerScripts":1,"constructors":1,"innerParent":"body","outer":true,"queued":"queued while loading","trace":["outer","external"]}"#
    );
    server.await.unwrap();
}

#[tokio::test]
async fn child_parser_nested_close_dispatches_readiness_once() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let mut vm = new_page_task_executor_test_vm_with_loader(
        "https://child-parser-close-readiness.test/",
        &loader,
    );
    vm.eval(
        r#"
      globalThis.childParserLoaded = false;
      const frame = document.createElement('iframe');
      (document.body || document.documentElement || document).appendChild(frame);
      const w = frame.contentWindow, d = w.document;
      d.open();
      globalThis.readiness = [d.readyState];
      d.addEventListener('readystatechange', () => readiness.push(d.readyState));
      class Close extends w.HTMLElement { connectedCallback() { d.close(); } }
      w.customElements.define('x-close', Close);
      frame.onload = () => { childParserLoaded = true; };
      d.write('<!doctype html><body><x-close></x-close><p>tail</p>');
      JSON.stringify(readiness);
    "#,
    )
    .map(|result| assert_eq!(result, r#"["loading","interactive","complete"]"#))
    .unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(childParserLoaded)",
        "true",
        "closed parser load",
    )
    .await;
    assert_eq!(
        vm.eval("JSON.stringify(readiness)").unwrap(),
        r#"["loading","interactive","complete"]"#
    );
}

#[tokio::test]
async fn child_parser_srcdoc_invokes_insertion_reactions_before_following_tokens() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let mut vm = new_page_task_executor_test_vm_with_loader(
        "https://child-parser-srcdoc-reactions.test/",
        &loader,
    );
    let html = r#"<!doctype html><body><script>
      window.log = [];
      class Face extends HTMLElement {
        static formAssociated = true;
        constructor() { super(); this.internals = this.attachInternals(); log.push('ctor:a'); }
        connectedCallback() { log.push('connected:a:' + this.childNodes.length); }
        formAssociatedCallback(form) { log.push('form:' + form.id); }
      }
      class B extends HTMLElement {
        constructor() { super(); log.push('ctor:b'); }
        connectedCallback() { log.push('connected:b:' + this.childNodes.length); }
      }
      customElements.define('x-face', Face);
      customElements.define('x-b', B);
    </script><x-face form=owner>hello <b>world</b></x-face><form id=owner></form><x-b></x-b>"#;
    vm.eval(&format!(
        r#"
      globalThis.childParserLoaded = false;
      globalThis.childParserFrame = document.createElement('iframe');
      childParserFrame.onload = () => {{ childParserLoaded = true; }};
      childParserFrame.srcdoc = {html:?};
      (document.body || document.documentElement || document).appendChild(childParserFrame);
      'queued';
    "#
    ))
    .unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(childParserLoaded)",
        "true",
        "child srcdoc reaction order",
    )
    .await;
    assert_eq!(
        vm.eval("JSON.stringify(childParserFrame.contentWindow.log)")
            .unwrap(),
        r#"["ctor:a","connected:a:0","form:owner","ctor:b","connected:b:0"]"#
    );
}

#[tokio::test]
async fn child_parser_srcdoc_checkpoints_mutations_before_custom_element_construction() {
    for (markup, before) in [
        (
            "<b><child-parsed></child-parsed></b>",
            serde_json::json!([["BODY", "B"]]),
        ),
        (
            "<b><i>hello</b><child-parsed></child-parsed>",
            serde_json::json!([["BODY", "B"], ["B", "I"], ["I", "#text"], ["BODY", "I"]]),
        ),
    ] {
        let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
        let mut vm = new_page_task_executor_test_vm_with_loader(
            "https://child-parser-checkpoint.test/",
            &loader,
        );
        let html = format!(
            r#"<!doctype html><body><script>
          window.batches = [];
          const describe = records => records.map(r => [r.target.nodeName,
            Array.from(r.addedNodes, n => n.nodeName).join(',')]);
          class Parsed extends HTMLElement {{
            constructor() {{ super(); window.beforeConstructor = batches.slice(); }}
          }}
          customElements.define('child-parsed', Parsed);
          new MutationObserver(records => batches.push(describe(records)))
            .observe(document.body, {{childList:true, subtree:true}});
        </script>{markup}</body>"#
        );
        vm.eval(&format!(
            r#"
          globalThis.childParserLoaded = false;
          globalThis.childParserFrame = document.createElement('iframe');
          childParserFrame.onload = () => {{ childParserLoaded = true; }};
          childParserFrame.srcdoc = {html:?};
          (document.body || document.documentElement || document).appendChild(childParserFrame);
          'queued';
        "#
        ))
        .expect("srcdoc parser probe should queue");
        advance_page_task_executor_until_eval_equals(
            &mut vm,
            &loader,
            "String(childParserLoaded)",
            "true",
            "child parser load",
        )
        .await;
        let result = vm
            .eval(
                r#"JSON.stringify({before:childParserFrame.contentWindow.beforeConstructor,
          after:childParserFrame.contentWindow.batches})"#,
            )
            .unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(
            result["before"],
            serde_json::json!([before.clone()]),
            "markup: {markup}"
        );
        let parent = if markup.contains("<i>") { "I" } else { "B" };
        assert_eq!(
            result["after"],
            serde_json::json!([before, [[parent, "CHILD-PARSED"]]]),
            "markup: {markup}"
        );
    }
}
