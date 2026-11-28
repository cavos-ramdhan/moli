use super::*;

#[test]
fn trusted_types_eval_keyword_bypasses_default_policy_and_eval_csp() {
    let mut vm = new_storage_test_vm("https://trusted-types-eval-keyword.test/");
    vm.set_response_content_security_policies(&[
        "script-src 'trusted-types-eval'; require-trusted-types-for 'script'".to_owned(),
    ]);

    let result = vm
        .eval(
            r#"
(() => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push(`${event.effectiveDirective}:${event.blockedURI}`);
  });
  let defaultPolicyCalls = 0;
  trustedTypes.createPolicy("default", {
    createScript: value => {
      defaultPolicyCalls += 1;
      throw new Error(`default policy should not receive ${value}`);
    }
  });
  const trustedPolicy = trustedTypes.createPolicy("trusted-eval", {
    createScript: value => value
  });
  const direct = eval("40 + 2");
  const trustedDirect = eval(trustedPolicy.createScript("21 * 2"));
  const constructed = new Function("return 6 * 7")();
  return JSON.stringify({ direct, trustedDirect, constructed, defaultPolicyCalls, violations });
})()
"#,
        )
        .expect("trusted-types-eval keyword probe should evaluate");

    assert_eq!(
        result,
        r#"{"direct":42,"trustedDirect":42,"constructed":42,"defaultPolicyCalls":0,"violations":[]}"#
    );

    let mut without_enforcement =
        new_storage_test_vm("https://trusted-types-eval-without-enforcement.test/");
    without_enforcement
        .set_response_content_security_policies(&["script-src 'trusted-types-eval'".to_owned()]);
    assert_eq!(
        without_enforcement
            .eval(
                r#"(() => {
  try {
    eval("1");
    return "allowed";
  } catch (error) {
    return error.name;
  }
})()"#,
            )
            .expect("non-enforcing trusted-types-eval probe should evaluate"),
        "EvalError"
    );
}

#[test]
fn trusted_types_eval_keyword_does_not_override_another_csp_policy() {
    let restrictive = "require-trusted-types-for 'script'; script-src 'self'";
    let trusted_types_eval = "default-src 'trusted-types-eval'";
    for policies in [
        [restrictive.to_owned(), trusted_types_eval.to_owned()],
        [trusted_types_eval.to_owned(), restrictive.to_owned()],
    ] {
        let mut vm = new_storage_test_vm("https://trusted-types-eval-multi-policy.test/");
        vm.set_response_content_security_policies(&policies);

        let result = vm
            .eval(
                r#"
(() => {
  const violations = [];
  document.addEventListener("securitypolicyviolation", event => {
    violations.push(`${event.effectiveDirective}:${event.blockedURI}`);
  });
  let defaultPolicyCalls = 0;
  trustedTypes.createPolicy("default", {
    createScript: value => {
      defaultPolicyCalls += 1;
      return value;
    }
  });
  const results = [];
  try {
    eval("40 + 2");
    results.push("eval:allowed");
  } catch (error) {
    results.push(`eval:${error.name}:${error instanceof EvalError}`);
  }
  try {
    new Function("return 42");
    results.push("Function:allowed");
  } catch (error) {
    results.push(`Function:${error.name}:${error instanceof EvalError}`);
  }
  globalThis.__trustedTypesEvalMultiPolicy = { results, defaultPolicyCalls, violations };
  return "queued";
})()
"#,
            )
            .expect("multi-policy trusted-types-eval probe should evaluate");

        assert_eq!(result, "queued");
        assert_eq!(
            drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
            2
        );
        assert_eq!(
            vm.eval("JSON.stringify(globalThis.__trustedTypesEvalMultiPolicy)")
                .expect("queued eval CSP violations should be observable"),
            r#"{"results":["eval:EvalError:true","Function:EvalError:true"],"defaultPolicyCalls":0,"violations":["script-src:eval","script-src:eval"]}"#
        );
    }
}
#[test]
fn range_create_contextual_fragment_enforces_trusted_html_sink() {
    let mut vm = new_storage_test_vm("https://range-contextual-fragment-trusted-types.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const events = [];
  self.addEventListener("securitypolicyviolation", event => {
    events.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      disposition: event.disposition,
      sample: event.sample,
      instance: event instanceof SecurityPolicyViolationEvent
    });
  });

  const host = document.createElement("div");
  const range = document.createRange();
  range.selectNodeContents(host);
  const policy = trustedTypes.createPolicy("range-html", {
    createHTML: value => `<b>${value}</b>`
  });
  const trustedText = range.createContextualFragment(policy.createHTML("ok")).textContent;

  let stringThrow = "none";
  try {
    range.createContextualFragment("<i>blocked</i>");
  } catch (error) {
    stringThrow = `${error.name}:${error instanceof TypeError}`;
  }

  let defaultSink = "";
  trustedTypes.createPolicy("default", {
    createHTML: (value, _, sink) => {
      defaultSink = sink;
      return `<em>${value}</em>`;
    }
  });
  const defaultText = range.createContextualFragment("allowed").textContent;

  globalThis.__rangeContextualFragmentTrustedTypes = {
    trustedText,
    stringThrow,
    defaultSink,
    defaultText,
    events
  };
  return "queued";
})()
"#,
        )
        .expect("Range.createContextualFragment TrustedHTML sink probe should evaluate");

    assert_eq!(result, "queued");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__rangeContextualFragmentTrustedTypes)")
            .expect("queued Range Trusted Types violation should be observable"),
        r#"{"trustedText":"ok","stringThrow":"TypeError:true","defaultSink":"Range createContextualFragment","defaultText":"allowed","events":[{"blockedURI":"trusted-types-sink","effectiveDirective":"require-trusted-types-for","disposition":"enforce","sample":"Range createContextualFragment|<i>blocked</i>","instance":true}]}"#
    );
}
#[test]
fn trusted_types_eval_reports_sanitized_source_url() {
    let mut vm = new_storage_test_vm("https://trusted-types-source.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const sourceFiles = [];
  document.addEventListener("securitypolicyviolation", event => {
    sourceFiles.push(event.sourceFile);
  });
  const policy = trustedTypes.createPolicy("source-test", { createScript: value => value });
  const inputs = [
    "https://user:password@dummy.test/script.js?query#fragment",
    "webpack://node_modules/sample/script.js",
    "data:text/javascript,void(0)",
    "relative-script.js"
  ];
  const errorNames = inputs.map(sourceURL => {
    const trustedScript = policy.createScript(`eval('');\n//# sourceURL=${sourceURL}`);
    try {
      eval(trustedScript);
      return "no-throw";
    } catch (error) {
      return error.name;
    }
  });
  globalThis.__trustedTypesSourceLocation = { errorNames, sourceFiles };
  return "queued";
})()
"#,
        )
        .expect("Trusted Types eval source location probe should evaluate");

    assert_eq!(result, "queued");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        4
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__trustedTypesSourceLocation)")
            .expect("queued Trusted Types source locations should be observable"),
        r#"{"errorNames":["EvalError","EvalError","EvalError","EvalError"],"sourceFiles":["https://dummy.test/script.js","webpack","data",""]}"#
    );
}
#[test]
fn runtime_evaluate_trusted_types_policy_matches_inspector_scope() {
    let mut vm = new_storage_test_vm("https://runtime-evaluate-trusted-types.test/");
    vm.set_response_content_security_policies(&[
        "require-trusted-types-for 'script'; script-src 'nonce-test'".to_owned(),
    ]);

    let default_nested = vm
        .evaluate_expression_payload_with_await(
            r#"(() => {
  try {
    return eval("40 + 2");
  } catch (error) {
    return error.name;
  }
})()"#,
            true,
            false,
        )
        .expect("default Runtime.evaluate should temporarily allow string code generation");
    assert_eq!(default_nested["type"], "number");
    assert_eq!(default_nested["value"], 42);

    let enforced = vm
        .begin_runtime_evaluate(
            None,
            r#"(() => {
  try {
    eval("1");
    return "allowed";
  } catch (error) {
    return error.name;
  }
})()"#,
            true,
            false,
            None,
            RuntimeEvaluateCodeGenerationPolicy::EnforceContextPolicy,
            RuntimeEvaluateResultMode::RemoteObject,
        )
        .and_then(|outcome| vm.require_completed_runtime_evaluate(outcome))
        .expect("explicit false Runtime.evaluate Trusted Types probe should complete");
    assert_eq!(enforced["type"], "string");
    assert_eq!(enforced["value"], "EvalError");

    let restored = vm
        .eval(
            r#"(() => {
  try {
    eval("1");
    return "allowed";
  } catch (error) {
    return error.name;
  }
})()"#,
        )
        .expect("page Trusted Types restoration probe should run");
    assert_eq!(restored, "EvalError");
}
#[test]
fn runtime_evaluate_does_not_invoke_a_transforming_trusted_types_default_policy() {
    let mut vm = new_storage_test_vm("https://runtime-evaluate-default-policy.test/");
    vm.set_response_content_security_policies(&["require-trusted-types-for 'script'".to_owned()]);
    vm.eval(
        r#"
globalThis.__runtimeEvaluateDefaultPolicyCalls = 0;
trustedTypes.createPolicy("default", {
  createScript: value => {
    globalThis.__runtimeEvaluateDefaultPolicyCalls += 1;
    return `${value}; void 0`;
  }
})
"#,
    )
    .expect("default Trusted Types policy should install");

    let direct = vm
        .evaluate_expression_payload_with_await("40 + 2", true, false)
        .expect("Runtime.evaluate should not pass through the page default policy");
    assert_eq!(direct["type"], "number");
    assert_eq!(direct["value"], 42);
    assert_eq!(
        vm.eval("globalThis.__runtimeEvaluateDefaultPolicyCalls")
            .expect("default policy invocation count should be readable"),
        "0"
    );
}
