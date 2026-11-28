use super::*;

mod browser_api_events_selection_storage_window_security_and_domain {
    use super::*;

    #[test]
    fn csp_sandbox_disallows_top_document_domain_setter() {
        let mut vm = new_storage_test_vm("https://www.example.com/path");
        vm.set_response_content_security_policies(&["sandbox allow-scripts".to_owned()]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      try {
        document.domain = document.domain;
        return "no-throw";
      } catch (error) {
        return `${error.name}:${error instanceof DOMException}:${error.code}`;
      }
    })()
    "#,
            )
            .expect("CSP sandbox document.domain probe should evaluate");

        assert_eq!(result, "SecurityError:true:18");

        vm.close().unwrap();
    }

    #[test]
    fn csp_sandbox_allow_same_origin_disallows_top_document_domain_setter() {
        let mut vm = new_storage_test_vm("https://www.example.com/path");
        vm.set_response_content_security_policies(&[
            "sandbox allow-scripts allow-same-origin".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      try {
        const initial = document.domain;
        document.domain = document.domain;
        return `${initial}|${document.domain}`;
      } catch (error) {
        return `${error.name}:${error instanceof DOMException}:${error.code}`;
      }
    })()
    "#,
            )
            .expect("CSP allow-same-origin document.domain probe should evaluate");

        assert_eq!(result, "SecurityError:true:18");

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_events_errors {
    use super::*;

    #[test]
    fn location_navigation_throws_syntax_error_for_unparseable_urls() {
        let mut vm = new_storage_test_vm("https://example.com/path?x=1#frag");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const originalHref = location.href;
      const probe = callback => {
        try {
          callback();
          return "returned";
        } catch (error) {
          return `${error.name}:${error.code}:${error instanceof DOMException}`;
        }
      };

      return JSON.stringify({
        assign: probe(() => location.assign("http://:")),
        replace: probe(() => location.replace("//")),
        href: probe(() => { location.href = "http://:"; }),
        windowLocation: probe(() => { window.location = "http://:"; }),
        documentLocation: probe(() => { document.location = "http://:"; }),
        unchanged: location.href === originalHref
      });
    })()
    "#,
            )
            .expect("invalid Location navigation probe should evaluate");

        assert_eq!(
            result,
            r#"{"assign":"SyntaxError:12:true","replace":"SyntaxError:12:true","href":"SyntaxError:12:true","windowLocation":"SyntaxError:12:true","documentLocation":"SyntaxError:12:true","unchanged":true}"#
        );
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "invalid Location navigation must not queue navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn location_protocol_setter_rejects_invalid_schemes_without_navigation() {
        let mut vm = new_storage_test_vm("https://example.com/path?x=1#frag");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const originalHref = location.href;
      const invalid = [
        "", "\u0000", "\u0001", "\u000c", " ", "!", "\u007f",
        "\u0080", "\u00ff", ":", "\u2020", "x!", "1http"
      ];
      const errors = invalid.map(value => {
        try {
          location.protocol = value;
          return "returned";
        } catch (error) {
          return `${error.name}:${error.code}:${error instanceof DOMException}`;
        }
      });
      return JSON.stringify({
        allSyntaxErrors: errors.every(value => value === "SyntaxError:12:true"),
        hrefUnchanged: location.href === originalHref
      });
    })()
    "#,
            )
            .expect("invalid Location protocol probe should evaluate");

        assert_eq!(result, r#"{"allSyntaxErrors":true,"hrefUnchanged":true}"#);
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "invalid Location protocols must not queue navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn location_protocol_setter_does_not_navigate_non_http_results() {
        for (original, scheme) in [
            ("http://example.com/path?x=1#frag", "ftp"),
            ("http://example.com/path?x=1#frag", "ws"),
            ("http://example.com/path?x=1#frag", "wss"),
            ("http://example.com/path?x=1#frag", "file"),
            ("http://:@example.com/path?x=1#frag", "file"),
            ("http://example.com:80/path?x=1#frag", "file"),
            ("https://example.com:443/path?x=1#frag", "file"),
            ("about:blank", "https"),
            ("file:///path", "https"),
        ] {
            let mut vm = new_storage_test_vm(original);
            vm.eval_json(&format!(
                "location.protocol = {}",
                serde_json::to_string(scheme).unwrap()
            ))
            .expect("valid scheme assignment should not throw");
            assert!(
                vm.take_pending_location_navigation_url().is_none(),
                "{original} -> {scheme} must not navigate"
            );

            vm.close().unwrap();
        }
    }
}

mod browser_api_misc_extracted_popup_window {
    use super::*;

    #[test]
    fn lightweight_popup_location_uses_its_exposed_dom_exception_constructor() {
        let mut vm = new_storage_test_vm("https://example.com/");

        let result = vm
            .eval_json(
                r##"
                (() => {
                  const popup = open("about:blank");
                  const originalHref = popup.location.href;
                  const descriptor = Object.getOwnPropertyDescriptor(popup, "DOMException");
                  let thrown;
                  try {
                    popup.location.href = "https://example.com:notaport/common/blank.html";
                  } catch (error) {
                    thrown = [
                      error.name,
                      error.code,
                      error.constructor === popup.DOMException,
                      error instanceof popup.DOMException
                    ].join(":");
                  }
                  return [
                    typeof popup.DOMException,
                    descriptor.enumerable,
                    descriptor.configurable,
                    descriptor.writable,
                    thrown,
                    popup.location.href === originalHref
                  ].join("|");
                })()
                "##,
            )
            .expect("popup invalid Location URL probe should evaluate");

        assert_eq!(
            result,
            "function|false|true|true|SyntaxError:12:true:true|true"
        );
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "invalid popup Location navigation must not escape to the opener"
        );

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_trusted_types {
    use super::*;

    #[test]
    fn trusted_type_policy_creation_obeys_csp_policy_name_list() {
        let mut vm = new_storage_test_vm("https://trusted-type-policy-csp.test/");
        vm.set_response_content_security_policies(&[
            "trusted-types SomeName default".to_owned(),
            "trusted-types * 'allow-duplicates'".to_owned(),
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const probe = name => {
        try {
          return trustedTypes.createPolicy(name, { createHTML: value => value }).name;
        } catch (error) {
          return `${error.name}:${error instanceof TypeError}`;
        }
      };
      return JSON.stringify({
        allowed: probe("SomeName"),
        defaultAllowed: probe("default"),
        blocked: probe("OtherName")
      });
    })()
    "#,
            )
            .expect("Trusted Types CSP policy-name probe should evaluate");

        assert_eq!(
            result,
            r#"{"allowed":"SomeName","defaultAllowed":"default","blocked":"TypeError:true"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn trusted_type_policy_creation_empty_and_none_csp_block_all_names() {
        for policy in ["trusted-types", "trusted-types 'nONe'"] {
            let mut vm = new_storage_test_vm("https://trusted-type-policy-csp-block.test/");
            vm.set_response_content_security_policies(&[policy.to_owned()]);

            let result = vm
                .eval_json(
                    r#"
    (() => {
      try {
        trustedTypes.createPolicy("SomeName", { createHTML: value => value });
        return "created";
      } catch (error) {
        return `${error.name}:${error instanceof TypeError}`;
      }
    })()
    "#,
                )
                .expect("Trusted Types blocking CSP policy-name probe should evaluate");

            assert_eq!(result, "TypeError:true", "{policy}");

            vm.close().unwrap();
        }
    }

    #[test]
    fn trusted_types_default_policy_receives_type_and_eval_sink_arguments() {
        let mut vm = new_storage_test_vm("https://trusted-types-default-callback-args.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const calls = [];
      trustedTypes.createPolicy("default", {
        createScript: function() {
          "use strict";
          calls.push([this === undefined, ...arguments]);
          return arguments[0];
        }
      });
      const direct = eval("2+2");
      const constructed = new Function("return 2+2")();
      return JSON.stringify({ direct, constructed, calls });
    })()
    "#,
            )
            .expect("Trusted Types default callback argument probe should evaluate");

        assert_eq!(
            result,
            r#"{"direct":4,"constructed":4,"calls":[[true,"2+2","TrustedScript","eval"],[true,"function anonymous(\n) {\nreturn 2+2\n}","TrustedScript","Function"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn trusted_types_eval_function_like_source_uses_the_eval_sink() {
        let mut vm = new_storage_test_vm("https://trusted-types-eval-sink.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const calls = [];
      trustedTypes.createPolicy("default", {
        createScript: (value, _type, sink) => {
          calls.push(sink);
          return sink === "Function" ? value : null;
        }
      });
      let evalResult;
      try {
        eval("function anonymous() { return 42; }");
        evalResult = "allowed";
      } catch (error) {
        evalResult = `${error.name}:${error instanceof EvalError}`;
      }
      const constructed = new Function("return 42")();
      return JSON.stringify({ evalResult, constructed, calls });
    })()
    "#,
            )
            .expect("Function-like eval source Trusted Types sink probe should evaluate");

        assert_eq!(
            result,
            r#"{"evalResult":"EvalError:true","constructed":42,"calls":["eval","Function"]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn trusted_script_code_like_brand_drives_function_constructors() {
        let mut vm = new_storage_test_vm("https://trusted-script-function-brand.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const policy = trustedTypes.createPolicy("function-brand", { createScript: value => value });
      const source = ["a", "b", "c = 5", "return (a + b) * c;"];
      const constructors = [
        Function,
        (async function() {}).constructor,
        (function*() {}).constructor,
        (async function*() {}).constructor
      ];
      const mixedBlocked = constructors.map(Constructor => {
        let blocked = 0;
        for (let mask = 0; mask < 15; mask++) {
          const args = source.map((value, index) =>
            mask & (2 ** index) ? policy.createScript(value) : value);
          try {
            new Constructor(...args);
          } catch (error) {
            blocked += error instanceof EvalError;
          }
        }
        return blocked;
      });
      const trusted = source.map(value => policy.createScript(value));
      const functions = constructors.map(Constructor => new Constructor(...trusted));
      let forgedBlocked = 0;
      for (let index = 0; index < source.length; index++) {
        const forged = trusted.slice();
        forged[index] = Object.assign(policy.createScript(source[index]), {
          toString: () => ` ${source[index]} `
        });
        try {
          new Function(...forged);
        } catch (error) {
          forgedBlocked += error instanceof EvalError;
        }
      }
      return JSON.stringify({
        mixedBlocked,
        trustedConstructorTypes: functions.map(value => typeof value),
        functionValues: [functions[0](1, 2, 3), functions[0](1, 2)],
        forgedBlocked
      });
    })()
    "#,
            )
            .expect("TrustedScript function constructor brand probe should evaluate");

        assert_eq!(
            result,
            r#"{"mixedBlocked":[15,15,15,15],"trustedConstructorTypes":["function","function","function","function"],"functionValues":[9,15],"forgedBlocked":4}"#
        );

        vm.close().unwrap();
    }
}

mod browser_api_navigation_element_navigation {
    use super::*;

    #[test]
    fn link_navigation_to_the_current_fragment_replaces_in_the_same_document() {
        let mut vm = new_parsed_test_vm(
            "https://anchor-navigation-target.test/source#current",
            r##"<a href="#current">Open</a>"##,
        );
        let result = vm
            .eval_json(
                r#"
                (() => {
                    const original = document;
                    const length = history.length;
                    let result;
                    navigation.onnavigate = event => {
                        result = [event.navigationType, event.destination.sameDocument];
                    };
                    document.querySelector('a').click();
                    return JSON.stringify([result, original === document, history.length === length]);
                })()
                "#,
            )
            .unwrap();
        assert_eq!(result, r#"[["replace",true],true,true]"#);
        assert!(vm.take_pending_location_navigation_url().is_none());

        vm.close().unwrap();
    }

    #[test]
    fn sandboxed_form_parent_navigation_does_not_change_ancestor_seed() {
        for method in ["get", "post"] {
            for api in ["submit", "requestSubmit", "click"] {
                for use_child_realm in [true, false] {
                    let description =
                        format!("method={method} api={api} child_realm={use_child_realm}");
                    let mut vm = new_parsed_test_vm(
                        "https://form-navigation-sandbox.test/source",
                        "<!doctype html><body></body>",
                    );
                    let result = vm
                        .eval_json(&format!(
                            r#"(() => {{
                            const outer = document.createElement('iframe');
                            outer.srcdoc = '<body>parent</body>';
                            document.body.appendChild(outer);
                            const parentWindow = outer.contentWindow;
                            const parentDocument = outer.contentDocument;
                            const inner = parentDocument.createElement('iframe');
                            inner.sandbox = 'allow-scripts allow-same-origin allow-forms';
                            inner.srcdoc = '<body>child</body>';
                            parentDocument.body.appendChild(inner);
                            const source = inner.contentDocument;
                            const form = source.createElement('form');
                            form.method = {method:?};
                            form.action = 'https://form-navigation-sandbox.test/submitted';
                            form.innerHTML = '<input name="value" value="b"><button>submit</button>';
                            const button = form.querySelector('button');
                            if ({api:?} === 'click') button.formTarget = '_PaReNt';
                            else form.target = '_PaReNt';
                            source.body.appendChild(form);
                            const before = parentWindow.location.href;
                            const entry = parentWindow.navigation.currentEntry;
                            const events = [];
                            parentWindow.navigation.onnavigate = () => events.push('parent');
                            navigation.onnavigate = () => events.push('top');
                            const realm = {use_child_realm} ? source.defaultView : window;
                            if ({api:?} === 'click') realm.HTMLElement.prototype.click.call(button);
                            else realm.HTMLFormElement.prototype[{api:?}].call(form);
                            return JSON.stringify([
                                events, parentWindow.location.href === before,
                                parentWindow.navigation.currentEntry === entry,
                                parentWindow.document === parentDocument
                            ]);
                        }})()"#,
                        ))
                        .expect(&description);
                    assert_eq!(result, "[[],true,true,true]", "{description}");
                    assert!(
                        vm.take_pending_location_navigation_url().is_none(),
                        "{description}"
                    );

                    vm.close().unwrap();
                }
            }
        }
    }
}

mod browser_api_navigation_history_api {
    use super::*;

    #[test]
    fn navigation_navigate_file_url_rejects_without_pending_location_navigation() {
        let mut vm = new_storage_test_vm("https://file-navigation.test/page.html");

        let setup = vm
            .eval_json(
                r#"
    globalThis.__fileNavigationRejectLog = [];
    const result = navigation.navigate("file://");
    result.committed.then(
      () => globalThis.__fileNavigationRejectLog.push("committed:fulfilled"),
      error => globalThis.__fileNavigationRejectLog.push(`committed:${error.name}`)
    );
    result.finished.then(
      () => globalThis.__fileNavigationRejectLog.push("finished:fulfilled"),
      error => globalThis.__fileNavigationRejectLog.push(`finished:${error.name}`)
    );
    undefined;
    "#,
            )
            .expect("file navigation setup should evaluate");
        assert_eq!(setup, "undefined");

        let settled = vm
            .eval_json("globalThis.__fileNavigationRejectLog.join('|')")
            .expect("file navigation rejection log should evaluate");
        assert_eq!(settled, "committed:AbortError|finished:AbortError");
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "file URL navigation rejection should not queue a pending location navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn location_hash_clear_stays_in_the_current_document() {
        let mut vm = new_storage_test_vm("https://location-hash-clear.test/index.html#start");
        let result = vm
            .eval_json(
                r#"
                (() => {
                  const before = document;
                  const events = [];
                  navigation.onnavigate = event => events.push([
                    event.destination.sameDocument, event.hashChange
                  ]);
                  location.hash = '';
                  return JSON.stringify({
                    href: location.href,
                    hash: location.hash,
                    sameDocument: document === before,
                    events
                  });
                })()
                "#,
            )
            .expect("clearing a hash should navigate within the existing Document");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&result).unwrap(),
            serde_json::json!({
                "href": "https://location-hash-clear.test/index.html#",
                "hash": "",
                "sameDocument": true,
                "events": [[true, true]]
            })
        );
        assert!(vm.take_pending_location_navigation_url().is_none());

        vm.close().unwrap();
    }

    #[test]
    fn location_hash_reassignment_compares_the_encoded_fragment() {
        let mut vm = new_storage_test_vm("https://location-same-hash.test/index.html#te%3Cst");
        let result = vm
            .eval_json(
                r#"
                (() => {
                  let events = 0;
                  navigation.onnavigate = () => ++events;
                  location.hash = 'te<st';
                  return JSON.stringify([location.href, events]);
                })()
                "#,
            )
            .expect("reassigning the same encoded hash should be a no-op");
        assert_eq!(
            result,
            r#"["https://location-same-hash.test/index.html#te%3Cst",0]"#
        );
        assert!(vm.take_pending_location_navigation_url().is_none());

        vm.close().unwrap();
    }

    #[test]
    fn location_hash_empty_and_absent_fragments_are_equal_for_assignment() {
        for (initial, value) in [("", ""), ("", "#"), ("#", ""), ("#", "#")] {
            let href = format!("https://location-hash-noop.test/index.html{initial}");
            let mut vm = new_storage_test_vm(&href);
            let value = serde_json::to_string(value).unwrap();
            let result = vm
                .eval_json(&format!(
                    r#"
                    (() => {{
                      const before = document;
                      const length = history.length;
                      let events = 0;
                      navigation.onnavigate = () => ++events;
                      location.hash = {value};
                      return JSON.stringify({{
                        href: location.href,
                        hash: location.hash,
                        sameDocument: document === before,
                        sameHistory: history.length === length,
                        events
                      }});
                    }})()
                    "#,
                ))
                .expect("assigning an equivalent empty hash should be a no-op");
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&result).unwrap(),
                serde_json::json!({
                    "href": href,
                    "hash": "",
                    "sameDocument": true,
                    "sameHistory": true,
                    "events": 0
                }),
                "initial fragment {initial:?}, assigned hash {value}"
            );
            assert!(vm.take_pending_location_navigation_url().is_none());

            vm.close().unwrap();
        }
    }
}

mod browser_api_trusted_types {
    use super::*;

    #[test]
    fn trusted_types_csp_policy_creation_matches_only_valid_name_tokens() {
        for (policy, name, expected) in [
            ("trusted-types valid policy*name", "valid", "allowed"),
            (
                "trusted-types valid policy*name",
                "policy*name",
                "TypeError",
            ),
            ("trusted-types none allow-duplicates", "none", "allowed"),
            (
                "trusted-types none allow-duplicates",
                "allow-duplicates",
                "allowed",
            ),
            (
                "trusted-types ignored política; trusted-types valid",
                "valid",
                "allowed",
            ),
            (
                "trusted-types ignored política; trusted-types valid",
                "ignored",
                "allowed",
            ),
            (
                "trusted-types valid; trusted-types ignored política",
                "ignored",
                "TypeError",
            ),
            (
                "trusted-types valid; trusted-types ignored política",
                "valid",
                "allowed",
            ),
            ("trusted-types \u{000b}*", "arbitrary", "allowed"),
            ("trusted-types *\u{000b}", "arbitrary", "allowed"),
            (
                "trusted-types valid \u{000b}'allow-duplicates'",
                "arbitrary",
                "allowed",
            ),
            ("trusted-types *", "name with spaces", "allowed"),
            ("", "name with spaces", "allowed"),
            ("trusted-types valid", "policy$name", "TypeError"),
        ] {
            let mut vm = new_storage_test_vm("https://trusted-types-name-grammar.test/");
            vm.set_response_content_security_policies(&[policy.to_owned()]);
            let script = format!(
                "(() => {{ try {{ trustedTypes.createPolicy({}, {{createHTML: value => value}}); return 'allowed'; }} catch (error) {{ return error.name; }} }})()",
                serde_json::to_string(name).unwrap(),
            );
            assert_eq!(
                vm.eval_json(&script).unwrap(),
                expected,
                "{policy:?}, {name:?}"
            );

            vm.close().unwrap();
        }
    }

    #[test]
    fn element_markup_sinks_enforce_trusted_html_and_standard_sink_names() {
        let mut vm = new_storage_test_vm("https://element-markup-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const throwsTypeError = callback => {
        try {
          callback();
          return false;
        } catch (error) {
          return error instanceof TypeError;
        }
      };
      const rejected = [];

      const inner = document.createElement("div");
      rejected.push(throwsTypeError(() => { inner.innerHTML = "<b>blocked</b>"; }));
      rejected.push(throwsTypeError(() => { inner.innerHTML = null; }));

      const shadowHost = document.createElement("div");
      const shadow = shadowHost.attachShadow({ mode: "open" });
      rejected.push(throwsTypeError(() => { shadow.innerHTML = "<b>blocked</b>"; }));

      const outerContainer = document.createElement("div");
      const outer = document.createElement("span");
      outerContainer.appendChild(outer);
      rejected.push(throwsTypeError(() => { outer.outerHTML = "<b>blocked</b>"; }));

      const unsafe = document.createElement("div");
      rejected.push(throwsTypeError(() => unsafe.setHTMLUnsafe("<b>blocked</b>")));
      rejected.push(throwsTypeError(() => shadow.setHTMLUnsafe("<b>blocked</b>")));

      const adjacent = document.createElement("div");
      rejected.push(throwsTypeError(() => adjacent.insertAdjacentHTML("beforeend", "<b>blocked</b>")));

      const policy = trustedTypes.createPolicy("element-markup", {
        createHTML: value => value
      });
      const trusted = policy.createHTML("<b>trusted</b>");
      const documentRoot = document.documentElement ||
        document.appendChild(document.createElement("html"));
      let documentOuterError = "none";
      try {
        documentRoot.outerHTML = trusted;
      } catch (error) {
        documentOuterError = `${error.name}:${error.code}`;
      }
      inner.innerHTML = trusted;
      shadow.innerHTML = trusted;
      unsafe.setHTMLUnsafe(trusted);
      shadow.setHTMLUnsafe(trusted);
      adjacent.insertAdjacentHTML("beforeend", trusted);

      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createHTML: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return value;
        }
      });
      const defaultInner = document.createElement("div");
      defaultInner.innerHTML = null;
      const defaultOuterContainer = document.createElement("div");
      const defaultOuter = document.createElement("span");
      defaultOuterContainer.appendChild(defaultOuter);
      defaultOuter.outerHTML = null;
      const defaultUnsafe = document.createElement("div");
      defaultUnsafe.setHTMLUnsafe(null);
      const defaultAdjacent = document.createElement("div");
      defaultAdjacent.insertAdjacentHTML("beforeend", null);

      return JSON.stringify({
        rejected,
        documentOuterError,
        accepted: [
          inner.innerHTML,
          shadow.innerHTML,
          unsafe.innerHTML,
          adjacent.innerHTML
        ],
        defaultValues: [
          defaultInner.innerHTML,
          defaultOuterContainer.innerHTML,
          defaultUnsafe.innerHTML,
          defaultAdjacent.innerHTML
        ],
        defaultCalls
      });
    })()
    "#,
            )
            .expect("Element markup TrustedHTML sink probe should evaluate");

        assert_eq!(
            result,
            r#"{"rejected":[true,true,true,true,true,true,true],"documentOuterError":"NoModificationAllowedError:7","accepted":["<b>trusted</b>","<b>trusted</b>","<b>trusted</b>","<b>trusted</b>"],"defaultValues":["","","null","null"],"defaultCalls":[["","TrustedHTML","Element innerHTML"],["","TrustedHTML","Element outerHTML"],["null","TrustedHTML","Element setHTMLUnsafe"],["null","TrustedHTML","Element insertAdjacentHTML"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn document_parse_html_unsafe_gates_converted_union_source() {
        let mut vm = new_storage_test_vm("https://document-parse-html-unsafe-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const errorName = callback => {
        try {
          callback();
          return "none";
        } catch (error) {
          return error && error.name;
        }
      };
      const custom = trustedTypes.createPolicy("document-parse-html-unsafe-custom", {
        createHTML: value => value
      });
      const blocked = [
        errorName(() => Document.parseHTMLUnsafe("<p>blocked</p>")),
        errorName(() => Document.parseHTMLUnsafe(null))
      ];
      const trusted = Document.parseHTMLUnsafe(
        custom.createHTML("<main>trusted</main>")
      ).body.innerText;

      let sourceConversions = 0;
      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createHTML: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return value === "source" ? "<p>default</p>" : value;
        }
      });
      const source = {
        toString() {
          sourceConversions += 1;
          return "source";
        }
      };
      const defaultValues = [
        Document.parseHTMLUnsafe(source).body.innerText,
        Document.parseHTMLUnsafe(null).body.innerText
      ];
      const callsBeforeMissing = defaultCalls.length;
      const missing = errorName(() => Document.parseHTMLUnsafe());
      const missingSkippedPolicy = defaultCalls.length === callsBeforeMissing;
      const callsBeforeSymbol = defaultCalls.length;
      const symbol = errorName(() => Document.parseHTMLUnsafe(Symbol()));
      const symbolSkippedPolicy = defaultCalls.length === callsBeforeSymbol;

      return JSON.stringify({
        blocked,
        trusted,
        defaultValues,
        sourceConversions,
        missing,
        missingSkippedPolicy,
        symbol,
        symbolSkippedPolicy,
        defaultCalls
      });
    })()
    "#,
            )
            .expect("Document.parseHTMLUnsafe TrustedHTML union probe should evaluate");

        assert_eq!(
            result,
            r#"{"blocked":["TypeError","TypeError"],"trusted":"trusted","defaultValues":["default","null"],"sourceConversions":1,"missing":"TypeError","missingSkippedPolicy":true,"symbol":"TypeError","symbolSkippedPolicy":true,"defaultCalls":[["source","TrustedHTML","Document parseHTMLUnsafe"],["null","TrustedHTML","Document parseHTMLUnsafe"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn document_write_gates_concatenated_union_values_before_writeln_newline() {
        let mut vm = new_storage_test_vm("https://document-write-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const errorName = callback => {
        try {
          callback();
          return "none";
        } catch (error) {
          return error && error.name;
        }
      };
      const custom = trustedTypes.createPolicy("document-write-custom", {
        createHTML: value => `(${value})`
      });
      const doc = document.implementation.createHTMLDocument("");
      const empty = trustedTypes.createPolicy("document-write-empty", {createHTML: () => ""}).createHTML("");
      const reset = () => { doc.body.innerHTML = empty; };
      const blocked = errorName(() => doc.write("blocked"));

      doc.write(custom.createHTML("1"), custom.createHTML("2"));
      const allTrusted = doc.body.innerHTML;
      reset();

      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createHTML: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return `[${value}]`;
        }
      });

      doc.write("1", "2");
      const strings = doc.body.innerHTML;
      reset();
      doc.write(custom.createHTML("1"), "2");
      const mixed = doc.body.innerHTML;
      reset();
      doc.writeln("3", "4");
      const stringLine = doc.body.innerHTML;
      reset();
      doc.writeln(custom.createHTML("3"), custom.createHTML("4"));
      const trustedLine = doc.body.innerHTML;
      reset();
      doc.writeln();
      const emptyLine = doc.body.innerHTML;

      return JSON.stringify({
        blocked,
        allTrusted,
        strings,
        mixed,
        stringLine,
        trustedLine,
        emptyLine,
        defaultCalls
      });
    })()
    "#,
            )
            .expect("Document.write TrustedHTML union probe should evaluate");

        assert_eq!(
            result,
            r#"{"blocked":"TypeError","allTrusted":"(1)(2)","strings":"[12]","mixed":"[(1)2]","stringLine":"[34]\n","trustedLine":"(3)(4)\n","emptyLine":"\n","defaultCalls":[["12","TrustedHTML","Document write"],["(1)2","TrustedHTML","Document write"],["34","TrustedHTML","Document writeln"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn script_elements_preserve_only_parser_or_trusted_script_source() {
        let mut vm = new_storage_test_vm("https://script-source-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const root = document.body ||
        (document.documentElement || document.appendChild(document.createElement("html")))
          .appendChild(document.createElement("body"));
      globalThis.__trustedScriptRuns = [];
      const policy = trustedTypes.createPolicy("script-source", {
        createScript: value => value
      });
      const rejected = document.createElement("script");
      let rejectedPlainText = false;
      try {
        rejected.text = "globalThis.__trustedScriptRuns.push('plain-text')";
      } catch (error) {
        rejectedPlainText = error instanceof TypeError;
      }
      let rejectedPlainInnerText = false;
      try {
        document.createElement("script").innerText = "blocked";
      } catch (error) {
        rejectedPlainInnerText = error instanceof TypeError;
      }
      let rejectedPlainTextContent = false;
      try {
        document.createElement("script").textContent = "blocked";
      } catch (error) {
        rejectedPlainTextContent = error instanceof TypeError;
      }

      const trusted = document.createElement("script");
      trusted.text = policy.createScript("globalThis.__trustedScriptRuns.push('trusted')");
      root.appendChild(trusted);

      const trustedInnerText = document.createElement("script");
      trustedInnerText.innerText = policy.createScript(
        "globalThis.__trustedScriptRuns.push('inner-text')"
      );
      root.appendChild(trustedInnerText);

      const trustedTextContent = document.createElement("script");
      trustedTextContent.textContent = policy.createScript(
        "globalThis.__trustedScriptRuns.push('text-content')"
      );
      root.appendChild(trustedTextContent);

      const nodeText = document.createElement("script");
      Object.getOwnPropertyDescriptor(Node.prototype, "textContent").set.call(
        nodeText,
        "globalThis.__trustedScriptRuns.push('node-text')"
      );
      let blockedAppendThrew = false;
      try {
        root.appendChild(nodeText);
      } catch (_error) {
        blockedAppendThrew = true;
      }

      const split = document.createElement("script");
      split.text = policy.createScript("globalThis.__trustedScriptRuns.push('split')");
      split.firstChild.splitText(4);
      split.normalize();
      root.appendChild(split);

      const cloneSource = document.createElement("script");
      cloneSource.text = policy.createScript("globalThis.__trustedScriptRuns.push('clone')");
      root.appendChild(cloneSource.cloneNode(true));

      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createScript: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return value === "default-token"
            ? "globalThis.__trustedScriptRuns.push('default')"
            : null;
        }
      });
      const defaulted = document.createElement("script");
      defaulted.appendChild(document.createTextNode("default-token"));
      root.appendChild(defaulted);

      return JSON.stringify({
        rejectedPlainText,
        rejectedPlainInnerText,
        rejectedPlainTextContent,
        blockedAppendThrew,
        runs: globalThis.__trustedScriptRuns,
        defaultCalls
      });
    })()
    "#,
            )
            .expect("script-element Trusted Types source probe should evaluate");

        assert_eq!(
            result,
            r#"{"rejectedPlainText":true,"rejectedPlainInnerText":true,"rejectedPlainTextContent":true,"blockedAppendThrew":false,"runs":["trusted","inner-text","text-content","split","default"],"defaultCalls":[["default-token","TrustedScript","HTMLScriptElement text"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn iframe_srcdoc_property_applies_trusted_html_conversion() {
        let mut vm = new_storage_test_vm("https://iframe-srcdoc-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);
        let result = vm.eval_json(
            r#"
            (() => {
                const frame = document.createElement("iframe");
                let rejected;
                try { frame.srcdoc = "<p>plain</p>"; } catch (error) { rejected = error.name; }
                const afterReject = frame.getAttribute("srcdoc");
                const policy = trustedTypes.createPolicy("frame", { createHTML: value => value });
                frame.srcdoc = policy.createHTML("<p>trusted</p>");
                const trusted = frame.getAttribute("srcdoc");
                let calls = [];
                trustedTypes.createPolicy("default", { createHTML(value, type, sink) {
                    calls.push([value, type, sink]);
                    return "<p>default</p>";
                }});
                frame.srcdoc = "plain";
                return JSON.stringify([rejected, afterReject, trusted, frame.getAttribute("srcdoc"), calls]);
            })();
            "#,
        ).unwrap();
        assert_eq!(
            result,
            r#"["TypeError",null,"<p>trusted</p>","<p>default</p>",[["plain","TrustedHTML","HTMLIFrameElement srcdoc"]]]"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn service_worker_register_gates_script_url_before_url_resolution() {
        let mut vm = new_storage_test_vm("https://service-worker-register-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        vm.eval_json(
                r#"
    (() => {
      const errorName = promise => promise.then(() => 'resolved', error => error && error.name);
      const policy = trustedTypes.createPolicy("service-worker-register", {
        createHTML: value => value,
        createScriptURL: value => value
      });
      const blockedString = errorName(navigator.serviceWorker.register("worker.js"));
      const blockedWrongType = errorName(
        navigator.serviceWorker.register(policy.createHTML("worker.js"))
      );
      const missing = errorName(navigator.serviceWorker.register());

      const trustedPromise = navigator.serviceWorker.register(
        policy.createScriptURL("http://[")
      );
      trustedPromise.catch(() => {});

      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createScriptURL: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return "http://[";
        }
      });
      const defaultPromise = navigator.serviceWorker.register("worker.potato");
      defaultPromise.catch(() => {});

      Promise.all([blockedString, blockedWrongType, missing]).then(([blockedString, blockedWrongType, missing]) => {
        globalThis.serviceWorkerTrustedUrlResult = {
          blockedString,
          blockedWrongType,
          missing,
          trustedPromise: trustedPromise instanceof Promise,
          defaultPromise: defaultPromise instanceof Promise,
          defaultCalls
        };
      });
    })()
    "#,
            )
            .expect("ServiceWorkerContainer.register TrustedScriptURL probe should evaluate");

        let result = vm
            .eval_json("JSON.stringify(globalThis.serviceWorkerTrustedUrlResult)")
            .expect("ServiceWorkerContainer.register errors should reject their Promises");
        assert_eq!(
            result,
            r#"{"blockedString":"TypeError","blockedWrongType":"TypeError","missing":"TypeError","trustedPromise":true,"defaultPromise":true,"defaultCalls":[["worker.potato","TrustedScriptURL","ServiceWorkerContainer register"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn dom_parser_gates_converted_union_source_after_webidl_argument_conversion() {
        let mut vm = new_storage_test_vm("https://dom-parser-trusted-types.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const errorName = callback => {
        try {
          callback();
          return "none";
        } catch (error) {
          return error && error.name;
        }
      };
      const parser = new DOMParser();
      const custom = trustedTypes.createPolicy("dom-parser-custom", {
        createHTML: value => value
      });
      const blocked = [
        errorName(() => parser.parseFromString("<p>blocked</p>", "text/html")),
        errorName(() => parser.parseFromString(null, "text/html")),
        errorName(() => parser.parseFromString("<root/>", "application/xml"))
      ];
      const accepted = [
        parser.parseFromString(
          custom.createHTML("<main>trusted</main>"),
          "text/html"
        ).body.innerText,
        parser.parseFromString(
          custom.createHTML("<root/>"),
          "application/xml"
        ).documentElement.tagName
      ];

      let sourceConversions = 0;
      const defaultCalls = [];
      trustedTypes.createPolicy("default", {
        createHTML: (value, type, sink) => {
          defaultCalls.push([value, type, sink]);
          return value === "source" ? "<p>default</p>" : value;
        }
      });
      const source = {
        toString() {
          sourceConversions += 1;
          return "source";
        }
      };
      const defaultValues = [
        parser.parseFromString(source, "text/html").body.innerText,
        parser.parseFromString(null, "text/html").body.innerText,
        parser.parseFromString("<root/>", "application/xml").documentElement.tagName
      ];
      const callsBeforeInvalidType = defaultCalls.length;
      const invalidType = errorName(() => parser.parseFromString(source, "TEXT/html"));
      const invalidTypeSkippedPolicy = defaultCalls.length === callsBeforeInvalidType;

      return JSON.stringify({
        blocked,
        accepted,
        defaultValues,
        sourceConversions,
        invalidType,
        invalidTypeSkippedPolicy,
        symbolSource: errorName(() => parser.parseFromString(Symbol(), "text/html")),
        defaultCalls
      });
    })()
    "#,
            )
            .expect("DOMParser TrustedHTML union probe should evaluate");

        assert_eq!(
            result,
            r#"{"blocked":["TypeError","TypeError","TypeError"],"accepted":["trusted","root"],"defaultValues":["default","null","root"],"sourceConversions":2,"invalidType":"TypeError","invalidTypeSkippedPolicy":true,"symbolSource":"TypeError","defaultCalls":[["source","TrustedHTML","DOMParser parseFromString"],["null","TrustedHTML","DOMParser parseFromString"],["<root/>","TrustedHTML","DOMParser parseFromString"]]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn service_worker_register_converts_options_before_the_default_policy() {
        let mut vm = new_storage_test_vm("https://service-worker-register-options.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);
        vm.eval_json(
            r#"
    (async () => {
      const sw = navigator.serviceWorker;
      const marker = {sentinel: true};
      const rows = [];
      async function probe(label, callback, log) {
        const promise = callback();
        log.push('returned');
        try {
          await promise;
          rows.push([label, 'fulfilled']);
        } catch (error) {
          rows.push([label, promise instanceof Promise, error === marker ? 'sentinel' : error.name, [...log]]);
        }
      }
      const options = log => ({
        get scope() { log.push('scope'); return './'; },
        get type() { log.push('type'); return 'classic'; },
        get updateViaCache() { log.push('cache'); return 'imports'; }
      });
      let log = [];
      await probe('blocked-after-options', () => sw.register(
        {toString() { log.push('script'); return 'worker.js'; }}, options(log)
      ), log);
      log = [];
      await probe('options-exception-before-policy', () => sw.register('worker.js', {
        get scope() { log.push('scope'); throw marker; }
      }), log);
      log = [];
      await probe('script-exception', () => sw.register(
        {toString() { log.push('script'); throw marker; }}, options(log)
      ), log);
      const policy = trustedTypes.createPolicy('registration-tests', {createScriptURL: v => v});
      const trusted = policy.createScriptURL('https://[');
      trusted.toString = () => { throw marker; };
      log = [];
      await probe('trusted-input', () => sw.register(trusted, options(log)), log);
      let defaultThrows = false;
      let policyLog = [];
      trustedTypes.createPolicy('default', {
        createScriptURL(value, type, sink) {
          policyLog.push(['policy', value, type, sink]);
          if (defaultThrows) throw marker;
          return 'https://[';
        }
      });
      log = []; policyLog = log;
      await probe('default-after-options', () => sw.register(
        {toString() { log.push('script'); return 'worker\ud800.js'; }}, options(log)
      ), log);
      log = []; policyLog = log; defaultThrows = true;
      await probe('default-exception', () => sw.register('worker.js', options(log)), log);
      log = []; policyLog = log;
      await probe('invalid-options-before-default', () => sw.register('worker.js', {
        get type() { log.push('type'); return null; }
      }), log);
      return rows;
    })().then(rows => { globalThis.serviceWorkerOptionsResult = rows; });
    "#,
        )
        .expect("ServiceWorkerContainer.register argument and policy probes should evaluate");
        let result = vm
            .eval_json("JSON.stringify(globalThis.serviceWorkerOptionsResult)")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&result).unwrap(),
            serde_json::json!([
                [
                    "blocked-after-options",
                    true,
                    "TypeError",
                    ["script", "scope", "type", "cache", "returned"]
                ],
                [
                    "options-exception-before-policy",
                    true,
                    "sentinel",
                    ["scope", "returned"]
                ],
                ["script-exception", true, "sentinel", ["script", "returned"]],
                [
                    "trusted-input",
                    true,
                    "TypeError",
                    ["scope", "type", "cache", "returned"]
                ],
                [
                    "default-after-options",
                    true,
                    "TypeError",
                    [
                        "script",
                        "scope",
                        "type",
                        "cache",
                        [
                            "policy",
                            "worker�.js",
                            "TrustedScriptURL",
                            "ServiceWorkerContainer register"
                        ],
                        "returned"
                    ]
                ],
                [
                    "default-exception",
                    true,
                    "sentinel",
                    [
                        "scope",
                        "type",
                        "cache",
                        [
                            "policy",
                            "worker.js",
                            "TrustedScriptURL",
                            "ServiceWorkerContainer register"
                        ],
                        "returned"
                    ]
                ],
                [
                    "invalid-options-before-default",
                    true,
                    "TypeError",
                    ["type", "returned"]
                ]
            ])
        );

        vm.close().unwrap();
    }

    #[test]
    fn trusted_types_invalid_name_directives_preserve_sink_requirements() {
        for invalid in ['\0', '\u{000b}', '\u{001f}', '\u{007f}', '\u{00a0}'] {
            let mut vm = new_storage_test_vm("https://trusted-types-invalid-directive.test/");
            let policy = format!("trusted-types *{invalid}; require-trusted-types-for 'script'");
            vm.set_response_content_security_policies(std::slice::from_ref(&policy));
            let result = vm
                .eval_json(
                    r#"(() => {
                    const first = trustedTypes.createPolicy('unlisted', {createHTML: value => value});
                    const element = document.createElement('div');
                    let errorName = 'none';
                    try { element.innerHTML = '<i>untrusted</i>'; }
                    catch (error) { errorName = error.name; }
                    element.innerHTML = first.createHTML('<b>trusted</b>');
                    return [errorName, element.innerHTML].join('|');
                })()"#,
                )
                .expect("discarding an invalid name directive must retain valid sink requirements");
            assert_eq!(result, "TypeError|<b>trusted</b>", "{policy:?}");

            vm.close().unwrap();
        }
    }
}

mod dom_elements_dom_surface_extracted_element_and_document_behavior {
    use super::*;

    #[test]
    fn vertical_block_flow_uses_writing_mode_instead_of_inline_direction_for_x_anchor() {
        let mut vm = new_storage_test_vm("https://vertical-block-flow-anchor.test/");
        vm.eval_json(
            r#"
            (() => {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              document.documentElement.style.margin = "0";
              document.body.style.margin = "0";
              document.body.innerHTML = `
                <style>
                  .case {
                    width: 200px;
                    height: 200px;
                    margin: 1px;
                    padding: 0;
                    border: 0;
                    overflow: auto;
                    scrollbar-gutter: stable;
                  }
                  .case > div { width: 300px; height: 300px; }
                  .vlr { writing-mode: vertical-lr; }
                  .vrl { writing-mode: vertical-rl; }
                  .thin { scrollbar-width: thin; }
                  .none { scrollbar-width: none; }
                  .rtl { direction: rtl; }
                  .boxed {
                    box-sizing: border-box;
                    width: 240px;
                    border-style: solid;
                    border-width: 0 4px 0 3px;
                    padding: 0 7px 0 11px;
                    scrollbar-width: none;
                  }
                  .boxed > div {
                    margin-left: 13px;
                    margin-right: 17px;
                    position: relative;
                    left: 5px;
                  }
                </style>
                <div id="vlr-auto" class="case vlr"><div></div></div>
                <div id="vlr-thin" class="case vlr thin"><div></div></div>
                <div id="vlr-none" class="case vlr none"><div></div></div>
                <div id="vrl-auto" class="case vrl"><div></div></div>
                <div id="vrl-thin" class="case vrl thin"><div></div></div>
                <div id="vrl-none" class="case vrl none"><div></div></div>
                <div id="vlr-rtl" class="case vlr rtl"><div></div></div>
                <div id="vrl-rtl" class="case vrl rtl"><div></div></div>
                <div id="boxed-vlr" class="case boxed vlr rtl"><div></div></div>
                <div id="boxed-vrl" class="case boxed vrl"><div></div></div>`;
            })()
            "#,
        )
        .expect("vertical block-flow fixture should initialize");
        vm.publish_layout().unwrap();

        assert_eq!(
            vm.eval_json(
                r#"
                JSON.stringify([
                  "vlr-auto", "vlr-thin", "vlr-none",
                  "vrl-auto", "vrl-thin", "vrl-none",
                  "vlr-rtl", "vrl-rtl", "boxed-vlr", "boxed-vrl"
                ].map(id => {
                  const container = document.getElementById(id);
                  const content = container.firstElementChild;
                  return [
                    container.offsetWidth,
                    container.clientWidth,
                    container.offsetLeft,
                    content.offsetLeft,
                    content.offsetWidth,
                  ];
                }))
                "#,
            )
            .expect("vertical block-flow metrics should evaluate"),
            "[[200,185,1,1,300],[200,190,1,1,300],[200,200,1,1,300],[200,185,1,-114,300],[200,190,1,-109,300],[200,200,1,-99,300],[200,185,1,1,300],[200,185,1,-114,300],[240,233,1,33,300],[240,233,1,-82,300]]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn exec_command_select_all_targets_editing_host_and_skips_inert_text() {
        let mut vm = new_storage_test_vm("https://exec-command-select-all-selection.test/");

        vm.eval_json(
            r##"
    (() => {
      const html = document.documentElement || document.appendChild(document.createElement("html"));
      const body = document.body || html.appendChild(document.createElement("body"));
      const root = document.createElement("section");
      root.id = "selection-root";
      body.appendChild(root);
      root.innerHTML = '<div inert>hidden inert</div><div>visible text</div>';
      return 'installed';
    })()
    "##,
        )
        .expect("document selectAll fixture should initialize");
        vm.publish_layout().unwrap();
        let document_result = vm
            .eval_json(
                r##"
    (() => {
      const body = document.body;
      const selection = getSelection();
      body.focus();
      const documentReturned = document.execCommand("selectAll");
      const documentText = selection.toString().trim();
      const documentRange = selection.getRangeAt(0);
      const documentRangeSpansBody =
        documentRange.startContainer === body &&
        documentRange.startOffset === 0 &&
        documentRange.endContainer === body &&
        documentRange.endOffset === body.childNodes.length;
      selection.removeAllRanges();
      return JSON.stringify({ documentReturned, documentText, documentRangeSpansBody });
    })()
    "##,
            )
            .expect("document selectAll selection probe should evaluate");
        assert_eq!(
            document_result,
            r#"{"documentReturned":true,"documentText":"visible text","documentRangeSpansBody":true}"#
        );

        vm.eval_json(
            r##"
    (() => {
      const root = document.getElementById("selection-root");
      root.innerHTML =
        '<p>preceding text</p><div id="host" contenteditable>editable text</div><p>following text</p>';
      return 'installed';
    })()
    "##,
        )
        .expect("editing-host selectAll fixture should initialize");
        vm.publish_layout().unwrap();
        let host_result = vm
            .eval_json(
                r##"
    (() => {
      const root = document.getElementById("selection-root");
      const selection = getSelection();
      const host = root.querySelector("#host");
      host.focus();
      const hostReturned = document.execCommand("selectAll");
      const hostText = selection.toString();
      const hostRange = selection.getRangeAt(0);

      return JSON.stringify({
        hostReturned,
        hostHasEditableText: hostText.includes("editable text"),
        hostHasPrecedingText: hostText.includes("preceding text"),
        hostHasFollowingText: hostText.includes("following text"),
        hostRangeSpansHost:
          hostRange.startContainer === host &&
          hostRange.startOffset === 0 &&
          hostRange.endContainer === host &&
          hostRange.endOffset === host.childNodes.length
      });
    })()
    "##,
            )
            .expect("execCommand selectAll selection probe should evaluate");

        assert_eq!(
            host_result,
            r#"{"hostReturned":true,"hostHasEditableText":true,"hostHasPrecedingText":false,"hostHasFollowingText":false,"hostRangeSpansHost":true}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn input_button_offset_width_reflects_label_value() {
        let mut vm = new_storage_test_vm("https://forms-input-button-width.test/");

        vm.eval_json(r#"
                  const empty = document.createElement('input');
                  empty.type = 'button';
                  const labelled = document.createElement('input');
                  labelled.type = 'button';
                  labelled.value = 'BUTTON';
                  const html = document.documentElement || document.appendChild(document.createElement('html'));
                  const body = document.body || html.appendChild(document.createElement('body'));
                  body.append(empty, labelled);
    "#).expect("prepare button label geometry");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                r#"(() => {              return [
                    empty.value,
                    labelled.value,
                    empty.offsetWidth,
                    labelled.offsetWidth,
                    labelled.offsetWidth > empty.offsetWidth
                  ].join('|');
                })()"#,
            )
            .expect("button input intrinsic width should reflect its label");

        let fields = result.split('|').collect::<Vec<_>>();
        assert_eq!(fields.len(), 5);
        assert_eq!(fields[0], "");
        assert_eq!(fields[1], "BUTTON");
        let empty_width = fields[2]
            .parse::<u32>()
            .expect("empty button width should be numeric");
        let labelled_width = fields[3]
            .parse::<u32>()
            .expect("labelled button width should be numeric");
        assert!(empty_width > 0);
        assert!(labelled_width > empty_width);
        assert_eq!(fields[4], "true");

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_frame_geometry_and_input {
    use super::*;

    #[test]
    fn element_scroll_into_view_if_needed_updates_observable_window_scroll() {
        let mut vm = new_storage_test_vm("https://example.com/");

        vm.eval_json(
            r#"
                (() => {
                  if (!document.documentElement) {
                    document.appendChild(document.createElement("html"));
                  }
                  if (!document.body) {
                    document.documentElement.appendChild(document.createElement("body"));
                  }
                  const visible = document.createElement("div");
                  visible.id = "visible";
                  document.body.appendChild(visible);

                  const spacer = document.createElement("div");
                  spacer.style.height = "3000px";
                  document.body.appendChild(spacer);
                  const target = document.createElement("div");
                  target.id = "target";
                  target.style.height = "20px";
                  document.body.appendChild(target);
                  return "installed";
                })()
                "#,
        )
        .expect("scrollIntoViewIfNeeded fixture should initialize");
        vm.publish_layout().unwrap();

        let result = vm
            .eval_json(
                r#"
                (() => {
                  const visible = document.getElementById("visible");
                  const target = document.getElementById("target");
                  visible.scrollIntoViewIfNeeded();
                  const visibleScroll = window.scrollY;
                  target.scrollIntoViewIfNeeded();
                  const hiddenScroll = window.scrollY;
                  target.scrollIntoViewIfNeeded();
                  const repeatedScroll = window.scrollY;
                  window.scrollTo(0, 0);
                  target.scrollIntoView({ block: "center", inline: "nearest" });

                  return JSON.stringify({
                    visibleScroll,
                    hiddenScroll,
                    repeatedScroll,
                    standardScroll: window.scrollY,
                    scrollingElementScroll: document.scrollingElement.scrollTop
                  });
                })()
                "#,
            )
            .expect("scrollIntoViewIfNeeded probe should evaluate");

        let result: serde_json::Value =
            serde_json::from_str(&result).expect("scroll result should be JSON");
        assert_eq!(result["visibleScroll"], 0);
        assert!(
            result["hiddenScroll"]
                .as_f64()
                .is_some_and(|value| value > 0.0)
        );
        assert_eq!(result["repeatedScroll"], result["hiddenScroll"]);
        assert!(
            result["standardScroll"]
                .as_f64()
                .is_some_and(|value| value > 0.0)
        );
        assert_eq!(
            result["scrollingElementScroll"], result["standardScroll"],
            "element and Window expose the same live scroll position"
        );
        vm.publish_layout().unwrap();
        assert_eq!(
            vm.eval_json("String(document.scrollingElement.scrollTop)")
                .unwrap(),
            result["standardScroll"].to_string()
        );

        vm.close().unwrap();
    }

    #[test]
    fn iframe_line_height_uses_its_own_document_quirks_mode() {
        for parent_doctype in ["", "<!doctype html>"] {
            for (doctype, quirks) in [
                ("", true),
                (
                    r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
                    true,
                ),
                ("<!doctype html>", false),
            ] {
                let mut vm = new_parsed_test_vm(
                    "https://iframe-line-height-mode.test/",
                    &format!(
                        "{parent_doctype}<iframe id=frame scrolling=auto style='width:100px;height:150px;border:0'></iframe>"
                    ),
                );
                let child_markup = format!(
                    "{doctype}<body style='margin:0'><iframe id=inner scrolling=no style='width:100%;height:150px;border:0'></iframe>"
                );
                vm.eval_json(&format!(
                    "globalThis.child=frame.contentDocument;child.open();child.write({});child.close()",
                    serde_json::to_string(&child_markup).unwrap()
                ))
                .unwrap();
                let query = r#"JSON.stringify([
                    child.body.getBoundingClientRect().height,
                    child.getElementById('inner').getBoundingClientRect().width
                ])"#;
                let first = vm.eval_json(query).unwrap();
                let metrics: Vec<f64> = serde_json::from_str(&first).unwrap();
                if quirks {
                    assert_eq!(metrics, [150.0, 100.0], "{parent_doctype} / {doctype}");
                } else {
                    assert!(
                        metrics[0] > 150.0,
                        "standards retains font descent: {metrics:?}"
                    );
                    assert_eq!(metrics[1], 85.0, "standards overflow needs a scrollbar");
                }
                vm.publish_layout().unwrap();
                assert_eq!(
                    vm.eval_json(query).unwrap(),
                    first,
                    "paint must use the same line height"
                );

                vm.close().unwrap();
            }
        }
    }

    #[test]
    fn iframe_scrolling_attribute_suppresses_only_viewport_scrollbars() {
        for (scrolling, suppressed) in [
            ("no", true),
            ("NO", true),
            ("off", true),
            ("NoScroll", true),
            ("auto", false),
            ("yes", false),
            (" no", false),
            ("", false),
        ] {
            for gutter in ["auto", "stable", "stable both-edges"] {
                let mut vm = new_parsed_test_vm(
                    "https://iframe-scrollbar-policy.test/",
                    "<!doctype html><iframe id=frame style='width:100px;height:100px;border:0'></iframe>",
                );
                vm.eval_json(&format!(
                    r#"
                    frame.scrolling = {scrolling:?};
                    globalThis.child = frame.contentDocument;
                    child.open();
                    child.write('<!doctype html><style>html{{overflow:scroll;scrollbar-gutter:{gutter}}}body{{margin:0}}</style><div style="height:400px"><div id="scroller" style="width:70px;height:20px;overflow:scroll"><div style="height:40px"></div></div></div>');
                    child.close();
                    "#,
                ))
                .unwrap();
                let width = if gutter == "stable both-edges" {
                    70
                } else if gutter == "auto" && suppressed {
                    100
                } else {
                    85
                };
                let query = r#"JSON.stringify([
                    child.documentElement.getBoundingClientRect().width,
                    child.documentElement.getBoundingClientRect().left,
                    child.getElementById('scroller').clientWidth,
                    child.defaultView.getComputedStyle(child.documentElement).overflowY,
                    child.defaultView.getComputedStyle(child.documentElement).scrollbarWidth
                ])"#;
                let left = if gutter == "stable both-edges" { 15 } else { 0 };
                let expected = format!(r#"[{width},{left},55,"scroll","auto"]"#);
                assert_eq!(
                    vm.eval_json(query).unwrap(),
                    expected,
                    "{scrolling:?} / {gutter}"
                );
                vm.publish_layout().unwrap();
                assert_eq!(
                    vm.eval_json(query).unwrap(),
                    expected,
                    "paint: {scrolling:?} / {gutter}"
                );
                assert_eq!(
                    vm.eval_json("child.defaultView.scrollTo(0,20);child.defaultView.scrollY")
                        .unwrap(),
                    "20",
                    "hiding scrollbar UI must preserve script scrolling"
                );

                vm.close().unwrap();
            }
        }
    }

    #[test]
    fn iframe_scrolling_changes_apply_at_the_next_layout_publication() {
        let mut vm = new_parsed_test_vm(
            "https://iframe-scrollbar-update.test/",
            "<!doctype html><iframe id=frame scrolling=no style='width:100px;height:100px;border:0'></iframe>",
        );
        vm.eval_json(
            r#"
            globalThis.child = frame.contentDocument;
            child.open();
            child.write('<!doctype html><body style="margin:0"><div style="height:400px"></div>');
            child.close();
            "#,
        )
        .unwrap();
        let query = "child.documentElement.getBoundingClientRect().width";
        assert_eq!(vm.eval_json(query).unwrap(), "100");
        vm.eval_json("frame.scrolling='auto'").unwrap();
        assert_eq!(vm.eval_json(query).unwrap(), "100");
        vm.publish_layout().unwrap();
        assert_eq!(vm.eval_json(query).unwrap(), "85");
        vm.eval_json("frame.scrolling='no'").unwrap();
        assert_eq!(vm.eval_json(query).unwrap(), "85");
        vm.publish_layout().unwrap();
        assert_eq!(vm.eval_json(query).unwrap(), "100");

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_geometry_and_scrolling {
    use super::*;

    #[test]
    fn physical_scrollbar_insets_cover_box_intrinsic_ratio_and_vertical_writing_layout() {
        let mut vm = new_storage_test_vm("https://physical-scrollbar-insets.test/");
        vm.eval_json(
            r#"
            (() => {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              document.documentElement.style.margin = "0";
              document.body.style.margin = "0";
              document.body.innerHTML = `
                <style>
                  .case {
                    margin: 0;
                    overflow: scroll;
                    scrollbar-gutter: stable both-edges;
                  }
                  .case > div { width: 100%; height: 100%; }
                  #border {
                    box-sizing: border-box;
                    width: 200px; height: 100px;
                    padding: 10px; border: 5px solid;
                  }
                  #content {
                    box-sizing: content-box;
                    width: 200px; height: 100px;
                    padding: 10px; border: 5px solid;
                  }
                  .auto {
                    box-sizing: border-box;
                    width: 200px; height: auto;
                    min-height: 80px; max-height: 120px;
                  }
                  #auto-small > div { width: 400px; height: 20px; }
                  #auto-mid > div { width: 400px; height: 90px; }
                  #auto-large > div { width: 400px; height: 150px; }
                  #ratio {
                    box-sizing: border-box;
                    width: 200px; height: auto;
                    aspect-ratio: 2;
                  }
                  #vertical {
                    box-sizing: border-box;
                    width: 200px; height: 100px;
                    writing-mode: vertical-rl;
                  }
                </style>
                <div id="border" class="case"><div></div></div>
                <div id="content" class="case"><div></div></div>
                <div id="auto-small" class="case auto"><div></div></div>
                <div id="auto-mid" class="case auto"><div></div></div>
                <div id="auto-large" class="case auto"><div></div></div>
                <div id="ratio" class="case"><div></div></div>
                <div id="vertical" class="case"><div></div></div>`;
            })()
            "#,
        )
        .expect("physical scrollbar inset fixture should initialize");
        vm.publish_layout().unwrap();

        assert_eq!(
            vm.eval_json(
                r#"
                JSON.stringify([
                  "border", "content", "auto-small", "auto-mid", "auto-large", "ratio", "vertical"
                ].map(id => {
                  const scroller = document.getElementById(id);
                  const child = scroller.firstElementChild;
                  const outer = scroller.getBoundingClientRect();
                  const inner = child.getBoundingClientRect();
                  return [
                    scroller.offsetWidth, scroller.offsetHeight,
                    scroller.clientWidth, scroller.clientHeight,
                    scroller.clientLeft, scroller.clientTop,
                    inner.x - outer.x, inner.y - outer.y, inner.width, inner.height,
                  ];
                }))
                "#,
            )
            .expect("physical scrollbar inset metrics should evaluate"),
            "[[200,100,160,75,20,5,30,15,140,55],[230,130,190,105,20,5,30,15,170,85],[200,80,170,65,15,0,15,0,400,20],[200,105,170,90,15,0,15,0,400,90],[200,120,170,105,15,0,15,0,400,150],[200,100,170,85,15,0,15,0,170,85],[200,100,185,70,0,15,0,15,185,70]]"
        );

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_inline_layout {
    use super::*;

    // Physical gaps verified in Chromium 145.0.7632.116 before adding assertions.
    #[test]
    fn inline_decorations_follow_visual_edges_of_natural_bidi_text() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            for direction in ["ltr", "rtl"] {
                for text in ["אב", "xאב", "אבx", "xאבx"] {
                    for (decoration, left, right) in [
                        ("padding-left:20px", 20.0, 0.0),
                        ("padding-right:13px", 0.0, 13.0),
                        ("padding-left:20px;padding-right:13px", 20.0, 13.0),
                        ("border-left:7px solid;border-right:3px solid", 7.0, 3.0),
                    ] {
                        let markup = format!(
                            r#"{doctype}<meta charset=utf-8><style>body{{margin:0}}#line{{direction:ltr;font:20px/30px monospace;width:300px}}</style><div id=line>a<span id=w style="direction:{direction};{decoration}">{text}</span>b</div>"#
                        );
                        let mut vm =
                            new_parsed_test_vm("https://visual-inline-edges.test/", &markup);
                        let query = r#"JSON.stringify((()=>{
                            const word=document.getElementById('w'),range=document.createRange();
                            range.selectNodeContents(word);
                            const box=word.getBoundingClientRect(),text=range.getBoundingClientRect();
                            return [text.left-box.left,box.right-text.right,
                                document.getElementById('line').getBoundingClientRect().height,
                                word.textContent.length];
                        })())"#;
                        let first = vm.eval_json(query).unwrap();
                        let actual = serde_json::from_str::<[f64; 4]>(&first).unwrap();
                        let expected = [left, right, 30.0, text.chars().count() as f64];
                        for (actual, expected) in actual.into_iter().zip(expected) {
                            assert!(
                                (actual - expected).abs() < 0.02,
                                "{doctype}/{direction}/{text}/{decoration}: {first}"
                            );
                        }
                        vm.publish_layout().unwrap();
                        assert_eq!(
                            vm.eval_json(query).unwrap(),
                            first,
                            "{doctype}/{direction}/{text}/{decoration}"
                        );

                        vm.close().unwrap();
                    }
                }
            }
        }
    }

    // Static positions and empty wrapper bounds verified in Chromium 145.0.7632.116.
    #[test]
    fn out_of_flow_inline_placeholders_resolve_neutral_bidi_positions() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            for (direction, prefix, suffix) in [("ltr", "a", "אבb"), ("rtl", "א", "abב")] {
                for (left, right) in [(0.0, 0.0), (20.0, 0.0), (0.0, 13.0), (20.0, 13.0)] {
                    for nested in [false, true] {
                        for position in ["absolute", "fixed"] {
                            let placeholder = if nested {
                                "<em><i id=p></i></em>"
                            } else {
                                "<i id=p></i>"
                            };
                            let markup = format!(
                                r#"{doctype}<meta charset=utf-8><style>html{{direction:{direction}}}body{{margin:0}}#line{{direction:{direction};font:20px/30px monospace;width:300px}}#p{{position:{position};width:5px;height:5px}}</style><div id=line>{prefix}<span id=w style="padding-left:{left}px;padding-right:{right}px">{placeholder}</span>{suffix}</div>"#
                            );
                            let mut vm = new_parsed_test_vm(
                                "https://out-of-flow-inline-bidi.test/",
                                &markup,
                            );
                            let query = r#"JSON.stringify((()=>{
                                const line=document.getElementById('line'),range=document.createRange();
                                range.selectNodeContents(line.firstChild);
                                const prefix=range.getBoundingClientRect();
                                range.selectNodeContents(line.lastChild);
                                const suffix=range.getBoundingClientRect();
                                const p=document.getElementById('p').getBoundingClientRect();
                                const box=document.getElementById('w').getBoundingClientRect();
                                return [p.left,p.right,p.width,p.height,prefix.left,prefix.right,
                                    suffix.left,suffix.right,box.left,box.right,
                                    line.getBoundingClientRect().height,line.textContent.length];
                            })())"#;
                            let first = vm.eval_json(query).unwrap();
                            let geometry = serde_json::from_str::<[f64; 12]>(&first).unwrap();
                            let (
                                position_index,
                                expected_position,
                                suffix_index,
                                expected_suffix,
                                box_left,
                                box_right,
                            ) = if direction == "ltr" {
                                (
                                    0,
                                    geometry[5] + left,
                                    6,
                                    geometry[5] + left + right,
                                    geometry[5],
                                    geometry[5] + left + right,
                                )
                            } else {
                                (
                                    1,
                                    geometry[4] - right,
                                    7,
                                    geometry[4] - left - right,
                                    geometry[4] - left - right,
                                    geometry[4],
                                )
                            };
                            let case = format!(
                                "{doctype}/{direction}/left={left}/right={right}/nested={nested}/{position}"
                            );
                            for (actual, expected) in [
                                (geometry[position_index], expected_position),
                                (geometry[suffix_index], expected_suffix),
                                (geometry[2], 5.0),
                                (geometry[3], 5.0),
                                (geometry[8], box_left),
                                (geometry[9], box_right),
                                (geometry[10], 30.0),
                                (geometry[11], 4.0),
                            ] {
                                assert!(
                                    (actual - expected).abs() < 0.02,
                                    "{case}: {first}, expected {expected}, got {actual}"
                                );
                            }
                            assert_eq!(
                                vm.eval_json("document.getElementById('line').textContent")
                                    .unwrap(),
                                format!("{prefix}{suffix}"),
                                "text: {case}"
                            );
                            vm.publish_layout().unwrap();
                            assert_eq!(vm.eval_json(query).unwrap(), first, "publication: {case}");

                            vm.close().unwrap();
                        }
                    }
                }
            }
        }
    }

    // Float slots and wrapper edges verified in Chromium 145.0.7632.116.
    #[test]
    fn float_inline_placeholders_resolve_neutral_bidi_positions() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            for (direction, prefix, suffix) in [("ltr", "a", "אבb"), ("rtl", "א", "abב")] {
                for (decoration, left, right) in [
                    ("", 0.0, 0.0),
                    ("padding-left:20px", 20.0, 0.0),
                    ("padding-right:13px", 0.0, 13.0),
                    ("padding-left:20px;padding-right:13px", 20.0, 13.0),
                    ("border-left:7px solid;border-right:3px solid", 7.0, 3.0),
                ] {
                    for nested in [false, true] {
                        for float in ["left", "right"] {
                            let placeholder = if nested {
                                "<em><i id=inner></i></em>"
                            } else {
                                "<i id=inner></i>"
                            };
                            let markup = format!(
                                r#"{doctype}<meta charset=utf-8><style>html{{direction:{direction}}}body{{margin:0}}#line{{direction:{direction};font:20px/30px monospace;width:300px}}#inner{{float:{float};width:5px;height:5px}}</style><div id=line>{prefix}<span id=w style="{decoration}">{placeholder}</span>{suffix}</div>"#
                            );
                            let mut vm =
                                new_parsed_test_vm("https://float-inline-bidi.test/", &markup);
                            let query = r#"JSON.stringify((()=>{
                                const line=document.getElementById('line'),range=document.createRange();
                                const block=line.getBoundingClientRect();
                                range.selectNodeContents(line.firstChild);
                                const prefix=range.getBoundingClientRect();
                                range.selectNodeContents(line.lastChild);
                                const suffix=range.getBoundingClientRect();
                                const box=document.getElementById('w').getBoundingClientRect();
                                const inner=document.getElementById('inner').getBoundingClientRect();
                                return [block.left,block.right,prefix.left,prefix.right,
                                    suffix.left,suffix.right,box.left,box.right,inner.left,inner.right,
                                    inner.width,inner.height,block.height,line.textContent.length];
                            })())"#;
                            let first = vm.eval_json(query).unwrap();
                            let geometry = serde_json::from_str::<[f64; 14]>(&first).unwrap();
                            let (box_left, box_right, suffix_edge) = if direction == "ltr" {
                                (geometry[3], geometry[3] + left + right, geometry[4])
                            } else {
                                (geometry[2] - left - right, geometry[2], geometry[5])
                            };
                            let float_edge = if float == "left" {
                                (geometry[8], geometry[0])
                            } else {
                                (geometry[9], geometry[1])
                            };
                            let case = format!(
                                "{doctype}/{direction}/{decoration}/nested={nested}/float={float}"
                            );
                            for (actual, expected) in [
                                (geometry[6], box_left),
                                (geometry[7], box_right),
                                (
                                    suffix_edge,
                                    if direction == "ltr" {
                                        box_right
                                    } else {
                                        box_left
                                    },
                                ),
                                float_edge,
                                (geometry[10], 5.0),
                                (geometry[11], 5.0),
                                (geometry[12], 30.0),
                                (geometry[13], 4.0),
                            ] {
                                assert!(
                                    (actual - expected).abs() < 0.02,
                                    "{case}: {first}, expected {expected}, got {actual}"
                                );
                            }
                            assert_eq!(
                                vm.eval_json("document.getElementById('line').textContent")
                                    .unwrap(),
                                format!("{prefix}{suffix}"),
                                "text: {case}"
                            );
                            vm.publish_layout().unwrap();
                            assert_eq!(vm.eval_json(query).unwrap(), first, "publication: {case}");

                            vm.close().unwrap();
                        }
                    }
                }
            }
        }
    }

    // Relative geometry measured in Chromium 145.0.7632.116 in all three modes.
    #[test]
    fn atomic_inline_boxes_resolve_bidi_contexts_without_expanding_sibling_fragments() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            for context in [
                "normal",
                "embed",
                "bidi-override",
                "isolate",
                "isolate-override",
                "plaintext",
                "dir",
            ] {
                for direction in ["ltr", "rtl"] {
                    for break_kind in ["br", "pre", "single"] {
                        for inside in [false, true] {
                            for tail_space in [false, true] {
                                if tail_space && break_kind != "pre" {
                                    continue;
                                }
                                let white_space = if break_kind == "pre" {
                                    "white-space:pre"
                                } else {
                                    ""
                                };
                                let attributes = if context == "dir" {
                                    format!(r#"dir={direction} style="{white_space}""#)
                                } else {
                                    format!(
                                        r#"style="unicode-bidi:{context};direction:{direction};{white_space}""#
                                    )
                                };
                                let prefix = match break_kind {
                                    "br" => "x<br>",
                                    "pre" => "x\n",
                                    _ => "",
                                };
                                let atom = "<i id=atom></i>";
                                let markup = format!(
                                    r#"{doctype}<style>body{{margin:0}}#line{{font:20px/30px monospace;width:300px}}#atom{{display:inline-block;width:10px;height:20px}}</style><div id=line><span {attributes}>{prefix}<span id=word>x</span>{}{}</span>{}</div>"#,
                                    if tail_space { " " } else { "" },
                                    if inside { atom } else { "" },
                                    if inside { "" } else { atom },
                                );
                                let mut vm =
                                    new_parsed_test_vm("https://atomic-inline-bidi.test/", &markup);
                                let query = r#"JSON.stringify((()=>{
                                    const line=document.getElementById('line').getBoundingClientRect();
                                    const word=document.getElementById('word'),range=document.createRange();
                                    range.selectNodeContents(word);
                                    const text=range.getBoundingClientRect(),box=word.getBoundingClientRect();
                                    const atom=document.getElementById('atom').getBoundingClientRect();
                                    return [line.height,text.left-line.left,text.right-line.left,
                                        atom.left-line.left,atom.width,box.left-line.left,box.width,
                                        word.getClientRects().length,range.getClientRects().length,word.textContent.length];
                                })())"#;
                                let first = vm.eval_json(query).unwrap();
                                let geometry = serde_json::from_str::<[f64; 10]>(&first).unwrap();
                                let text_width = geometry[2] - geometry[1];
                                let rtl_context = direction == "rtl"
                                    && !matches!(context, "normal" | "plaintext");
                                let expected_text_left = if rtl_context {
                                    (if inside { 10.0 } else { 0.0 })
                                        + if tail_space { text_width } else { 0.0 }
                                } else {
                                    0.0
                                };
                                let expected_atom_left = if inside && rtl_context {
                                    0.0
                                } else {
                                    expected_text_left
                                        + text_width
                                        + if tail_space && !rtl_context {
                                            text_width
                                        } else {
                                            0.0
                                        }
                                };
                                let case = format!(
                                    "{doctype} / {context} / {direction} / {break_kind} / inside={inside} / tail={tail_space}"
                                );
                                for (actual, expected) in [
                                    (
                                        geometry[0],
                                        if break_kind == "single" { 30.0 } else { 60.0 },
                                    ),
                                    (geometry[1], expected_text_left),
                                    (geometry[3], expected_atom_left),
                                    (geometry[4], 10.0),
                                    (geometry[5], geometry[1]),
                                    (geometry[6], text_width),
                                    (geometry[7], 1.0),
                                    (geometry[8], 1.0),
                                    (geometry[9], 1.0),
                                ] {
                                    assert!(
                                        (actual - expected).abs() < 0.02,
                                        "{case}: {first}, expected {expected}, got {actual}"
                                    );
                                }
                                vm.publish_layout().unwrap();
                                assert_eq!(
                                    vm.eval_json(query).unwrap(),
                                    first,
                                    "publication: {case}"
                                );

                                vm.close().unwrap();
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn quirks_block_line_height_preserves_text_and_atomic_alignment() {
        for (doctype, quirks) in [
            ("", true),
            (
                r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
                true,
            ),
            ("<!doctype html>", false),
        ] {
            let mut vm = new_parsed_test_vm(
                "https://quirks-block-line-height.test/",
                &format!(
                    r#"{doctype}<style>
                      .line {{ font:50px/80px monospace; width:300px }}
                      .atomic {{ display:inline-block; width:10px; height:20px }}
                    </style>
                    <div id=only class=line><span class=atomic></span></div>
                    <div id=text class=line>x<span class=atomic></span></div>
                    <div id=smaller class=line><span style="font-size:10px;line-height:10px">x</span></div>
                    <div id=aligned class=line><span class=atomic style="vertical-align:top"></span></div>
                    <div id=spaced class=line> <span class=atomic></span> </div>"#
                ),
            );
            let query = r#"JSON.stringify(['only','text','smaller','aligned','spaced'].map(id => document.getElementById(id).getBoundingClientRect().height))"#;
            let expected = if quirks {
                "[20,80,10,20,20]"
            } else {
                "[80,80,80,80,80]"
            };
            assert_eq!(vm.eval_json(query).unwrap(), expected, "{doctype}");
            vm.publish_layout().unwrap();
            assert_eq!(vm.eval_json(query).unwrap(), expected, "paint: {doctype}");

            vm.close().unwrap();
        }
    }

    #[test]
    fn inline_wrapped_whitespace_preserves_sibling_spacing() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            let mut vm = new_parsed_test_vm(
                "https://inline-wrapped-whitespace.test/",
                &format!(
                    r#"{doctype}<style>.line{{font:50px/80px monospace;width:300px}}.atom{{display:inline-block;width:10px;height:20px}}</style>
                    <div id=plain class=line><i class=atom></i> <i class=atom></i></div>
                    <div id=wrapped class=line><i class=atom></i><span> </span><i class=atom></i></div>
                    <div id=nested class=line><i class=atom></i><span><span> </span></span><i class=atom></i></div>
                    <div id=edges class=line><span> </span><i class=atom></i><span> </span></div>"#
                ),
            );
            let query = r#"JSON.stringify([
                ...['plain','wrapped','nested'].map(id => {
                    const atoms = document.getElementById(id).querySelectorAll('.atom');
                    return atoms[1].getBoundingClientRect().left - atoms[0].getBoundingClientRect().right;
                }),
                edges.querySelector('.atom').getBoundingClientRect().left - edges.getBoundingClientRect().left
            ])"#;
            let result = vm.eval_json(query).unwrap();
            let gaps: Vec<f64> = serde_json::from_str(&result).unwrap();
            assert!(gaps[0] > 0.0, "{doctype}: {result}");
            assert_eq!(gaps[1], gaps[0], "a wrapper must retain the space");
            assert_eq!(gaps[2], gaps[0], "nested wrappers must retain the space");
            assert_eq!(gaps[3], 0.0, "a leading wrapped space still collapses");
            vm.publish_layout().unwrap();
            assert_eq!(vm.eval_json(query).unwrap(), result, "paint: {doctype}");

            vm.close().unwrap();
        }
    }

    #[test]
    fn inline_closing_edges_after_forced_breaks_contribute_to_their_own_fragment() {
        let cases = [
            (
                "left_border",
                r#"<span style="border-left:1px solid"><i class=atom></i><br></span><br>"#,
                160.0,
                160.0,
                true,
            ),
            (
                "right_border",
                r#"<span style="border-right:1px solid"><i class=atom></i><br></span><br>"#,
                160.0,
                160.0,
                true,
            ),
            (
                "right_padding",
                r#"<span style="padding-right:1px"><i class=atom></i><br></span><br>"#,
                160.0,
                160.0,
                true,
            ),
            (
                "terminal_break",
                r#"<span style="border-right:1px solid"><i class=atom></i><br></span>"#,
                80.0,
                80.0,
                true,
            ),
            (
                "preserved_break",
                "<span style=\"border-right:1px solid;white-space:pre\"><i class=atom></i>\n</span><br>",
                160.0,
                160.0,
                true,
            ),
            (
                "nested_closing_edges",
                r#"<span style="border-right:1px solid"><em><i class=atom></i><br></em></span><br>"#,
                160.0,
                160.0,
                true,
            ),
            (
                "nested_bidi_closing_edges",
                r#"<span style="padding-right:1px"><em style="unicode-bidi:embed;direction:rtl"><i class=atom></i><br></em></span><br>"#,
                100.0,
                160.0,
                false,
            ),
            (
                "nested_bidi_terminal_padding",
                r#"<span style="padding-right:1px"><em style="unicode-bidi:embed;direction:rtl"><i class=atom></i><br></em></span>"#,
                100.0,
                160.0,
                false,
            ),
            (
                "nested_bidi_terminal_border",
                r#"<span style="border-right:1px solid"><em style="unicode-bidi:embed;direction:rtl"><i class=atom></i><br></em></span>"#,
                100.0,
                160.0,
                false,
            ),
            (
                "nested_bidi_terminal_margin",
                r#"<span style="margin-right:1px"><em style="unicode-bidi:embed;direction:rtl"><i class=atom></i><br></em></span>"#,
                20.0,
                160.0,
                false,
            ),
            (
                "multiple_fragments",
                r#"<span style="border-right:1px solid"><i class=atom></i><br><i class=atom></i><br></span><br>"#,
                180.0,
                240.0,
                false,
            ),
            (
                "opening_edge_after_break",
                r#"<span style="border-right:1px solid"><i class=atom></i><br><em></em></span><br>"#,
                100.0,
                160.0,
                false,
            ),
            (
                "undecorated",
                r#"<span><i class=atom></i><br></span><br>"#,
                100.0,
                160.0,
                false,
            ),
            (
                "right_margin",
                r#"<span style="margin-right:1px"><i class=atom></i><br></span><br>"#,
                100.0,
                160.0,
                false,
            ),
        ];
        for (doctype, quirks) in [
            ("", true),
            (
                r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
                true,
            ),
            ("<!doctype html>", false),
        ] {
            let mut markup = format!(
                r#"{doctype}<style>.line{{font:50px/80px monospace;width:300px}}.atom{{display:inline-block;width:10px;height:20px}}em,i{{font-style:normal}}</style>"#
            );
            for (id, content, ..) in &cases {
                markup.push_str(&format!(r#"<div class=line id="{id}">{content}</div>"#));
            }
            let mut vm = new_parsed_test_vm("https://inline-closing-edge.test/", &markup);
            let query = r#"JSON.stringify(Array.from(document.querySelectorAll('.line'), e => {
                const line = e.getBoundingClientRect();
                const atom = e.querySelector('.atom').getBoundingClientRect();
                return [line.height, atom.top - line.top];
            }))"#;
            let result = vm.eval_json(query).unwrap();
            let geometries: Vec<[f64; 2]> = serde_json::from_str(&result).unwrap();
            let decorated_atom_top = geometries[0][1];
            for ((id, _, quirks_height, standards_height, decorated), actual) in
                cases.iter().zip(geometries)
            {
                assert_eq!(
                    actual[0],
                    if quirks {
                        *quirks_height
                    } else {
                        *standards_height
                    },
                    "height: {doctype} / {id}: {result}"
                );
                assert_eq!(
                    actual[1],
                    if !quirks || *decorated {
                        decorated_atom_top
                    } else {
                        0.0
                    },
                    "atom top: {doctype} / {id}"
                );
            }
            for (id, fragments) in [
                ("right_border", 1),
                ("right_padding", 1),
                ("terminal_break", 1),
                ("nested_bidi_closing_edges", 2),
                ("nested_bidi_terminal_padding", 2),
                ("nested_bidi_terminal_border", 2),
                ("nested_bidi_terminal_margin", 2),
            ] {
                assert_eq!(
                    vm.eval_json(&format!(
                        "document.getElementById({id:?}).querySelector('span').getClientRects().length"
                    ))
                    .unwrap(),
                    fragments.to_string(),
                    "closing edge fragment count: {doctype} / {id}"
                );
            }
            let margin_fragment_query = r#"(() => {
                const rects = document.getElementById('nested_bidi_terminal_margin').querySelector('span').getClientRects();
                return rects[1].height / rects[0].height;
            })()"#;
            let margin_fragment_ratio = vm.eval_json(margin_fragment_query).unwrap();
            assert_eq!(margin_fragment_ratio, if quirks { "0" } else { "1" });
            vm.publish_layout().unwrap();
            assert_eq!(vm.eval_json(query).unwrap(), result, "paint: {doctype}");
            assert_eq!(
                vm.eval_json(margin_fragment_query).unwrap(),
                margin_fragment_ratio,
                "margin fragment paint: {doctype}"
            );

            vm.close().unwrap();
        }
    }

    #[test]
    fn restored_bidi_controls_preserve_dom_range_offsets_across_lines() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            for bidi in ["embed", "isolate-override"] {
                for direction in ["ltr", "rtl"] {
                    let markup = format!(
                        r#"{doctype}<style>#line{{font:20px/30px monospace}}</style><div id=line><span style="unicode-bidi:{bidi};direction:{direction}"><span id=inner style="font:30px/60px monospace;white-space:pre">x
    x</span></span></div>"#
                    );
                    let mut vm = new_parsed_test_vm("https://bidi-source-mapping.test/", &markup);
                    let query = r#"(() => {
                        const a=document.createRange(), b=document.createRange();
                        a.setStart(inner.firstChild,0); a.setEnd(inner.firstChild,1);
                        b.setStart(inner.firstChild,2); b.setEnd(inner.firstChild,3);
                        const ar=a.getBoundingClientRect(), br=b.getBoundingClientRect();
                        return JSON.stringify([line.getBoundingClientRect().height,br.top-ar.top,br.width/ar.width,a.getClientRects().length,b.getClientRects().length]);
                    })()"#;
                    let first = vm.eval_json(query).unwrap();
                    assert_eq!(first, "[120,60,1,1,1]", "{doctype} / {bidi} / {direction}");
                    vm.publish_layout().unwrap();
                    assert_eq!(
                        vm.eval_json(query).unwrap(),
                        first,
                        "paint: {doctype} / {bidi} / {direction}"
                    );

                    vm.close().unwrap();
                }
            }
        }
    }

    #[test]
    fn html_direction_hints_and_bidi_contexts_stay_in_the_style_cascade() {
        for doctype in [
            "",
            r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" "http://www.w3.org/TR/html4/loose.dtd">"#,
            "<!doctype html>",
        ] {
            let markup = format!(
                r#"{doctype}<style>.override{{direction:ltr;unicode-bidi:normal}}</style><span id=ltr dir=ltr></span><span id=rtl dir=RTL></span><span id=invalid dir=" rtl"></span><span id=override dir=rtl style="direction:ltr;unicode-bidi:normal"></span>"#
            );
            let mut vm = new_parsed_test_vm("https://html-bidi-style.test/", &markup);
            let query = r#"JSON.stringify(['ltr','rtl','invalid','override'].map(id=>{
                const s=getComputedStyle(document.getElementById(id));
                return [s.direction,s.unicodeBidi];
            }))"#;
            let first = vm.eval_json(query).unwrap();
            assert_eq!(
                first, r#"[["ltr","isolate"],["rtl","isolate"],["ltr","normal"],["ltr","normal"]]"#,
                "{doctype}"
            );
            vm.publish_layout().unwrap();
            assert_eq!(vm.eval_json(query).unwrap(), first, "paint: {doctype}");

            vm.close().unwrap();
        }
    }

    #[test]
    fn html_bidi_contexts_use_ua_defaults_and_allow_author_overrides() {
        let mut vm = new_parsed_test_vm(
            "https://html-bidi-ua.test/",
            r#"<!doctype html>
            <style>#override { unicode-bidi: normal; }</style>
            <bdi id="bdi">ת</bdi>
            <bdo id="bdo">abc</bdo>
            <bdo id="bdo-rtl" dir="RTL">abc</bdo>
            <bdo id="override" dir="rtl">abc</bdo>
            <span id="auto" dir="AUTO">ת</span>
            <pre id="pre" dir="auto">ת</pre>
            <textarea id="textarea" dir="auto">ת</textarea>
            <input id="search" type="SEARCH" dir="auto">
            <input id="tel" type="tel" dir="auto">
            <input id="url" type="url" dir="auto">
            <input id="email" type="email" dir="auto">
            <input id="text" type="text" dir="auto">
            <span id="dynamic">ת</span>"#,
        );
        let read = r#"Array.from(document.querySelectorAll('[id]'), element =>
            getComputedStyle(element).unicodeBidi).join('|')"#;
        // Chromium 156.0.8078.79 computes isolate for <input type=text dir=auto>.
        // The HTML rendering rules specify plaintext for the Text state.
        let expected = "isolate|isolate-override|isolate-override|normal|isolate|plaintext|plaintext|plaintext|plaintext|plaintext|plaintext|isolate|normal";
        assert_eq!(vm.eval_json(read).unwrap(), expected);
        vm.publish_layout().unwrap();
        assert_eq!(vm.eval_json(read).unwrap(), expected);
        assert_eq!(
            vm.eval_json(
                r#"(() => {
                    const dynamic = document.getElementById('dynamic');
                    dynamic.dir = 'auto';
                    return getComputedStyle(dynamic).unicodeBidi;
                })()"#,
            )
            .unwrap(),
            "isolate"
        );

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_ranges_and_selection {
    use super::*;

    #[test]
    fn stable_both_edges_preserve_numeric_layout_and_scroll_ranges() {
        let mut vm = new_storage_test_vm("https://both-edges-numeric-layout.test/");
        vm.eval_json(
            r#"
            (() => {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              document.documentElement.style.margin = "0";
              document.body.style.margin = "0";
              document.body.innerHTML = ["block", "flex", "grid"].map(display => `
                <div id="${display}" style="display:${display};width:200px;height:100px;overflow:scroll;scrollbar-gutter:stable both-edges">
                  <div style="width:100%;height:100%"></div>
                </div>`).join("") + `
                <div id="overflow" style="width:200px;height:100px;overflow:scroll;scrollbar-gutter:stable both-edges">
                  <div style="width:400px;height:200px"></div>
                </div>`;
            })()
            "#,
        )
        .expect("both-edge numeric layout fixture should initialize");
        vm.publish_layout().unwrap();

        assert_eq!(
            vm.eval_json(
                r#"
                JSON.stringify(["block", "flex", "grid", "overflow"].map(id => {
                  const scroller = document.getElementById(id);
                  const child = scroller.firstElementChild;
                  return [
                    scroller.clientWidth,
                    scroller.clientHeight,
                    scroller.scrollWidth,
                    scroller.scrollHeight,
                    child.offsetWidth,
                    child.offsetHeight,
                  ];
                }))
                "#,
            )
            .expect("both-edge numeric layout metrics should evaluate"),
            "[[170,85,170,85,170,85],[170,85,170,85,170,85],[170,85,170,85,170,85],[170,85,400,200,400,200]]"
        );

        vm.close().unwrap();
    }
}

mod dom_elements_focus {
    use super::*;

    #[test]
    fn focus_prevent_scroll_controls_real_nested_scroll_container_reveal() {
        let mut vm = new_storage_test_vm("https://focus-prevent-scroll.test/");

        vm.eval_json(
            r#"
    (() => {
      const root = document.documentElement ||
        document.appendChild(document.createElement('html'));
      const body = document.body || root.appendChild(document.createElement('body'));
      body.innerHTML = `
        <button id="first">first</button>
        <div id="scroller" style="width:100px;height:100px;overflow:auto">
          <div style="width:500px;height:400px"></div>
          <button id="target" style="margin-left:400px">target</button>
        </div>`;
      return 'installed';
    })()
    "#,
        )
        .expect("focus scroll fixture should initialize");
        vm.refresh_layout().unwrap();

        vm.eval_json(
            r#"
    (() => {
      const first = document.getElementById('first');
      const scroller = document.getElementById('scroller');
      const target = document.getElementById('target');

      target.focus({ preventScroll: true });
      const prevented = scroller.scrollLeft === 0 && scroller.scrollTop === 0;
      const focused = document.activeElement === target;
      first.focus();
      target.focus();
      window.beforeReveal = [prevented, focused];
    })()
    "#,
        )
        .expect("focus preventScroll probe should evaluate");

        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                "beforeReveal.concat(scroller.scrollLeft > 0, scroller.scrollTop > 0).join('|')",
            )
            .unwrap();
        assert_eq!(result, "true|true|true|true");

        vm.close().unwrap();
    }

    #[test]
    fn focusing_contenteditable_in_child_frame_reveals_authored_frame_position() {
        let mut vm = new_storage_test_vm("https://focus-scroll.test/");

        vm.eval_json(
            r#"
      const root = document.documentElement ||
        document.appendChild(document.createElement('html'));
      const head = document.head || root.appendChild(document.createElement('head'));
      const body = document.body || root.appendChild(document.createElement('body'));
      const style = document.createElement('style');
      style.textContent = `
        iframe { position: absolute; left: 250vw; }
        .spacer { width: 100vw; height: 250vh; }
      `;
      head.appendChild(style);

      const first = document.createElement('div');
      first.contentEditable = 'true';
      const spacer = document.createElement('div');
      spacer.className = 'spacer';
      const frame = document.createElement('iframe');
      body.append(first, spacer, frame);

      const childDocument = frame.contentDocument;
      childDocument.open();
      childDocument.write('<div id="target" contenteditable="true">target</div>');
      childDocument.close();
      const target = childDocument.getElementById('target');
    "#,
        )
        .expect("prepare child focus fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                r#"(() => {
      first.focus();
      target.focus();
      const firstX = window.scrollX;
      const firstY = window.scrollY;

      window.scroll(0, 0);
      first.focus();
      target.focus();
      return JSON.stringify({
        beyondViewport: firstX > window.innerWidth && firstY > window.innerHeight,
        repeated: firstX === window.scrollX && firstY === window.scrollY,
        parentRetargeted: document.activeElement === frame,
        childFocused: childDocument.activeElement === target
      });
    })()"#,
            )
            .expect("child contenteditable focus scroll probe should evaluate");

        assert_eq!(
            result,
            r#"{"beyondViewport":true,"repeated":true,"parentRetargeted":true,"childFocused":true}"#
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_computed_style_access {
    use super::*;

    #[test]
    fn box_metrics_use_computed_display_and_real_used_sizes() {
        let mut vm = new_storage_test_vm("https://box-metrics-computed-style.test/");

        vm.eval_json(
            r#"
      const html = document.documentElement || document.appendChild(document.createElement('html'));
      const head = document.head || html.appendChild(document.createElement('head'));
      const body = document.body || html.appendChild(document.createElement('body'));
      const style = document.createElement('style');
      style.textContent = `
        .test div { width: 50px; height: 30px; }
        #hidden:lang(xx) { display: none; }
        #matched[lang|='es'] { width: 80px; height: 40px; }
      `;
      head.appendChild(style);
      body.innerHTML = `
        <p id="hidden" lang="xx">hidden</p>
        <div class="test">
          <div id="matched" lang="es-MX"></div>
          <div id="unmatched" lang="mx-es"></div>
        </div>
      `;
      const hidden = document.getElementById('hidden');
      const matched = document.getElementById('matched');
      const unmatched = document.getElementById('unmatched');
    "#,
        )
        .expect("prepare geometry fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                r#"[
        getComputedStyle(hidden).display,
        hidden.offsetWidth,
        hidden.offsetHeight,
        hidden.getClientRects().length,
        getComputedStyle(matched).width,
        matched.offsetWidth,
        getComputedStyle(matched).height,
        matched.offsetHeight,
        matched.getBoundingClientRect().width,
        matched.getBoundingClientRect().height,
        matched.getClientRects().length,
        getComputedStyle(unmatched).width,
        unmatched.offsetWidth,
        getComputedStyle(unmatched).height,
        unmatched.offsetHeight,
        unmatched.getBoundingClientRect().width
      ].join('|')"#,
            )
            .expect("box metrics should consume simple computed style facts");

        assert_eq!(
            result,
            "none|0|0|0|80px|80|40px|40|80|40|1|50px|50|30px|30|50"
        );

        vm.close().unwrap();
    }

    #[test]
    fn box_metrics_round_fractional_computed_px_values() {
        let mut vm = new_storage_test_vm("https://box-metrics-fractional-style.test/");

        vm.eval_json(
            r#"
      const html = document.documentElement || document.appendChild(document.createElement('html'));
      const head = document.head || html.appendChild(document.createElement('head'));
      const body = document.body || html.appendChild(document.createElement('body'));
      const style = document.createElement('style');
      style.textContent = `
        #fractional { width: 79.6px; height: 30.6px; }
      `;
      head.appendChild(style);
      body.innerHTML = `<div id="fractional"></div>`;
      const fractional = document.getElementById('fractional');
    "#,
        )
        .expect("prepare geometry fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                r#"[
        fractional.offsetWidth,
        fractional.clientWidth,
        fractional.scrollWidth,
        fractional.offsetHeight,
        fractional.clientHeight,
        fractional.scrollHeight,
        fractional.getBoundingClientRect().width,
        fractional.getBoundingClientRect().height
      ].join('|')"#,
            )
            .expect("box metrics should round fractional computed px values");

        assert_eq!(result, "80|80|80|31|31|31|79.59375|30.59375");

        vm.close().unwrap();
    }

    #[test]
    fn document_open_replacement_clears_inline_style_state() {
        let mut vm = new_storage_test_vm("https://document-open-style-state.test/");

        vm.eval_json("const fixtureRoot = document.documentElement || document.appendChild(document.createElement('html')); const fixtureBody = document.body || fixtureRoot.appendChild(document.createElement('body')); fixtureBody.innerHTML = '<div id=before style=display:block>before</div>'").expect("prepare replacement fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(
                r#"
    (() => {
      const html = document.documentElement || document.appendChild(document.createElement('html'));
      const body = document.body || html.appendChild(document.createElement('body'));

      const before = document.getElementById('before');
      before.style.display = 'block';
      const beforeStyle = before.style;
      const beforeComputed = getComputedStyle(before);
      const warmed = `${getComputedStyle(before).display}:${before.getClientRects().length}`;
      document.open();
      document.write("<!doctype html><html><body><div id='after' style='display:none'>after</div></body></html>");
      document.close();
      const after = document.getElementById('after');
      const afterStyle = after.style;
      const afterComputed = getComputedStyle(after);
      return `${warmed}|${before === after}:${beforeStyle === afterStyle}:${beforeComputed === afterComputed}|${afterStyle.display}:${afterComputed.display}:${after.getClientRects().length}:${after.offsetWidth}`;
    })()
    "#,
            )
            .expect("document replacement inline style state should evaluate");

        assert_eq!(result, "block:1|false:false:false|none:none:0:0");

        vm.close().unwrap();
    }

    #[test]
    fn computed_positioned_insets_resolve_percentages_against_containing_block() {
        let mut vm = new_storage_test_vm("https://computed-inset-percent.test/");

        vm.eval_json(
            r#"
      const wrapper = document.createElement('div');
      wrapper.style.cssText = 'height: 20px; width: 40px; padding: 1px 2px';
      const target = document.createElement('div');
      target.style.cssText = 'position: relative; top: 10%; left: calc(25% - 2px)';
      wrapper.appendChild(target);
      (document.body || document.documentElement || document).appendChild(wrapper);
      const computed = getComputedStyle(target);
    "#,
        )
        .expect("prepare geometry fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(r#"`${computed.top}|${computed.left}`"#)
            .expect("computed positioned insets should resolve percentages");

        assert_eq!(result, "2px|8px");

        vm.close().unwrap();
    }

    #[test]
    fn computed_absolute_auto_insets_resolve_against_containing_block() {
        let mut vm = new_storage_test_vm("https://computed-absolute-auto-inset.test/");

        vm.eval_json(
            r#"
      const wrapper = document.createElement('div');
      wrapper.style.cssText = 'position: relative; height: 20px; width: 40px';
      const target = document.createElement('div');
      target.style.cssText = 'position: absolute; top: auto; right: 4px; bottom: 3px; left: auto';
      wrapper.appendChild(target);
      (document.body || document.documentElement || document).appendChild(wrapper);
      const computed = getComputedStyle(target);
    "#,
        )
        .expect("prepare geometry fixture");
        vm.publish_layout().unwrap();
        let result = vm
            .eval_json(r#"`${computed.top}|${computed.right}|${computed.bottom}|${computed.left}`"#)
            .expect("computed absolute auto insets should resolve against the containing block");

        assert_eq!(result, "17px|4px|3px|36px");

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_stylesheet_and_document_lifecycle {
    use super::*;

    #[test]
    fn child_window_and_mock_root_geometry_use_iframe_viewport() {
        let mut vm = new_storage_test_vm("https://child-window-viewport.test/");

        let before = vm
            .eval_with_layout_publications(
                r#"
    (function* () {
      const frame = document.createElement('iframe');
      frame.id = 'viewport-frame';
      frame.style.width = '300px';
      frame.style.height = '65px';
      (document.body || document.documentElement || document).appendChild(frame);
      const childWindow = frame.contentWindow;
      const childDocument = childWindow.document;
      childDocument.open();
      childDocument.write('<style>html,body{margin:0;width:100%;height:100%}</style><body></body>');
      childDocument.close();

      const snapshot = () => {
        const body = childDocument.body.getBoundingClientRect();
        const root = childDocument.documentElement.getBoundingClientRect();
        return [
          childWindow.innerWidth,
          childWindow.innerHeight,
          childWindow.matchMedia('(width: 300px)').matches,
          body.width,
          body.height,
          root.width,
          root.height
        ].join('|');
      };
    yield; // Publish this scene before reading its geometry.
      return snapshot();
    })()
    "#,
            )
            .expect("initial child Window viewport and root geometry should evaluate");
        assert_eq!(before, "300|65|true|300|65|300|65");

        vm.eval_json(
            r#"
    (() => {
      const frame = document.getElementById('viewport-frame');
      frame.style.width = '320px';
      frame.style.height = '80px';
      return 'resized';
    })()
    "#,
        )
        .expect("child frame resize should evaluate");
        vm.publish_layout().unwrap();
        let after = vm
            .eval_json(
                r#"
    (() => {
      const frame = document.getElementById('viewport-frame');
      const childWindow = frame.contentWindow;
      const childDocument = childWindow.document;
      return [
        childWindow.innerWidth,
        childWindow.innerHeight,
        childWindow.matchMedia('(width: 320px)').matches,
        childDocument.body.getBoundingClientRect().width,
        childDocument.body.getBoundingClientRect().height
      ].join('|');
    })()
    "#,
            )
            .expect("resized child Window viewport and root geometry should evaluate");

        assert_eq!(after, "320|80|true|320|80");

        vm.close().unwrap();
    }
}

mod dom_xhr_dom_dom_parser {
    use super::*;

    #[test]
    fn shadow_point_queries_hit_text_slotted_into_a_modal_dialog() {
        let mut vm = new_parsed_test_vm(
            "https://shadow-modal-point-query.test/",
            r#"<!doctype html><div id="host">MMMM</div>"#,
        );
        vm.eval_json(
            r#"
    const host = document.getElementById('host');
    const shadow = host.attachShadow({mode: 'open'});
    shadow.innerHTML = `
      <style>dialog { inset: 30px auto auto 30px; margin: 0; border: 0; padding: 8px; font: 36px monospace; }</style>
      <dialog id="modal"><slot style="display: contents"></slot></dialog>`;
    shadow.querySelector('dialog').showModal();
    "#,
        )
        .expect("modal dialog should open");
        vm.publish_layout().unwrap();

        let result = vm
            .eval_json(
                r#"
    const range = document.createRange();
    range.selectNodeContents(host.firstChild);
    const rect = range.getBoundingClientRect();
    const x = rect.x + rect.width / 2, y = rect.y + rect.height / 2;
    JSON.stringify([
      shadow.elementFromPoint(x, y)?.id,
      shadow.elementsFromPoint(x, y).map(element => element.id || element.localName)
    ]);
    "#,
            )
            .expect("slotted text point queries should evaluate");

        assert_eq!(result, r#"["host",["modal","html"]]"#);

        vm.close().unwrap();
    }
}

mod dom_xhr_forms {
    use super::*;

    #[test]
    fn prevented_top_level_form_post_does_not_queue_navigation_request() {
        let mut vm = new_storage_test_vm("https://prevented-form-post.test/page.html");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const form = document.createElement('form');
      form.method = 'post';
      form.action = '/submit';
      const input = document.createElement('input');
      input.name = 'token';
      input.value = 'secret';
      form.appendChild(input);
      (document.body || document.documentElement || document).appendChild(form);
      navigation.onnavigate = event => {
        event.preventDefault();
      };
      form.submit();
      return 'prevented';
    })()
    "#,
            )
            .expect("prevented top-level POST form submit should evaluate");

        assert_eq!(result, "prevented");
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "a canceled navigate event must not leak the POST body into a pending navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn live_form_request_submit_ignores_disconnected_form() {
        let mut vm = new_storage_test_vm("https://request-submit-disconnected.test/page.html");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const form = document.createElement('form');
      const submitter = document.createElement('input');
      submitter.type = 'submit';
      form.appendChild(submitter);

      let submitCounter = 0;
      form.addEventListener('submit', event => {
        submitCounter++;
        event.preventDefault();
      });

      form.requestSubmit();
      submitter.click();
      return String(submitCounter);
    })()
    "#,
            )
            .expect("disconnected form requestSubmit should run");

        assert_eq!(result, "0");
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "disconnected form submission must not queue a navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn live_form_request_submit_rejects_empty_form_attribute_submitter() {
        let mut vm = new_storage_test_vm("https://request-submit-empty-form-attr.test/page.html");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const parent = document.body || document.documentElement || document;
      const form = document.createElement('form');
      const submitter = document.createElement('input');
      submitter.type = 'submit';
      submitter.setAttribute('form', '');
      form.appendChild(submitter);
      parent.appendChild(form);

      let submitCounter = 0;
      form.addEventListener('submit', event => {
        submitCounter++;
        event.preventDefault();
      });

      let requestSubmitError = 'missing';
      try {
        form.requestSubmit(submitter);
      } catch (error) {
        requestSubmitError = error.name;
      }

      return [
        submitter.form === null,
        requestSubmitError,
        submitCounter
      ].join('|');
    })()
    "#,
            )
            .expect("empty form attribute submitter should be rejected");

        assert_eq!(result, "true|NotFoundError|0");
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "empty form attribute submitter must not queue a navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn button_activation_respects_wpt_event_cancellation_slice() {
        let mut vm = new_storage_test_vm("https://button-events-slice.test/path/index.html");

        let result = vm
            .eval_json(
                r#"
    (() => {
      const parent = document.body || document.documentElement || document;
      const form = document.createElement('form');
      form.name = 'fm1';
      form.action = '/submit';
      const button = document.createElement('button');
      button.id = 'btn';
      form.appendChild(button);
      parent.appendChild(form);
      const out = [];

      form.onsubmit = event => {
        out.push(`submit:${button.type}`);
        event.preventDefault();
      };
      button.type = 'submit';
      button.click();

      form.onreset = event => {
        out.push(`reset:${button.type}`);
        event.preventDefault();
      };
      button.type = 'reset';
      button.click();

      form.onsubmit = () => out.push('bad-submit');
      form.onreset = () => out.push('bad-reset');
      button.type = 'button';
      button.click();

      form.onsubmit = event => {
        out.push(`dynamic-submit:${button.type}`);
        event.preventDefault();
      };
      button.onclick = () => { button.type = 'submit'; };
      button.type = 'button';
      button.click();

      form.onreset = event => {
        out.push(`dynamic-reset:${button.type}`);
        event.preventDefault();
      };
      button.onclick = () => { button.type = 'reset'; };
      button.type = 'button';
      button.click();

      return out.join('|');
    })()
    "#,
            )
            .expect("button activation WPT slice should evaluate");

        assert_eq!(
            result,
            "submit:submit|reset:reset|dynamic-submit:submit|dynamic-reset:reset"
        );
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "canceled or non-submit button activation must not queue navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn anchor_same_document_fragment_click_does_not_queue_top_level_navigation() {
        let mut vm = new_storage_test_vm("https://anchor-fragment.test/path/index.html");

        vm.eval_json(
            r##"
    (() => {
      if (!document.documentElement) {
        document.appendChild(document.createElement('html'));
      }
      if (!document.body) {
        document.documentElement.appendChild(document.createElement('body'));
      }
      const target = document.createElement('section');
      target.id = 'target';
      const anchor = document.createElement('a');
      anchor.href = '#target';
      document.body.append(anchor, target);
      anchor.click();
    })()
    "##,
        )
        .expect("same-document fragment anchor click should execute");

        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "same-document fragment anchor clicks must not queue a top-level reload"
        );

        vm.close().unwrap();
    }

    #[test]
    fn cross_port_anchor_click_dispatches_non_interceptable_navigate_event() {
        let mut vm = new_storage_test_vm("http://127.0.0.1:8000/page.html");

        let result = vm
            .eval_json(
                r#"
    if (!document.documentElement) {
      document.appendChild(document.createElement('html'));
    }
    if (!document.body) {
      document.documentElement.appendChild(document.createElement('body'));
    }
    const anchor = document.createElement('a');
    anchor.href = 'http://127.0.0.1:8800/';
    document.body.appendChild(anchor);
    let seen = null;
    navigation.onnavigate = event => {
      seen = [
        event.navigationType,
        event.canIntercept,
        event.destination.sameDocument,
        event.sourceElement === anchor
      ].join('|');
      event.preventDefault();
    };
    anchor.click();
    seen
    "#,
            )
            .expect("cross-port anchor navigate event probe should evaluate");

        assert_eq!(result, "push|false|false|true");
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "prevented cross-port anchor navigate event should not queue a location navigation"
        );

        vm.close().unwrap();
    }

    #[test]
    fn get_form_submit_dispatches_cancelable_navigate_event_with_source_element() {
        let mut vm = new_storage_test_vm("https://form-get-navigate.test/path/index.html");

        let result = vm
            .eval_json(
                r#"
    (() => {
      if (!document.documentElement) {
        document.appendChild(document.createElement('html'));
      }
      if (!document.body) {
        document.documentElement.appendChild(document.createElement('body'));
      }
      const form = document.createElement('form');
      form.action = '';
      document.body.appendChild(form);
      let seen = [];
      navigation.onnavigate = event => {
        seen.push([
          event.navigationType,
          event.cancelable,
          event.canIntercept,
          event.hashChange,
          event.formData === null,
          event.sourceElement === form,
          event.destination.url
        ].join('|'));
        event.preventDefault();
      };
      form.submit();
      return seen.join(',');
    })()
    "#,
            )
            .expect("GET form submit navigate event probe should evaluate");

        assert_eq!(
            result,
            "replace|true|true|false|true|true|https://form-get-navigate.test/path/index.html?"
        );
        assert!(
            vm.take_pending_location_navigation_url().is_none(),
            "prevented GET form navigate event should not queue a location navigation"
        );

        vm.close().unwrap();
    }
}

#[cfg(feature = "devtools")]
mod dom_xhr_forms_dialog {
    use super::*;

    #[cfg(feature = "devtools")]
    #[test]
    fn dialog_escape_keydown_light_dismisses_modal_dialog() {
        let mut vm = new_storage_test_vm("https://dialog-escape-modal.test/");

        vm.eval_json(
            r#"
    (() => {
      const d = document.createElement('dialog');
      d.id = 'modal';
      d.innerHTML = '<p>content</p>';
      (document.body || document.documentElement || document).appendChild(d);
      window.__events = [];
      d.addEventListener('cancel', () => { window.__events.push('cancel'); });
      d.addEventListener('close', () => { window.__events.push('close'); });
      document.addEventListener('keydown', e => { window.__key = e.key; });
      d.showModal();
      return d.open;
    })()
    "#,
        )
        .expect("modal dialog setup should evaluate");

        vm.press_dialog_escape().unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => JSON.stringify({
      open: document.getElementById('modal').open,
      key: window.__key,
      events: window.__events
    }))()
    "#,
            )
            .expect("modal Escape result should evaluate");
        let value: serde_json::Value = serde_json::from_str(&result).expect("json");
        assert_eq!(value["open"], serde_json::json!(false));
        assert_eq!(value["key"], serde_json::json!("Escape"));
        assert!(
            value["events"]
                .as_array()
                .expect("events array")
                .contains(&serde_json::json!("cancel")),
            "cancel must fire before Escape closes a modal dialog; got {result}"
        );

        vm.close().unwrap();
    }

    #[cfg(feature = "devtools")]
    #[test]
    fn dialog_escape_keydown_respects_prevent_default() {
        let mut vm = new_storage_test_vm("https://dialog-escape-prevent-default.test/");
        vm.eval_json("const root = document.documentElement || document.appendChild(document.createElement('html')); if (!document.body) root.appendChild(document.createElement('body'))")
            .unwrap();

        vm.eval_json(
            r#"
    (() => {
      const host = document.body || document.documentElement || document;
      window.__cancels = [];
      document.addEventListener('keydown', e => {
        window.__key = e.key;
        if (window.__blockEscape) { e.preventDefault(); }
      });
      function make(id, preventCancel) {
        const d = document.createElement('dialog');
        d.id = id;
        host.appendChild(d);
        if (preventCancel) {
          d.addEventListener('cancel', e => { window.__cancels.push(id); e.preventDefault(); });
        } else {
          d.addEventListener('cancel', () => { window.__cancels.push(id); });
        }
        d.showModal();
        return d;
      }
      window.__make = make;
    })()
    "#,
        )
        .expect("prevent-default dialog setup should evaluate");

        // A keydown preventDefault suppresses the whole light-dismiss.
        vm.eval_json("window.__blockEscape = true; window.__make('kd', false);")
            .expect("blocked dialog");
        vm.press_dialog_escape().unwrap();
        let blocked = vm
            .eval_json(
                r#"(JSON.stringify({ open: document.getElementById('kd').open, cancels: window.__cancels }))"#,
            )
            .expect("blocked result should evaluate");
        assert_eq!(
            blocked, r#"{"open":true,"cancels":[]}"#,
            "preventing the keydown must suppress the dialog light-dismiss"
        );

        // A cancel preventDefault fires cancel but keeps the dialog open.
        vm.eval_json("window.__blockEscape = false; window.__make('cc', true);")
            .expect("cancel-catch dialog");
        vm.press_dialog_escape().unwrap();
        let cancel_caught = vm
            .eval_json(
                r#"(JSON.stringify({ open: document.getElementById('cc').open, cancels: window.__cancels }))"#,
            )
            .expect("cancel-caught result should evaluate");
        assert_eq!(
            cancel_caught, r#"{"open":true,"cancels":["cc"]}"#,
            "a prevented cancel must keep the dialog open"
        );

        vm.close().unwrap();
    }

    #[cfg(feature = "devtools")]
    #[test]
    fn dialog_escape_keydown_does_not_close_non_modal_dialog() {
        let mut vm = new_storage_test_vm("https://dialog-escape-non-modal.test/");

        vm.eval_json(
            r#"
    (() => {
      const d = document.createElement('dialog');
      d.id = 'plain';
      (document.body || document.documentElement || document).appendChild(d);
      window.__cancels = 0;
      d.addEventListener('cancel', () => { window.__cancels += 1; });
      d.show();
      return d.open;
    })()
    "#,
        )
        .expect("non-modal dialog setup should evaluate");

        vm.press_dialog_escape().unwrap();

        let result = vm
            .eval_json(
                r#"(JSON.stringify({ open: document.getElementById('plain').open, cancels: window.__cancels }))"#,
            )
            .expect("non-modal Escape result should evaluate");
        assert_eq!(
            result, r#"{"open":true,"cancels":0}"#,
            "Escape must not light-dismiss a non-modal dialog"
        );

        vm.close().unwrap();
    }

    #[cfg(feature = "devtools")]
    #[test]
    fn dialog_escape_is_scoped_to_keyboard_dispatch_document() {
        for owner in 0..2 {
            let mut vm = new_storage_test_vm("https://dialog-escape-documents.test/");
            vm.eval_json(
                r#"
    const root = document.documentElement || document.appendChild(document.createElement('html'));
    if (!document.body) root.appendChild(document.createElement('body'));
    document.body.innerHTML = '<dialog id=parent><button type=button>Continue</button><iframe id=child></iframe></dialog>';
    const realms = [window, document.getElementById('child').contentWindow];
    globalThis.dialogs = [];
    globalThis.cancels = [];
    for (let i = 0; i < realms.length; i++) {
      const dialog = i === 0 ? document.getElementById('parent')
        : realms[i].document.createElement('dialog');
      if (i !== 0) {
        dialog.innerHTML = '<button type=button>Continue</button>';
        realms[i].document.body.appendChild(dialog);
      }
      dialog.addEventListener('cancel', () => cancels.push(i));
      dialog.showModal();
      dialogs.push(dialog);
    }
    "#,
            )
            .unwrap();
            vm.eval_json(&format!("dialogs[{owner}].querySelector('button').focus()"))
                .unwrap();
            vm.press_dialog_escape().unwrap();
            assert_eq!(
                vm.eval_json("JSON.stringify([dialogs.map(dialog => dialog.open), cancels])")
                    .unwrap(),
                if owner == 0 {
                    "[[false,true],[0]]"
                } else {
                    "[[true,false],[1]]"
                }
            );

            vm.close().unwrap();
        }
    }
}

mod dom_xhr_forms_wrappers {
    use super::*;

    #[test]
    fn form_wrappers_share_reset_events_and_keep_inert_submissions_inert() {
        let mut vm = new_parsed_test_vm(
            "https://form-wrapper-methods.test/",
            "<!doctype html><body></body>",
        );
        assert_eq!(vm.eval_json(r#"(() => {
          const frame = document.body.appendChild(document.createElement('iframe'));
          const child = frame.contentWindow;
          const docs = [document.implementation.createHTMLDocument('forms'),
            new DOMParser().parseFromString('<body></body>', 'text/html'),
            child.document.implementation.createHTMLDocument('forms')];
          for (const [mode, doc] of docs.entries()) {
            const form = doc.body.appendChild(doc.createElement('form'));
            form.innerHTML = '<input name="field" value="initial">';
            const input = form.field;
            let resets = 0;
            form.addEventListener('reset', event => {
              if (event.target !== form || event.currentTarget !== form || !event.bubbles || !event.cancelable ||
                  event.constructor.constructor !== form.constructor.constructor) throw Error(mode + ': reset identity/realm');
              if (++resets === 1) event.preventDefault();
            });
            input.value = 'edited';
            HTMLFormElement.prototype.reset.call(form);
            if (input.value !== 'edited' || resets !== 1) throw Error('reset cancellation');
            child.HTMLFormElement.prototype.reset.call(form);
            if (input.value !== 'initial' || resets !== 2) throw Error('shared reset default action');
            form.action = '/should-not-navigate';
            for (const method of ['get', 'post']) {
              form.method = method;
              HTMLFormElement.prototype.submit.call(form);
            }
          }
          return 'ok';
        })()"#).unwrap(), "ok");
        assert!(vm.take_pending_location_navigation_url().is_none());

        vm.close().unwrap();
    }
}

mod dom_xhr_misc {
    use super::*;

    #[test]
    fn block_flow_geometry_includes_body_margin_for_following_nodes() {
        let mut vm = new_storage_test_vm("https://mock-flow-height-hint.test/");

        vm.eval_json(
            r#"
    (() => {
      if (!document.documentElement) {
        document.appendChild(document.createElement('html'));
      }
      if (!document.body) {
        document.documentElement.appendChild(document.createElement('body'));
      }
      const spacer = document.createElement('div');
      spacer.style.height = '3000px';
      const target = document.createElement('div');
      target.id = 'target';
      spacer.id = 'spacer';
      document.body.append(spacer, target);
      return 'installed';
    })()
    "#,
        )
        .expect("block-flow geometry fixture should initialize");
        vm.refresh_layout().unwrap();
        let initial = vm
            .eval_json("document.getElementById('target').offsetTop")
            .expect("initial block-flow geometry should evaluate");
        vm.eval_json("document.getElementById('spacer').style.height = '48px'; 'mutated'")
            .expect("block-flow height mutation should evaluate");
        vm.refresh_layout().unwrap();
        let mutated = vm
            .eval_json("document.getElementById('target').offsetTop")
            .expect("refreshed block-flow geometry should evaluate");

        assert_eq!(format!("{initial}|{mutated}"), "3008|56");

        vm.close().unwrap();
    }

    #[test]
    fn body_default_geometry_tracks_each_css_margin_axis() {
        let mut vm = new_parsed_test_vm(
            "https://body-axis-margin-geometry.test/",
            r#"<html><head></head><body></body></html>"#,
        );

        vm.eval_json(
            r#"
    (() => {
      const style = document.createElement('style');
      document.head.appendChild(style);
      const target = document.createElement('div');
      target.id = 'target';
      target.style.cssText = 'width: 10px; height: 10px;';
      document.body.appendChild(target);
      return 'installed';
    })()
    "#,
        )
        .expect("body margin geometry fixture should initialize");

        let mut rects = Vec::new();
        for css in [
            "",
            "body { margin-left: 0; }",
            "body { margin-top: 0; }",
            "body { margin: 0; }",
        ] {
            vm.eval_json(&format!(
                "document.querySelector('style').textContent = {}; 'styled'",
                serde_json::to_string(css).expect("CSS fixture should serialize")
            ))
            .expect("body margin mutation should evaluate");
            vm.refresh_layout().unwrap();
            rects.push(
                vm.eval_json(
                    "(() => { const rect = document.getElementById('target').getBoundingClientRect(); return `${rect.x},${rect.y}`; })()",
                )
                .expect("refreshed body margin geometry should evaluate"),
            );
        }

        assert_eq!(rects.join("|"), "8,8|0,8|8,0|0,0");

        vm.close().unwrap();
    }
}

mod dom_xhr_style_invalidation {
    use super::*;

    #[test]
    fn manual_slot_assignment_suppresses_fallback_layout() {
        let mut vm = new_storage_test_vm("https://html-slot-manual-layout.test/");

        vm.eval_json(
            r#"
    (() => {
      if (!document.documentElement) {
        document.appendChild(document.createElement('html'));
      }
      if (!document.body) {
        document.documentElement.appendChild(document.createElement('body'));
      }
      const textFallbackHost = document.createElement('div');
      textFallbackHost.id = 'text-fallback-host';
      const elementFallbackHost = document.createElement('div');
      elementFallbackHost.id = 'element-fallback-host';
      textFallbackHost.appendChild(document.createElement('span'));
      elementFallbackHost.appendChild(document.createElement('span'));
      document.body.append(textFallbackHost, elementFallbackHost);

      const textFallbackShadow = textFallbackHost.attachShadow({
        mode: 'open',
        slotAssignment: 'manual'
      });
      textFallbackShadow.innerHTML = '<slot>fallback</slot>';

      const elementFallbackShadow = elementFallbackHost.attachShadow({
        mode: 'open',
        slotAssignment: 'manual'
      });
      elementFallbackShadow.innerHTML = '<slot><span>fallback</span></slot>';
      return 'installed';
    })()
    "#,
        )
        .expect("manual slot fallback fixture should initialize");
        vm.refresh_layout().unwrap();

        let assigned = vm
            .eval_json(
                r#"
    (() => {
      const textFallbackHost = document.getElementById('text-fallback-host');
      const elementFallbackHost = document.getElementById('element-fallback-host');
      const textFallbackSlot = textFallbackHost.shadowRoot.firstChild;
      const elementFallbackSlot = elementFallbackHost.shadowRoot.firstChild;
      const textFallbackBefore = textFallbackHost.offsetHeight;
      const elementFallbackBefore = elementFallbackHost.offsetHeight;
      textFallbackSlot.assign(textFallbackHost.firstChild);
      elementFallbackSlot.assign(elementFallbackHost.firstChild);

      return [
        textFallbackBefore > 0,
        textFallbackSlot.assignedNodes()[0] === textFallbackHost.firstChild,
        elementFallbackBefore > 0,
        elementFallbackSlot.assignedNodes()[0] === elementFallbackHost.firstChild
      ].join('|');
    })()
    "#,
            )
            .expect("manual slot assignment should suppress fallback layout");
        assert_eq!(assigned, "true|true|true|true");
        vm.refresh_layout().unwrap();
        let heights = vm
            .eval_json(
                "[document.getElementById('text-fallback-host').offsetHeight, document.getElementById('element-fallback-host').offsetHeight].join('|')",
            )
            .expect("assigned manual slot geometry should evaluate after refresh");

        assert_eq!(heights, "0|0");

        vm.close().unwrap();
    }
}

mod string_timers {
    use super::*;

    #[test]
    fn dynamic_function_origin_keys_preserve_trusted_types_source_checks() {
        let mut vm = new_storage_test_vm("https://function-trusted-source.test/page.html");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'; script-src 'unsafe-eval'".to_owned(),
        ]);
        let result = vm
            .eval_json(
                r#"(() => {
                    let transform = false;
                    let replacement = '(function anonymous(\n) {\nreturn 7;\n}) /*';
                    const seen = [];
                    trustedTypes.createPolicy('default', {createScript: source => {
                        seen.push(source);
                        return transform ? replacement : source;
                    }});
                    let invalidError;
                    try { Function('return 1; /*'); } catch (error) { invalidError = error.name; }
                    if (invalidError !== 'SyntaxError') throw new Error('invalid source was repaired');
                    const f = Function('return 1;');
                    if (f() !== 1 || f.toString() !== 'function anonymous(\n) {\nreturn 1;\n}') {
                        throw new Error('identity policy changed source');
                    }
                    const offered = seen[seen.length - 1];
                    if (offered !== f.toString() && offered !== '(' + f.toString() + ')') {
                        throw new Error('policy received host-modified source');
                    }
                    transform = true;
                    for (const source of [replacement, '(function anonymous(\n) {\nreturn 7;\n})']) {
                        replacement = source;
                        let transformedError;
                        try { Function('return 1;'); } catch (error) { transformedError = error.name; }
                        if (transformedError !== 'EvalError') throw new Error('transformed source was accepted');
                    }
                    return 'ok';
                })()"#,
            )
            .expect("cache keys must preserve Trusted Types replacement syntax");
        assert_eq!(result, "ok");

        vm.close().unwrap();
    }
}

mod webidl_trusted_types {
    use super::*;

    #[test]
    fn trusted_script_code_like_brand_drives_function_constructor_with_enforcement() {
        let mut vm = new_storage_test_vm("https://trusted-script-function-code-like.test/");
        vm.set_response_content_security_policies(&[
            "require-trusted-types-for 'script'".to_owned()
        ]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const policy = trustedTypes.createPolicy("function-code-like", {
        createScript: value => value
      });
      const trustedValue = new Function(policy.createScript("return 42"))();
      let stringError = "none";
      try {
        new Function("return 7");
      } catch (error) {
        stringError = `${error.name}:${error instanceof EvalError}`;
      }
      return JSON.stringify({ trustedValue, stringError });
    })()
    "#,
            )
            .expect("TrustedScript code-like brand should drive Function construction");

        assert_eq!(
            result,
            r#"{"trustedValue":42,"stringError":"EvalError:true"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn trusted_type_policy_options_convert_before_csp_policy_checks() {
        let mut vm = new_storage_test_vm("https://trusted-types-callback-csp-order.test/");
        vm.set_response_content_security_policies(&["trusted-types allowed".to_owned()]);

        let result = vm
            .eval_json(
                r#"
    (() => {
      const reads = [];
      let blockedError = "none";
      try {
        trustedTypes.createPolicy("blocked", {
          get createHTML() {
            reads.push("createHTML");
            return value => value;
          },
          get createScript() {
            reads.push("createScript");
            return undefined;
          },
          get createScriptURL() {
            reads.push("createScriptURL");
            return undefined;
          }
        });
      } catch (error) {
        blockedError = error && error.name;
      }
      return JSON.stringify({ reads, blockedError });
    })()
    "#,
            )
            .expect("Trusted Types options/CSP ordering should evaluate");

        assert_eq!(
            result,
            r#"{"reads":["createHTML","createScript","createScriptURL"],"blockedError":"TypeError"}"#
        );

        vm.close().unwrap();
    }
}
