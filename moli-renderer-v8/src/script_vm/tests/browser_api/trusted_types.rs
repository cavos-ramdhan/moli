use super::*;

#[tokio::test]
async fn local_child_realm_inherits_parent_meta_trusted_types_policy() {
    let mut vm = new_storage_test_vm("https://trusted-types-local-child-inheritance.test/");

    vm.eval(
        r#"
(() => {
  const policy = trustedTypes.createPolicy("parent-pass-through", {
    createHTML: value => value
  });
  const root = document.documentElement ||
    document.appendChild(document.createElement("html"));
  const head = document.head || root.appendChild(document.createElement("head"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const meta = document.createElement("meta");
  meta.httpEquiv = "Content-Security-Policy";
  meta.content = "require-trusted-types-for 'script'; trusted-types parent-pass-through";
  head.appendChild(meta);

  const frame = document.createElement("iframe");
  frame.id = "trusted-types-local-child";
  frame.srcdoc = policy.createHTML("<!doctype html><div id='target'></div>");
  body.appendChild(frame);
})()
"#,
    )
    .expect("local child Trusted Types inheritance setup should evaluate");

    run_child_navigation_commit_and_host_load_for_test(
        &mut vm,
        "local child should commit before Trusted Types inheritance checks",
    )
    .await;

    let result = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById("trusted-types-local-child");
  const child = frame.contentWindow;
  const target = frame.contentDocument.getElementById("target");
  const outcome = callback => {
    try {
      callback();
      return "none";
    } catch (error) {
      return `${error.name}:${error instanceof child.TypeError}`;
    }
  };

  const childSink = outcome(() => { target.innerHTML = "unsafe"; });
  const childPolicy = outcome(() => {
    child.trustedTypes.createPolicy("blocked", { createHTML: value => value });
  });
  const adopted = document.adoptNode(target);
  const adoptedSink = outcome(() => { adopted.innerHTML = "unsafe"; });

  return JSON.stringify({
    childSink,
    childPolicy,
    adoptedSink,
    ownerIsTop: adopted.ownerDocument === document
  });
})()
"#,
        )
        .expect("local child Trusted Types inheritance checks should evaluate");

    assert_eq!(
        result,
        r#"{"childSink":"TypeError:true","childPolicy":"TypeError:true","adoptedSink":"TypeError:true","ownerIsTop":true}"#
    );
}

#[test]
fn trusted_types_default_policy_can_make_changed_empty_script_sources_executable() {
    let mut vm = new_storage_test_vm("https://empty-script-source-trusted-types.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let document = vm.document_runtime.document_handle();
    let html = vm.document_runtime.dom_host_mut().create_element("html");
    let body = vm.document_runtime.dom_host_mut().create_element("body");
    let html_container = vm.document_runtime.dom_host_mut().create_element("div");
    let svg_container = vm
        .document_runtime
        .dom_host_mut()
        .create_element_ns(Some("http://www.w3.org/2000/svg"), "svg")
        .expect("SVG container should be created");
    assert!(vm.document_runtime.dom_host_mut().set_attribute(
        html_container,
        "id",
        "html-container"
    ));
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .set_attribute(svg_container, "id", "svg-container")
    );
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(document, html)
    );
    assert!(vm.document_runtime.dom_host_mut().append_child(html, body));
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(body, html_container)
    );
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(body, svg_container)
    );

    let html_script = vm.document_runtime.dom_host_mut().create_element("script");
    let svg_script = vm
        .document_runtime
        .dom_host_mut()
        .create_element_ns(Some("http://www.w3.org/2000/svg"), "script")
        .expect("SVG script should be created");
    for (script, id, parent) in [
        (html_script, "html-script", html_container),
        (svg_script, "svg-script", svg_container),
    ] {
        assert!(
            vm.document_runtime
                .dom_host_mut()
                .set_attribute(script, "id", id)
        );
        assert!(
            vm.document_runtime
                .dom_host_mut()
                .set_attribute(script, "type", "unknown")
        );
        let text = vm.document_runtime.dom_host_mut().create_text_node(";");
        assert!(
            vm.document_runtime
                .dom_host_mut()
                .append_child(script, text)
        );
        assert!(
            vm.document_runtime
                .dom_host_mut()
                .set_script_text_internal_slot(script, ";")
        );
        assert!(
            vm.document_runtime
                .dom_host_mut()
                .append_child(parent, script)
        );
    }

    let result = vm
        .eval(
            r#"
(() => {
  globalThis.__emptyScriptRuns = [];
  const defaultCalls = [];
  trustedTypes.createPolicy("default", {
    createScript(value, type, sink) {
      defaultCalls.push([value, type, sink]);
      return value.length
        ? ""
        : `globalThis.__emptyScriptRuns.push(${JSON.stringify(sink)})`;
    }
  });

  for (const [scriptId, containerId] of [
    ["html-script", "html-container"],
    ["svg-script", "svg-container"]
  ]) {
    const script = document.getElementById(scriptId);
    script.remove();
    script.removeAttribute("type");
    script.firstChild.remove();
    document.getElementById(containerId).appendChild(script);
  }

  document.getElementById("html-container").appendChild(
    document.createElement("script")
  );

  return JSON.stringify({ defaultCalls, runs: globalThis.__emptyScriptRuns });
})()
"#,
        )
        .expect("changed empty script sources should be prepared and executed");

    assert_eq!(
        result,
        r#"{"defaultCalls":[["","TrustedScript","HTMLScriptElement text"],["","TrustedScript","SVGScriptElement text"]],"runs":["HTMLScriptElement text","SVGScriptElement text"]}"#
    );
}

#[test]
fn trusted_types_default_policy_prepares_runtime_import_maps_before_registration() {
    let mut vm = new_storage_test_vm("https://runtime-import-map-trusted-types.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.body ||
    (document.documentElement || document.appendChild(document.createElement("html")))
      .appendChild(document.createElement("body"));
  const calls = [];
  trustedTypes.createPolicy("default", {
    createScript(value, type, sink) {
      calls.push([value, type, sink]);
      const specifier = sink === "SVGScriptElement text" ? "svg-mapped" : "html-mapped";
      return JSON.stringify({ imports: { [specifier]: `/${specifier}.mjs` } });
    }
  });

  const htmlScript = document.createElement("script");
  htmlScript.type = "importmap";
  htmlScript.appendChild(document.createTextNode("html-map"));
  root.appendChild(htmlScript);

  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  root.appendChild(svg);
  const svgScript = document.createElementNS("http://www.w3.org/2000/svg", "script");
  svgScript.setAttribute("type", "importmap");
  svgScript.appendChild(document.createTextNode("svg-map"));
  svg.appendChild(svgScript);

  return JSON.stringify(calls);
})()
"#,
        )
        .expect("runtime import maps should pass through the Trusted Types source gate");

    assert_eq!(
        result,
        r#"[["html-map","TrustedScript","HTMLScriptElement text"],["svg-map","TrustedScript","SVGScriptElement text"]]"#
    );
    let base_url = vm.document_runtime.document_url().clone();
    for (specifier, expected) in [
        (
            "html-mapped",
            "https://runtime-import-map-trusted-types.test/html-mapped.mjs",
        ),
        (
            "svg-mapped",
            "https://runtime-import-map-trusted-types.test/svg-mapped.mjs",
        ),
    ] {
        assert_eq!(
            vm.document_runtime
                .resolve_module_specifier(specifier, &base_url)
                .expect("default-policy import map entry should resolve")
                .as_str(),
            expected
        );
    }
}

#[test]
fn inline_module_graph_roots_use_trusted_types_compliant_source() {
    let mut vm = new_storage_test_vm("https://module-source-trusted-types.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let document = vm.document_runtime.document_handle();
    let html = vm.document_runtime.dom_host_mut().create_element("html");
    let body = vm.document_runtime.dom_host_mut().create_element("body");
    let html_script = vm.document_runtime.dom_host_mut().create_element("script");
    let svg_script = vm
        .document_runtime
        .dom_host_mut()
        .create_element_ns(Some("http://www.w3.org/2000/svg"), "script")
        .expect("SVG script element should be created");
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(document, html)
    );
    assert!(vm.document_runtime.dom_host_mut().append_child(html, body));
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(body, html_script)
    );
    assert!(
        vm.document_runtime
            .dom_host_mut()
            .append_child(body, svg_script)
    );

    let document_url = vm.document_runtime.document_url().clone();
    let prepared = |node_id, position| PreparedScript {
        position,
        node_id,
        kind: ScriptKind::Module,
        mode: ScriptMode::ModuleInOrder,
        source_kind: ScriptSourceKind::Inline,
        fetch_metadata: crate::planning::ScriptFetchMetadata::default(),
        source: ScriptSource::Inline("postMessage('original', '*');".to_owned()),
        url: document_url.clone(),
        base_url: document_url.clone(),
        initiator_url: document_url.clone(),
        host_script_handle: None,
    };
    let html_module = prepared(html_script, 1);
    let svg_module = prepared(svg_script, 2);

    assert_eq!(
        vm.inline_module_script_source_for_graph_start(
            &html_module,
            "postMessage('blocked', '*');"
        ),
        crate::module_runtime::ModuleSource::text(String::new()),
        "a module blocked by Trusted Types should enter the graph as an inert root"
    );

    vm.eval(
        r#"
globalThis.__inlineModuleDefaultCalls = [];
trustedTypes.createPolicy("default", {
  createScript(value, type, sink) {
    globalThis.__inlineModuleDefaultCalls.push([value, type, sink]);
    return value.replace("original", "transformed");
  }
});
"#,
    )
    .expect("inline-module default policy should install");

    let expected =
        crate::module_runtime::ModuleSource::text("postMessage('transformed', '*');".to_owned());
    assert_eq!(
        vm.inline_module_script_source_for_graph_start(
            &html_module,
            "postMessage('original', '*');"
        ),
        expected.clone()
    );
    assert_eq!(
        vm.inline_module_script_source_for_graph_start(
            &svg_module,
            "postMessage('original', '*');"
        ),
        expected
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__inlineModuleDefaultCalls)")
            .expect("inline-module default-policy calls should remain observable"),
        r#"[["postMessage('original', '*');","TrustedScript","HTMLScriptElement text"],["postMessage('original', '*');","TrustedScript","SVGScriptElement text"]]"#
    );
}

#[test]
fn inline_module_csp_hashes_use_prepared_source_without_duplicate_url_checks() {
    use crate::module_runtime::NativeModuleGraphJobAdvance;
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    const ORIGINAL: &str = "globalThis.__inlineModuleRuns.push('old')";
    const PREPARED: &str = "globalThis.__inlineModuleRuns.push('new')";
    for namespace in ["http://www.w3.org/1999/xhtml", "http://www.w3.org/2000/svg"] {
        for runtime_owned in [false, true] {
            for (allowed_source, report_only) in
                [(PREPARED, false), (ORIGINAL, false), (ORIGINAL, true)]
            {
                let mut vm = new_storage_test_vm("https://inline-module-csp.test/page");
                vm.eval(&format!(r#"
                    globalThis.__inlineModuleRuns = [];
                    globalThis.__inlineModuleCalls = [];
                    globalThis.__inlineModuleViolations = [];
                    addEventListener('securitypolicyviolation', event => {{
                        __inlineModuleViolations.push([event.blockedURI, event.disposition, event.sample]);
                    }});
                    const root = document.appendChild(document.createElement('html'));
                    const body = root.appendChild(document.createElement('body'));
                    const element = document.createElementNS({namespace:?}, 'script');
                    element.id = 'inline-module';
                    element.setAttribute('type', 'application/json');
                    element.appendChild(document.createTextNode({ORIGINAL:?}));
                    body.appendChild(element);
                    trustedTypes.createPolicy('default', {{
                        createScript(input, type, sink) {{
                            __inlineModuleCalls.push([input, type, sink]);
                            return {PREPARED:?};
                        }}
                    }});
                "#)).expect("install inert script and rewriting policy");
                let hash = STANDARD.encode(
                    moli_crypto::DigestAlgorithm::Sha256.digest_bytes(allowed_source.as_bytes()),
                );
                let policy = format!("script-src 'sha256-{hash}' 'report-sample'");
                let mut enforced = vec!["require-trusted-types-for 'script'".to_owned()];
                if report_only {
                    vm.set_response_content_security_report_only_policies(&[policy]);
                } else {
                    enforced.push(policy);
                }
                vm.set_response_content_security_policies(&enforced);

                let document_url = vm.document_runtime.document_url().clone();
                let node_id = vm
                    .document_runtime
                    .get_element_by_id("inline-module")
                    .unwrap();
                let script = PreparedScript {
                    position: 1,
                    node_id,
                    kind: ScriptKind::Module,
                    mode: ScriptMode::ModuleInOrder,
                    source_kind: ScriptSourceKind::Inline,
                    fetch_metadata: crate::planning::ScriptFetchMetadata::default(),
                    source: ScriptSource::Inline(ORIGINAL.to_owned()),
                    url: document_url.clone(),
                    base_url: document_url.clone(),
                    initiator_url: document_url.clone(),
                    host_script_handle: None,
                };
                let source = vm.inline_module_script_source_for_graph_start(&script, ORIGINAL);
                let should_run = allowed_source == PREPARED || report_only;
                assert_eq!(
                    source.text_source(),
                    Some(if should_run { PREPARED } else { "" })
                );
                let prepare_graph = if runtime_owned {
                    crate::module_runtime::runtime_owned_loaded_module_script_graph_job
                } else {
                    crate::module_runtime::parser_owned_loaded_module_script_graph_job
                };
                let mut job = prepare_graph(
                    &mut vm,
                    source,
                    &document_url,
                    &document_url,
                    &script.fetch_metadata,
                    false,
                )
                .expect("a prepared inline module must not be checked as an external URL");
                let NativeModuleGraphJobAdvance::Complete(graph) =
                    job.advance_module_script_owner_lane(&mut vm).unwrap()
                else {
                    panic!("an import-free inline module must not fetch");
                };
                vm.instantiate_native_module_graph(&graph).unwrap();
                vm.evaluate_native_module_graph(graph.root_entry).unwrap();
                drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);

                assert_eq!(
                    vm.eval("JSON.stringify(__inlineModuleRuns)").unwrap(),
                    if should_run { r#"["new"]"# } else { "[]" }
                );
                let sink = if namespace == "http://www.w3.org/2000/svg" {
                    "SVGScriptElement text"
                } else {
                    "HTMLScriptElement text"
                };
                assert_eq!(
                    vm.eval("JSON.stringify(__inlineModuleCalls)").unwrap(),
                    serde_json::json!([[ORIGINAL, "TrustedScript", sink]]).to_string()
                );
                let violations = if allowed_source == PREPARED {
                    serde_json::json!([])
                } else {
                    serde_json::json!([[
                        "inline",
                        if report_only { "report" } else { "enforce" },
                        PREPARED.chars().take(40).collect::<String>()
                    ]])
                };
                assert_eq!(
                    vm.eval("JSON.stringify(__inlineModuleViolations)").unwrap(),
                    violations.to_string()
                );
                // The graph consumes the prepared copy without rewriting the DOM.
                assert_eq!(
                    vm.document_runtime
                        .dom_host()
                        .text_content(node_id)
                        .as_deref(),
                    Some(ORIGINAL)
                );
            }
        }
    }
}

#[test]
fn script_src_enforces_trusted_script_url_and_applies_the_default_policy() {
    let mut vm = new_storage_test_vm("https://script-src-trusted-types.test/base/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      sample: event.sample
    });
  });
  globalThis.__scriptSrcViolations = violations;

  const rejected = document.createElement("script");
  let plainStringRejected = false;
  try {
    rejected.src = "plain.js";
  } catch (error) {
    plainStringRejected = error instanceof TypeError;
  }

  const explicitPolicy = trustedTypes.createPolicy("script-url", {
    createScriptURL: value => value
  });
  const explicit = document.createElement("script");
  explicit.src = explicitPolicy.createScriptURL("explicit.js");

  const defaultCalls = [];
  trustedTypes.createPolicy("default", {
    createScriptURL: (value, type, sink) => {
      defaultCalls.push([value, type, sink]);
      return `default-${value}`;
    }
  });
  const defaulted = document.createElement("script");
  defaulted.src = "input.js";

  return JSON.stringify({
    plainStringRejected,
    rejectedAttribute: rejected.getAttribute("src"),
    explicitAttribute: explicit.getAttribute("src"),
    defaultedAttribute: defaulted.getAttribute("src"),
    defaultCalls,
    violations
  });
})()
"#,
        )
        .expect("HTMLScriptElement.src TrustedScriptURL sink probe should evaluate");

    assert_eq!(
        result,
        r#"{"plainStringRejected":true,"rejectedAttribute":null,"explicitAttribute":"explicit.js","defaultedAttribute":"default-input.js","defaultCalls":[["input.js","TrustedScriptURL","HTMLScriptElement src"]],"violations":[]}"#
    );

    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__scriptSrcViolations)")
            .expect("queued Trusted Types violation should be observable"),
        r#"[{"blockedURI":"trusted-types-sink","effectiveDirective":"require-trusted-types-for","sample":"HTMLScriptElement src|plain.js"}]"#
    );
}

#[test]
fn empty_default_policy_reports_each_rejected_element_sink() {
    let mut vm = new_storage_test_vm("https://empty-default-policy.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const samples = [];
  document.addEventListener("securitypolicyviolation", event => {
    event.stopPropagation();
    samples.push(event.sample);
  });
  globalThis.__emptyDefaultPolicySamples = samples;
  trustedTypes.createPolicy("default", {});

  for (const [name, property, value] of [
    ["script", "src", "abc"],
    ["div", "innerHTML", "abc"],
    ["script", "text", "done"]
  ]) {
    try {
      document.createElement(name)[property] = value;
    } catch (error) {}
  }
  return JSON.stringify(samples);
})()
"#,
        )
        .expect("empty Trusted Types default policy probe should evaluate");

    assert_eq!(result, "[]");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        3
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__emptyDefaultPolicySamples)")
            .expect("queued empty default policy violations should be observable"),
        r#"["HTMLScriptElement src|abc","Element innerHTML|abc","HTMLScriptElement text|done"]"#
    );
}

#[test]
fn empty_default_policy_report_only_allows_and_reports_each_element_sink() {
    let mut vm = new_storage_test_vm("https://empty-default-policy-report-only.test/");
    vm.set_response_content_security_report_only_policies(&[
        "require-trusted-types-for 'script'".to_owned()
    ]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push({ sample: event.sample, disposition: event.disposition });
  });
  globalThis.__emptyReportOnlyDefaultPolicyViolations = violations;
  trustedTypes.createPolicy("default", {});

  const scriptUrl = document.createElement("script");
  scriptUrl.src = "abc";
  const markup = document.createElement("div");
  markup.innerHTML = "abc";
  const scriptText = document.createElement("script");
  scriptText.text = "done";

  return JSON.stringify({
    scriptUrl: scriptUrl.getAttribute("src"),
    markup: markup.innerHTML,
    scriptText: scriptText.text,
    violations
  });
})()
"#,
        )
        .expect("report-only empty Trusted Types default policy probe should evaluate");

    assert_eq!(
        result,
        r#"{"scriptUrl":"abc","markup":"abc","scriptText":"done","violations":[]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        3
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__emptyReportOnlyDefaultPolicyViolations)")
            .expect("queued report-only Trusted Types violations should be observable"),
        r#"[{"sample":"HTMLScriptElement src|abc","disposition":"report"},{"sample":"Element innerHTML|abc","disposition":"report"},{"sample":"HTMLScriptElement text|done","disposition":"report"}]"#
    );
}

#[test]
fn report_only_trusted_types_eval_runs_reports_and_applies_the_default_policy() {
    let mut vm = new_storage_test_vm("https://trusted-types-eval-report-only.test/");
    vm.set_response_content_security_policies(&["script-src 'unsafe-eval'".to_owned()]);
    vm.set_response_content_security_report_only_policies(&[
        "require-trusted-types-for 'script'".to_owned()
    ]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  const defaultPolicyCalls = [];
  document.addEventListener("securitypolicyviolation", event => {
    if (event.blockedURI === "trusted-types-sink") {
      violations.push({ sample: event.sample, disposition: event.disposition });
    }
  });
  globalThis.__reportOnlyEvalViolations = violations;

  eval("globalThis.__reportOnlyEval = 1");
  const explicit = trustedTypes.createPolicy("explicit-report-only-eval", {
    createScript: value => value
  });
  eval(explicit.createScript("globalThis.__reportOnlyEval = 2"));
  trustedTypes.createPolicy("default", {
    createScript: (...args) => {
      defaultPolicyCalls.push(args);
      return args[0];
    }
  });
  eval("globalThis.__reportOnlyEval = 3");

  return JSON.stringify({ value: globalThis.__reportOnlyEval, defaultPolicyCalls, violations });
})()
"#,
        )
        .expect("report-only Trusted Types eval probe should evaluate");

    assert_eq!(
        result,
        r#"{"value":3,"defaultPolicyCalls":[["globalThis.__reportOnlyEval = 3","TrustedScript","eval"]],"violations":[]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__reportOnlyEvalViolations)")
            .expect("queued report-only eval violation should be observable"),
        r#"[{"sample":"eval|globalThis.__reportOnlyEval = 1","disposition":"report"}]"#
    );
}

#[test]
fn javascript_url_navigation_default_policy_is_silent_and_disposition_aware() {
    let policy = "require-trusted-types-for 'script'".to_owned();

    let mut rewritten = new_storage_test_vm("https://javascript-url-rewritten.test/");
    rewritten.set_response_content_security_policies(std::slice::from_ref(&policy));
    rewritten
        .eval(
            r#"
globalThis.__javascriptUrlOriginal = 0;
globalThis.__javascriptUrlModified = 0;
globalThis.__javascriptUrlDefaultCalls = [];
trustedTypes.createPolicy("default", {
  createScript: (...args) => {
    globalThis.__javascriptUrlDefaultCalls.push(args);
    return args[0].replace("Original", "Modified");
  }
});
"ready"
"#,
        )
        .expect("install javascript URL rewriting default policy");
    assert_eq!(
        rewritten
            .eval_javascript_url_runtime_turn(
                "globalThis.__javascriptUrlOriginal++",
                &Url::parse("https://javascript-url-rewritten.test/").expect("test URL"),
            )
            .expect("rewritten javascript URL should execute"),
        None
    );
    assert_eq!(
        rewritten
            .eval(
                "JSON.stringify({ original: __javascriptUrlOriginal, modified: __javascriptUrlModified, calls: __javascriptUrlDefaultCalls })"
            )
            .expect("read rewritten javascript URL result"),
        r#"{"original":0,"modified":1,"calls":[["globalThis.__javascriptUrlOriginal++","TrustedScript","Location href"]]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut rewritten),
        0
    );

    for (name, callback, report_only, expected_runs, expected_disposition) in [
        (
            "throw-enforce",
            "throw new RangeError('default policy failure')",
            false,
            0,
            "enforce",
        ),
        (
            "invalid-enforce",
            "return '//make:invalid/'",
            false,
            0,
            "enforce",
        ),
        (
            "throw-report",
            "throw new RangeError('default policy failure')",
            true,
            1,
            "report",
        ),
    ] {
        let base_url =
            Url::parse(&format!("https://javascript-url-{name}.test/")).expect("test URL");
        let mut vm = new_storage_test_vm(base_url.as_str());
        if report_only {
            vm.set_response_content_security_report_only_policies(std::slice::from_ref(&policy));
        } else {
            vm.set_response_content_security_policies(std::slice::from_ref(&policy));
        }
        vm.eval(&format!(
            r#"
globalThis.__javascriptUrlRuns = 0;
globalThis.__javascriptUrlViolations = [];
document.addEventListener("securitypolicyviolation", event => {{
  globalThis.__javascriptUrlViolations.push({{
    sample: event.sample,
    disposition: event.disposition,
  }});
}});
trustedTypes.createPolicy("default", {{
  createScript: () => {{ {callback} }}
}});
"ready"
"#
        ))
        .expect("install failing javascript URL default policy");

        assert_eq!(
            vm.eval_javascript_url_runtime_turn("globalThis.__javascriptUrlRuns++", &base_url)
                .expect("default policy failure must not escape the navigation turn"),
            None
        );
        assert_eq!(
            drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
            1
        );
        assert_eq!(
            vm.eval(
                "JSON.stringify({ runs: __javascriptUrlRuns, violations: __javascriptUrlViolations })"
            )
            .expect("read javascript URL failure result"),
            format!(
                r#"{{"runs":{expected_runs},"violations":[{{"sample":"Location href|globalThis.__javascriptUrlRuns++","disposition":"{expected_disposition}"}}]}}"#
            ),
            "case {name}"
        );
    }
}

#[test]
fn report_only_default_policy_transforms_or_preserves_by_callback_outcome() {
    let mut vm = new_storage_test_vm("https://default-policy-report-only.test/");
    vm.set_response_content_security_report_only_policies(&[
        "require-trusted-types-for 'script'".to_owned()
    ]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  const calls = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push(event.sample);
  });
  globalThis.__reportOnlyDefaultPolicyViolations = violations;

  const policy = (value, type, sink) => {
    calls.push([value, type, sink]);
    if (value === "throw") throw new RangeError("default policy throw");
    if (value === "null") return null;
    if (value === "undefined") return undefined;
    if (value === "typeerror") return document.missingCallback();
    return `sanitized: ${value}`;
  };
  trustedTypes.createPolicy("default", {
    createScriptURL: policy,
    createHTML: policy,
    createScript: policy
  });

  const cases = [
    ["script", "src"],
    ["div", "innerHTML"],
    ["script", "text"]
  ];
  const values = {};
  const errors = [];
  for (const [name, property] of cases) {
    for (const input of ["abc", "null", "undefined", "throw", "typeerror"]) {
      const element = document.createElement(name);
      try {
        element[property] = input;
        values[`${name}.${property}.${input}`] = property === "src"
          ? element.getAttribute(property)
          : element[property];
      } catch (error) {
        errors.push(`${name}.${property}.${input}:${error.name}`);
      }
    }
  }
  return JSON.stringify({ values, errors, calls, violations });
})()
"#,
        )
        .expect("report-only Trusted Types default policy outcome probe should evaluate");

    assert_eq!(
        result,
        r#"{"values":{"script.src.abc":"sanitized: abc","script.src.null":"null","script.src.undefined":"undefined","div.innerHTML.abc":"sanitized: abc","div.innerHTML.null":"null","div.innerHTML.undefined":"undefined","script.text.abc":"sanitized: abc","script.text.null":"null","script.text.undefined":"undefined"},"errors":["script.src.throw:RangeError","script.src.typeerror:TypeError","div.innerHTML.throw:RangeError","div.innerHTML.typeerror:TypeError","script.text.throw:RangeError","script.text.typeerror:TypeError"],"calls":[["abc","TrustedScriptURL","HTMLScriptElement src"],["null","TrustedScriptURL","HTMLScriptElement src"],["undefined","TrustedScriptURL","HTMLScriptElement src"],["throw","TrustedScriptURL","HTMLScriptElement src"],["typeerror","TrustedScriptURL","HTMLScriptElement src"],["abc","TrustedHTML","Element innerHTML"],["null","TrustedHTML","Element innerHTML"],["undefined","TrustedHTML","Element innerHTML"],["throw","TrustedHTML","Element innerHTML"],["typeerror","TrustedHTML","Element innerHTML"],["abc","TrustedScript","HTMLScriptElement text"],["null","TrustedScript","HTMLScriptElement text"],["undefined","TrustedScript","HTMLScriptElement text"],["throw","TrustedScript","HTMLScriptElement text"],["typeerror","TrustedScript","HTMLScriptElement text"]],"violations":[]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        6
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__reportOnlyDefaultPolicyViolations)")
            .expect("queued rejected default policy violations should be observable"),
        r#"["HTMLScriptElement src|null","HTMLScriptElement src|undefined","Element innerHTML|null","Element innerHTML|undefined","HTMLScriptElement text|null","HTMLScriptElement text|undefined"]"#
    );
}

#[test]
fn rejected_default_policy_reports_both_dispositions_and_enforces_once() {
    let mut vm = new_storage_test_vm("https://default-policy-both-dispositions.test/");
    let policy = "require-trusted-types-for 'script'".to_owned();
    vm.set_response_content_security_policies(std::slice::from_ref(&policy));
    vm.set_response_content_security_report_only_policies(&[policy]);

    let result = vm
        .eval(
            r#"
(() => {
  const dispositions = [];
  document.addEventListener("securitypolicyviolation", event => {
    dispositions.push(event.disposition);
  });
  globalThis.__bothDispositionViolations = dispositions;
  let calls = 0;
  trustedTypes.createPolicy("default", {
    createHTML: () => {
      calls++;
      return null;
    }
  });
  let threw = false;
  try {
    document.createElement("div").innerHTML = "plain";
  } catch (error) {
    threw = error instanceof TypeError;
  }
  return JSON.stringify({ calls, threw, dispositions });
})()
"#,
        )
        .expect("combined enforce and report-only Trusted Types probe should evaluate");

    assert_eq!(result, r#"{"calls":1,"threw":true,"dispositions":[]}"#);
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        2
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__bothDispositionViolations.slice().sort())")
            .expect("both Trusted Types dispositions should be observable"),
        r#"["enforce","report"]"#
    );
}

#[test]
fn eval_csp_report_samples_use_trusted_types_compliant_source() {
    let mut vm = new_storage_test_vm("https://eval-csp-report-sample.test/");
    vm.set_response_content_security_policies(&[
        "require-trusted-types-for 'script'".to_owned(),
        "script-src 'nonce-test' 'report-sample'".to_owned(),
    ]);

    let result = vm
        .eval(
            r#"
(() => {
  const samples = [];
  const defaultCalls = [];
  document.addEventListener("securitypolicyviolation", event => {
    if (event.effectiveDirective === "script-src") {
      samples.push(event.sample);
    }
  });
  globalThis.__evalCspReportSamples = samples;

  const explicit = trustedTypes.createPolicy("explicit-eval", {
    createScript: value => value
  });
  trustedTypes.createPolicy("default", {
    createScript: value => {
      defaultCalls.push(value);
      return value;
    }
  });
  const errors = [
    () => eval(explicit.createScript("trusted-source")),
    () => eval("default-source")
  ].map(run => {
    try {
      run();
      return "none";
    } catch (error) {
      return `${error.name}:${error instanceof EvalError}`;
    }
  });
  return JSON.stringify({ errors, defaultCalls, samples });
})()
"#,
        )
        .expect("eval CSP report-sample probe should evaluate");

    assert_eq!(
        result,
        r#"{"errors":["EvalError:true","EvalError:true"],"defaultCalls":["default-source"],"samples":[]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        2
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__evalCspReportSamples)")
            .expect("queued eval CSP samples should be observable"),
        r#"["trusted-source","default-source"]"#
    );
}

#[test]
fn function_constructor_violations_sample_only_parameters_and_body() {
    let mut vm = new_storage_test_vm("https://function-constructor-violation.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const samples = [];
  document.addEventListener("securitypolicyviolation", event => {
    if (event.blockedURI === "trusted-types-sink") {
      samples.push(event.sample);
    }
  });
  globalThis.__functionConstructorViolationSamples = samples;

  const constructors = [
    Function,
    async function() {}.constructor,
    function*() {}.constructor,
    async function*() {}.constructor
  ];
  const errors = constructors.map(Constructor => {
    try {
      new Constructor(`return${";".repeat(100)}`);
      return "none";
    } catch (error) {
      return `${error.name}:${error instanceof EvalError}`;
    }
  });
  return JSON.stringify({ errors, samples });
})()
"#,
        )
        .expect("Function constructor violation probe should evaluate");

    assert_eq!(
        result,
        r#"{"errors":["EvalError:true","EvalError:true","EvalError:true","EvalError:true"],"samples":[]}"#
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        4
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__functionConstructorViolationSamples)")
            .expect("queued Function constructor violations should be observable"),
        r#"["Function|(\n) {\nreturn;;;;;;;;;;;;;;;;;;;;;;;;;;;;","Function|(\n) {\nreturn;;;;;;;;;;;;;;;;;;;;;;;;;;;;","Function|(\n) {\nreturn;;;;;;;;;;;;;;;;;;;;;;;;;;;;","Function|(\n) {\nreturn;;;;;;;;;;;;;;;;;;;;;;;;;;;;"]"#
    );
}

#[test]
fn script_execution_violation_outside_javascript_stack_avoids_v8_frame_probe() {
    let mut vm = new_storage_test_vm("https://script-execution-violation.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    vm.eval(
        r#"
(() => {
  globalThis.__scriptExecutionViolation = null;
  addEventListener("securitypolicyviolation", event => {
    if (event.blockedURI === "trusted-types-sink") {
      globalThis.__scriptExecutionViolation = {
        blockedURI: event.blockedURI,
        sample: event.sample
      };
    }
  });
  const script = document.createElement("script");
  script.id = "untrusted-script-source";
  script.type = "application/json";
  script.appendChild(document.createTextNode("untrusted-source"));
  const root = document.body ||
    (document.documentElement || document.appendChild(document.createElement("html")))
      .appendChild(document.createElement("body"));
  root.appendChild(script);
  return "ready";
})()
"#,
    )
    .expect("script execution violation setup should evaluate");

    let script = vm
        .document_runtime
        .get_element_by_id("untrusted-script-source")
        .expect("inert script should exist");
    assert_eq!(
        vm.inline_script_element_source_for_execution(
            script,
            "untrusted-source",
            crate::content_security_policy::ContentSecurityPolicyScriptElementRequest {
                nonce: None,
                integrity: None,
                parser_inserted: false,
            },
        ),
        None
    );
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__scriptExecutionViolation)")
            .expect("script execution violation should be observable"),
        r#"{"blockedURI":"trusted-types-sink","sample":"HTMLScriptElement text|untrusted-source"}"#
    );
}

#[test]
fn svg_script_href_base_val_uses_the_owner_reflected_trusted_script_url_sink() {
    let mut vm = new_storage_test_vm("https://svg-script-href-trusted-types.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      sample: event.sample
    });
  });
  globalThis.__svgScriptHrefViolations = violations;

  const svgScript = document.createElementNS("http://www.w3.org/2000/svg", "script");
  const href = svgScript.href;
  let illegalConstructor = false;
  try {
    new SVGAnimatedString();
  } catch (error) {
    illegalConstructor = error instanceof TypeError;
  }
  let plainRejected = false;
  try {
    href.baseVal = "plain.js";
  } catch (error) {
    plainRejected = error instanceof TypeError;
  }
  const rejectedAttribute = svgScript.getAttribute("href");

  const explicit = trustedTypes.createPolicy("svg-script-href", {
    createScriptURL: value => value
  });
  href.baseVal = explicit.createScriptURL("trusted.js");
  const trustedValues = [
    svgScript.getAttribute("href"),
    href.baseVal,
    href.animVal
  ];
  svgScript.setAttribute("href", explicit.createScriptURL("attribute.js"));
  const externallySynced = [href.baseVal, href.animVal];
  const className = svgScript.className;
  className.baseVal = explicit.createScriptURL("trusted-class");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  const useHref = use.href;
  useHref.baseVal = explicit.createScriptURL("trusted-use");

  const defaultCalls = [];
  trustedTypes.createPolicy("default", {
    createScriptURL: (value, type, sink) => {
      defaultCalls.push([value, type, sink]);
      return `safe-${value}`;
    }
  });
  href.baseVal = "default-input";
  className.baseVal = "plain-class";
  useHref.baseVal = "plain-use";

  return JSON.stringify({
    shape: [
      href instanceof SVGAnimatedString,
      Object.prototype.toString.call(href),
      svgScript.href === href,
      illegalConstructor
    ],
    plainRejected,
    rejectedAttribute,
    trustedValues,
    externallySynced,
    ordinaryAnimatedStrings: [
      className instanceof SVGAnimatedString,
      svgScript.className === className,
      className.baseVal,
      className.animVal,
      svgScript.getAttribute("class"),
      useHref instanceof SVGAnimatedString,
      use.href === useHref,
      useHref.baseVal,
      useHref.animVal,
      use.getAttribute("href")
    ],
    defaulted: [svgScript.getAttribute("href"), href.baseVal, href.animVal],
    defaultCalls,
    violations
  });
})()
"#,
        )
        .expect("SVGScriptElement href Trusted Types sink probe should evaluate");

    assert_eq!(
        result,
        r#"{"shape":[true,"[object SVGAnimatedString]",true,true],"plainRejected":true,"rejectedAttribute":null,"trustedValues":["trusted.js","trusted.js","trusted.js"],"externallySynced":["attribute.js","attribute.js"],"ordinaryAnimatedStrings":[true,true,"plain-class","plain-class","plain-class",true,true,"plain-use","plain-use","plain-use"],"defaulted":["safe-default-input","safe-default-input","safe-default-input"],"defaultCalls":[["default-input","TrustedScriptURL","SVGScriptElement href"]],"violations":[]}"#
    );

    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__svgScriptHrefViolations)")
            .expect("queued SVGScriptElement href violation should be observable"),
        r#"[{"blockedURI":"trusted-types-sink","effectiveDirective":"require-trusted-types-for","sample":"SVGScriptElement href|plain.js"}]"#
    );
}

#[test]
fn transformed_trusted_script_rejection_does_not_report_a_sink_mismatch() {
    let mut vm = new_storage_test_vm("https://trusted-script-compilation.test/");
    vm.set_response_content_security_policies(&[
        "script-src 'unsafe-eval'; require-trusted-types-for 'script'".to_owned(),
    ]);
    assert_eq!(vm.eval(r#"
        globalThis.compilationReports = [];
        document.addEventListener('securitypolicyviolation', e => compilationReports.push(e.blockedURI));
        trustedTypes.createPolicy('default', {createScript: source => source + ' '});
        (() => {
            let rejected = 0;
            for (const compile of [() => eval('1'), () => Function('return 1;')]) {
                try { compile(); } catch (error) {
                    if (!(error instanceof EvalError)) throw error;
                    rejected++;
                }
            }
            return rejected;
        })()
    "#).unwrap(), "2");
    let _ = drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm);
    assert_eq!(vm.eval("JSON.stringify(compilationReports)").unwrap(), "[]");
}
