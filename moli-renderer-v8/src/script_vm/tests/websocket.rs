#[path = "websocket/split30_websocket_native_receivers.rs"]
mod split30_websocket_native_receivers;

use super::*;
use crate::types::SubresourceInterceptionClasses;
use moli_webapi_declare::WebApiObject;

use moli_websocket::test_support::{header_value, spawn_tls_header_capture_websocket_server};

#[tokio::test]
async fn websocket_cross_origin_popup_child_initial_blank_uses_popup_handshake_origin() {
    assert_websocket_cross_origin_popup_child_handshake_origin(false).await;
}

#[tokio::test]
async fn websocket_cross_origin_popup_child_srcdoc_uses_popup_handshake_origin() {
    assert_websocket_cross_origin_popup_child_handshake_origin(true).await;
}

async fn assert_websocket_cross_origin_popup_child_handshake_origin(srcdoc: bool) {
    for constructor in ["WebSocket", "WebSocketStream"] {
        for nested in [false, true] {
            for sandboxed in [false, true] {
                if sandboxed && !srcdoc {
                    continue;
                }
                let (socket_url, headers_rx, server) =
                    spawn_tls_header_capture_websocket_server().await;
                let mut opener_url =
                    moli_websocket::websocket_cookie_url(&url::Url::parse(&socket_url).unwrap());
                opener_url.set_path("/frame.html");
                let popup_origin = moli_url::origin_ascii_serialization(&opener_url);
                let host_url = "https://websocket-host.test/";
                let host_origin =
                    moli_url::origin_ascii_serialization(&url::Url::parse(host_url).unwrap());
                assert_ne!(popup_origin, host_origin);
                let mut config = moli_fetch::FetchConfig::default();
                config.set_tls_verify_host(false);
                let loader = ResourceRequestClient::new(&config).unwrap();
                let mut vm = new_page_task_executor_test_vm_with_loader(host_url, &loader);
                // The popup must retain B's policy as well as B's origin;
                // accidentally inheriting the host's policy would block it.
                vm.set_main_navigation_policy_container(
                    crate::document_runtime::DocumentPolicyContainer::from_navigation_response_headers(
                        &[("Content-Security-Policy".to_owned(), b"connect-src 'none'".to_vec())],
                        &url::Url::parse(host_url).unwrap(),
                    ),
                );
                // Fulfill only the cross-origin opener Document. WebSocket
                // handshakes must reach the actual TLS server.
                vm.set_fetch_subresource_interception(
                    SubresourceInterceptionClasses::for_resource_type(
                        crate::types::SubresourceResourceType::Document,
                    ),
                );
                let opener_literal = serde_json::to_string(opener_url.as_str()).unwrap();
                vm.eval(&format!(
                    r#"
                    globalThis.__popupChildOriginResult = null;
                    globalThis.__popupChildOriginViolations = [];
                    addEventListener('message', event => {{
                        if (event.data.kind === 'popup-child-origin') {{
                            __popupChildOriginResult = event.data;
                        }} else if (event.data.kind === 'popup-child-origin-csp') {{
                            __popupChildOriginViolations.push(event.data.policy);
                        }}
                    }});
                    const frame = document.createElement('iframe');
                    frame.src = {opener_literal};
                    document.body.appendChild(frame);
                    "#,
                ))
                .unwrap();
                vm.drain_ready_page_task_executor_turns_for_setup(&loader, 128)
                    .await
                    .unwrap();
                let pending = vm.take_pending_subresource_fetch_infos();
                assert_eq!(pending.len(), 1);
                assert_eq!(pending[0].url, opener_url);
                assert_eq!(
                    pending[0].resource_type,
                    crate::types::SubresourceResourceType::Document
                );
                let socket_literal = serde_json::to_string(&socket_url).unwrap();
                let probe = format!(
                    r#"
                    const reportWindow = top.opener.parent;
                    const report = result => reportWindow.postMessage({{
                        kind: 'popup-child-origin', documentURL: document.URL, result
                    }}, '*');
                    addEventListener('securitypolicyviolation', event => {{
                        reportWindow.postMessage({{
                            kind: 'popup-child-origin-csp', policy: event.originalPolicy
                        }}, '*');
                    }});
                    try {{
                        const socket = new {constructor}({socket_literal});
                        if (socket.opened) {{
                            socket.opened.then(() => report('opened'), error => report(error.name));
                        }} else {{
                            socket.onopen = () => report('opened');
                            socket.onerror = () => report('error');
                        }}
                    }} catch (error) {{ report(error.name); }}
                    void 0;
                    "#,
                );
                let probe_literal = serde_json::to_string(&probe).unwrap();
                let markup_literal = serde_json::to_string(&format!("<script>{probe}</script>"))
                    .unwrap()
                    .replace('<', "\\u003c");
                let frame_script = format!(
                    r#"
                    const frame = document.createElement('iframe');
                    if ({sandboxed}) frame.sandbox = 'allow-scripts';
                    if ({srcdoc}) {{
                        frame.srcdoc = {markup_literal};
                        document.body.appendChild(frame);
                    }} else {{
                        document.body.appendChild(frame);
                        frame.src = 'javascript:' + encodeURIComponent({probe_literal});
                    }}
                    void 0;
                    "#,
                );
                let popup_script = if nested {
                    let outer_markup = serde_json::to_string(&format!(
                        "<!doctype html><body><script>{frame_script}</script>",
                    ))
                    .unwrap();
                    format!(
                        "const outer = document.createElement('iframe');\
                        outer.srcdoc = {outer_markup}; document.body.appendChild(outer); void 0;"
                    )
                } else {
                    frame_script
                };
                let popup_literal = serde_json::to_string(&popup_script)
                    .unwrap()
                    .replace('<', "\\u003c");
                let opener_html = format!(
                    "<script>const popup = open('about:blank');\
                     popup.location.href = 'javascript:' + encodeURIComponent({popup_literal});</script>",
                );
                vm.fulfill_pending_subresource_fetch(
                    pending[0].internal_id,
                    200,
                    vec![
                        (
                            "Content-Type".to_owned(),
                            b"text/html; charset=utf-8".to_vec(),
                        ),
                        (
                            "Content-Security-Policy".to_owned(),
                            b"connect-src 'self'".to_vec(),
                        ),
                    ],
                    crate::runtime::RendererSyntheticResponseBody::from_bytes(
                        opener_html.into_bytes(),
                    ),
                )
                .unwrap();
                let context = format!(
                    "{constructor}, srcdoc={srcdoc}, nested={nested}, sandboxed={sandboxed}"
                );
                advance_page_task_executor_until_eval_equals(
                    &mut vm,
                    &loader,
                    "String(__popupChildOriginResult !== null)",
                    "true",
                    &context,
                )
                .await;
                let result: serde_json::Value = serde_json::from_str(
                    &vm.eval("JSON.stringify(__popupChildOriginResult)").unwrap(),
                )
                .unwrap();
                if result["result"] != "opened" {
                    vm.drain_ready_page_task_executor_turns_for_setup(&loader, 128)
                        .await
                        .unwrap();
                }
                assert_eq!(
                    result,
                    serde_json::json!({
                        "kind": "popup-child-origin",
                        "documentURL": if srcdoc { "about:srcdoc" } else { "about:blank" },
                        "result": "opened",
                    }),
                    "{context}; CSP violations={}",
                    vm.eval("JSON.stringify(__popupChildOriginViolations)")
                        .unwrap(),
                );
                let headers = tokio::time::timeout(std::time::Duration::from_secs(3), headers_rx)
                    .await
                    .expect("popup child handshake should arrive")
                    .expect("popup child header capture channel should stay open");
                server.await.expect("popup child TLS server should finish");
                let origin = header_value(&headers, "origin");
                assert_ne!(origin.as_deref(), Some(host_origin.as_str()), "{context}");
                assert_eq!(
                    origin.as_deref(),
                    Some(if sandboxed { "null" } else { &popup_origin }),
                    "{context}"
                );
            }
        }
    }
}

#[tokio::test]
async fn websocket_popup_child_frames_inherit_secure_popup_with_http_host() {
    assert_websocket_popup_child_frames_security(
        "http://websocket-host.test/",
        "https://websocket-opener.test/frame.html",
        "SecurityError",
    )
    .await;
}

#[tokio::test]
async fn websocket_popup_child_frames_do_not_inherit_https_host_security() {
    assert_websocket_popup_child_frames_security(
        "https://websocket-host.test/",
        "http://websocket-opener.test/frame.html",
        "allowed",
    )
    .await;
}

async fn assert_websocket_popup_child_frames_security(
    host_url: &str,
    opener_url: &str,
    expected: &str,
) {
    for srcdoc in [false, true] {
        for nested in [false, true] {
            let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
            let mut vm = new_page_task_executor_test_vm_with_loader(host_url, &loader);
            // Supply the opener's response without external networking, and
            // hold any allowed WebSocket handshake at the request boundary.
            vm.set_fetch_subresource_interception(SubresourceInterceptionClasses::ALL);
            vm.eval(&format!(
                r#"
                globalThis.__popupChildWebSocketResult = null;
                addEventListener('message', event => {{
                    if (event.data.kind === 'popup-child-websocket') {{
                        __popupChildWebSocketResult = event.data;
                    }}
                }});
                const frame = document.createElement('iframe');
                frame.src = {opener_url:?};
                document.body.appendChild(frame);
                "#,
            ))
            .unwrap();
            vm.drain_ready_page_task_executor_turns_for_setup(&loader, 128)
                .await
                .unwrap();
            let pending = vm.take_pending_subresource_fetch_infos();
            assert_eq!(pending.len(), 1);
            assert_eq!(
                pending[0].resource_type,
                crate::types::SubresourceResourceType::Document
            );
            assert_eq!(pending[0].url.as_str(), opener_url);

            // Both branches run the constructor in the innermost iframe's
            // script, rather than borrowing it through a cross-origin Window.
            let probe = r#"
                let result;
                try {
                    new WebSocket('ws://insecure.invalid/socket');
                    result = 'allowed';
                } catch (error) {
                    result = error.name;
                }
                top.opener.parent.postMessage({
                    kind: 'popup-child-websocket', documentURL: document.URL, result
                }, '*');
                void 0;
            "#;
            let probe_literal = serde_json::to_string(probe).unwrap();
            let markup_literal = serde_json::to_string(&format!("<script>{probe}</script>"))
                .unwrap()
                .replace('<', "\\u003c");
            let frame_script = format!(
                r#"
                const frame = document.createElement('iframe');
                if ({srcdoc}) {{
                    frame.srcdoc = {markup_literal};
                    document.body.appendChild(frame);
                }} else {{
                    document.body.appendChild(frame);
                    frame.src = 'javascript:' + encodeURIComponent({probe_literal});
                }}
                void 0;
                "#,
            );
            let popup_script = if nested {
                let outer_html = serde_json::to_string(&format!(
                    "<!doctype html><body><script>{frame_script}</script>"
                ))
                .unwrap();
                format!(
                    "const outer = document.createElement('iframe');\
                     outer.srcdoc = {outer_html}; document.body.appendChild(outer); void 0;"
                )
            } else {
                frame_script
            };
            let script_literal = serde_json::to_string(&popup_script)
                .unwrap()
                .replace('<', "\\u003c");
            let opener_html = format!(
                "<script>const popup = open('about:blank');\
                 popup.location.href = 'javascript:' + encodeURIComponent({script_literal});</script>"
            );
            // Child Document fulfillment queues its response; the production
            // Page task executor below runs the commit and the frame scripts.
            vm.fulfill_pending_subresource_fetch(
                pending[0].internal_id,
                200,
                vec![(
                    "Content-Type".to_owned(),
                    b"text/html; charset=utf-8".to_vec(),
                )],
                crate::runtime::RendererSyntheticResponseBody::from_bytes(opener_html.into_bytes()),
            )
            .unwrap();
            advance_page_task_executor_until_eval_equals(
                &mut vm,
                &loader,
                "String(__popupChildWebSocketResult !== null)",
                "true",
                &format!("popup child WebSocket: {host_url}, {opener_url}, srcdoc={srcdoc}, nested={nested}"),
            )
            .await;
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(
                    &vm.eval("JSON.stringify(__popupChildWebSocketResult)")
                        .unwrap()
                )
                .unwrap(),
                serde_json::json!({
                    "kind": "popup-child-websocket",
                    "documentURL": if srcdoc { "about:srcdoc" } else { "about:blank" },
                    "result": expected,
                }),
                "{host_url}, {opener_url}, srcdoc={srcdoc}, nested={nested}",
            );
        }
    }
}

#[tokio::test]
async fn websocket_popup_http_base_does_not_bypass_mixed_content() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let mut vm = new_storage_test_vm_with_loader("https://websocket-popup.test/", &loader);
    vm.eval(
        r#"
            (() => {
                const popup = window.open('about:blank');
                popup.location.href = `javascript:
                const base = document.createElement('base');
                base.href = 'http://different-origin.test/';
                document.head.appendChild(base);
                opener.__popupMixedContent = [WebSocket, WebSocketStream].map(Constructor => {
                    try {
                        new Constructor('ws://insecure.invalid/socket');
                        return 'allowed';
                    } catch (error) {
                        return error.name;
                    }
                }).join('|');
                void 0;`;
            })()
            "#,
    )
    .expect("popup mixed-content checks should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .unwrap()
    );
    let result = vm.eval("String(__popupMixedContent)").unwrap();
    assert_eq!(result, "SecurityError|SecurityError");
}

#[tokio::test]
async fn websocket_popup_https_base_does_not_create_secure_context() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let mut vm = new_storage_test_vm_with_loader("http://websocket-popup.test/", &loader);
    vm.eval(
        r#"
            (() => {
                const popup = window.open('about:blank');
                popup.location.href = `javascript:
                const base = document.createElement('base');
                base.href = 'https://different-origin.test/';
                document.head.appendChild(base);
                try {
                    opener.__popupMixedContent = new WebSocket('ws://insecure.invalid/socket').url;
                } catch (error) {
                    opener.__popupMixedContent = error.name;
                }
                void 0;`;
            })()
            "#,
    )
    .expect("insecure popup WebSocket construction should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .unwrap()
    );
    let result = vm.eval("String(__popupMixedContent)").unwrap();
    assert_eq!(result, "ws://insecure.invalid/socket");
}

#[derive(WebApiObject)]
#[webapi(plain)]
struct LoadingWorkerWrapperProbeDeclaration {}

fn loading_worker_wrapper_probe<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Object> {
    LoadingWorkerWrapperProbeDeclaration::new()
        .bind(scope)
        .expect("loading worker wrapper probe declaration should bind")
}

#[test]
fn loading_worker_terminate_blocks_late_script_loaded_transition() {
    let mut vm = new_storage_test_vm("https://example.com/");

    let (finished, post_after_finish) = vm
        .with_default_context_scope_and_checkpoint_for_test(|scope, host_ptr| {
            let host = unsafe { &mut *host_ptr };
            let wrapper = loading_worker_wrapper_probe(scope);
            let creator_storage_key = host
                .active_storage_context(scope, None)
                .storage_key()
                .clone();
            let top_level_site = creator_storage_key.top_level_site().to_owned();
            let owner = host
                .current_runtime_window_execution_context_binding(scope)
                .expect("test Worker should capture the main execution context");
            let outside_settings_load = host
                .register_dedicated_worker_outside_settings_load(owner.dispatch_scope())
                .expect("test Worker should capture its Document script-load authority");
            let worker_id = host.register_loading_worker(
                scope,
                wrapper,
                top_level_site,
                creator_storage_key,
                String::new(),
                moli_fetch::RequestCredentialsMode::SameOrigin,
                None,
                outside_settings_load,
                owner,
            );
            let queued_before_terminate = crate::context_bootstrap::structured_serialize_value(
                scope,
                v8::String::new(scope, "queued-before-terminate")
                    .expect("v8 string allocation")
                    .into(),
            )
            .expect("test worker message should serialize");
            assert!(host.post_worker_message(worker_id, queued_before_terminate));
            assert!(host.terminate_worker(worker_id));
            let finished = host.finish_loading_worker(
                worker_id,
                "https://example.com/worker.js".to_owned(),
                crate::worker::WorkerScriptSource::text(
                    "postMessage('late'); self.close();".to_owned(),
                ),
                None,
                crate::worker::WorkerScriptKind::Classic,
                true,
                None,
                None,
                Default::default(),
                Vec::new(),
                Vec::new(),
                crate::content_security_policy::ContentSecurityPolicyReportingEndpoints::default(),
            );
            let queued_after_finish = crate::context_bootstrap::structured_serialize_value(
                scope,
                v8::String::new(scope, "queued-after-finish")
                    .expect("v8 string allocation")
                    .into(),
            )
            .expect("test worker message should serialize");
            let post_after_finish = host.post_worker_message(worker_id, queued_after_finish);
            Ok::<_, anyhow::Error>((finished, post_after_finish))
        })
        .expect("loading worker termination probe should succeed");

    assert!(
        !finished,
        "late ScriptLoaded should not transition a terminated loading worker to running"
    );
    assert!(
        !post_after_finish,
        "terminated loading worker should be removed after the late ScriptLoaded path"
    );
}

#[test]
fn websocket_document_csp_blocks_connect_src_and_dispatches_event() {
    let mut vm = new_storage_test_vm("https://websocket-connect-csp.test/");
    vm.set_response_content_security_policies(&[String::from("connect-src 'none'")]);
    vm.set_response_content_security_report_only_policies(&[String::from("connect-src 'none'")]);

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
      instance: event instanceof SecurityPolicyViolationEvent
    });
  });
  const socket = new WebSocket("wss://websocket-connect-csp.test/socket");
  globalThis.__websocketCspResult = { readyState: socket.readyState, events };
  return socket.readyState;
})()
"#,
        )
        .expect("WebSocket CSP block probe should evaluate");

    assert_eq!(result, "0");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        2
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__websocketCspResult)")
            .expect("queued WebSocket CSP violations should be observable"),
        r#"{"readyState":0,"events":[{"blockedURI":"wss://websocket-connect-csp.test/socket","effectiveDirective":"connect-src","disposition":"report","instance":true},{"blockedURI":"wss://websocket-connect-csp.test/socket","effectiveDirective":"connect-src","disposition":"enforce","instance":true}]}"#
    );
}

#[test]
fn websocket_document_csp_block_precedes_mixed_content_rejection() {
    let mut vm = new_storage_test_vm("http://localhost:8000/trusted-types/reporting.html");
    vm.set_response_content_security_policies(&[String::from("connect-src 'none'")]);

    let result = vm
        .eval(
            r#"
(() => {
  const events = [];
  self.addEventListener("securitypolicyviolation", event => {
    events.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      disposition: event.disposition
    });
  });
  let outcome;
  try {
    const socket = new WebSocket("ws:/common/blank.html");
    outcome = `socket:${socket.readyState}:${socket.url}`;
  } catch (error) {
    outcome = `throw:${error.name}`;
  }
  globalThis.__websocketMixedContentCspResult = { outcome, events };
  return outcome;
})()
"#,
        )
        .expect("WebSocket CSP and mixed-content ordering probe should evaluate");

    assert_eq!(result, "socket:0:ws://common/blank.html");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__websocketMixedContentCspResult)")
            .expect("queued mixed-content WebSocket CSP violation should be observable"),
        r#"{"outcome":"socket:0:ws://common/blank.html","events":[{"blockedURI":"ws://common/blank.html","effectiveDirective":"connect-src","disposition":"enforce"}]}"#
    );
}

#[test]
fn websocket_document_csp_report_only_dispatches_without_blocking() {
    let mut vm = new_storage_test_vm("https://websocket-connect-report-only.test/");
    vm.set_response_content_security_report_only_policies(&[String::from("connect-src 'none'")]);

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
      instance: event instanceof SecurityPolicyViolationEvent
    });
  });
  const socket = new WebSocket("wss://websocket-connect-report-only.test/socket");
  globalThis.__websocketReportOnlyCspResult = { readyState: socket.readyState, events };
  return socket.readyState;
})()
"#,
        )
        .expect("WebSocket CSP report-only probe should evaluate");

    assert_eq!(result, "0");
    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__websocketReportOnlyCspResult)")
            .expect("queued report-only WebSocket CSP violation should be observable"),
        r#"{"readyState":0,"events":[{"blockedURI":"wss://websocket-connect-report-only.test/socket","effectiveDirective":"connect-src","disposition":"report","instance":true}]}"#
    );
}

// Chromium/WPT target tests below are intentionally ignored. They encode the
// WebSocket compatibility surface we still need to converge on, using local
// snippets derived from Chromium's `external/wpt/websockets` coverage.

#[test]
fn websocket_error_messages_preserve_utf16_code_units() {
    let mut vm = new_parsed_test_vm(
        "https://websocket-conversion.test/",
        "<html><body></body></html>",
    );
    let probe = include_str!("../../../tests/fixtures/websocket-error-message-utf16.js");
    assert_eq!(
        vm.eval(&format!(
            "{probe}\ndocument.body.innerHTML = '<iframe></iframe>';\n\
             JSON.stringify([websocketErrorMessageUtf16Probe(window), websocketErrorMessageUtf16Probe(document.querySelector('iframe').contentWindow)])"
        )).unwrap(),
        r#"["ok","ok"]"#
    );
}
