use super::*;

#[tokio::test(flavor = "current_thread")]
async fn response_body_consumers_use_shared_content_type_helpers() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://response-body-mime.test/",
        &loader,
    );

    vm.eval(
        r#"
        (() => {
          globalThis.__responseBodyMimeProbe = null;
          Promise.all([
            new Response("a=1&b=two", {
              headers: [["Content-Type", " application/x-www-form-urlencoded;charset=UTF-8 "]]
            }).formData().then((formData) => Array.from(formData).join("|")),
            (() => {
              const formData = new FormData();
              formData.append("field", "value");
              formData.append("json", new Blob(['{"ok":true}'], { type: "Application/JSON" }));
              return new Response(formData).formData().then(async parsed => {
                const file = parsed.get("json");
                return [
                  parsed.get("field"),
                  file instanceof File,
                  file.name,
                  file.type,
                  await file.text()
                ].join("|");
              });
            })(),
            (() => {
              const formData = new FormData();
              formData.append("foo", new Blob(['{"bar":"baz"}'], { type: "application/json" }));
              return new Response(formData).blob().then(async blob => {
                const body = (await blob.text()).toLowerCase();
                const parsed = await new Response(body, {
                  headers: [["Content-Type", blob.type.toLowerCase()]]
                }).formData();
                return parsed.get("foo").type;
              });
            })(),
            new Response("body", {
              headers: [["Content-Type", "Text/Plain; Charset=UTF-8"]]
            }).blob().then((blob) => blob.type),
            new Response("body", {
              headers: [["Content-Type", "text/plain"], ["Content-Type", "application/json"]]
            }).blob().then((blob) => blob.type)
          ]).then((values) => {
            globalThis.__responseBodyMimeProbe = values;
          });
        })()
        "#,
    )
    .expect("Response body MIME probe should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__responseBodyMimeProbe !== null)",
        "true",
        "Body MIME conversions",
    )
    .await;
    let result = vm
        .eval_without_microtask_checkpoint_for_test(
            "JSON.stringify(globalThis.__responseBodyMimeProbe)",
        )
        .expect("Response body MIME promise chain should settle");

    assert_eq!(
        result,
        r#"["a,1|b,two","value|true|blob|application/json|{\"ok\":true}","application/json","text/plain; charset=utf-8","text/plain, application/json"]"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn response_body_consumers_materialize_readable_stream_chunks() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://response-body-stream.test/",
        &loader,
    );

    vm.eval(
        r#"
        (() => {
          globalThis.__responseBodyStreamProbe = [];
          const stream = new ReadableStream({
            start(controller) {
              Promise.resolve()
                .then(() => controller.enqueue(new Uint8Array([1, 2])))
                .then(() => controller.enqueue(new Uint8Array([3])))
                .then(() => controller.close());
            }
          });
          const response = new Response(stream);
          __responseBodyStreamProbe.push(`body:${response.body === stream}:${response.bodyUsed}`);
          const bodyPromise = response.arrayBuffer().then(
            (buffer) => __responseBodyStreamProbe.push(
              `bytes:${Array.from(new Uint8Array(buffer)).join(",")}:${response.bodyUsed}`
            ),
            (error) => __responseBodyStreamProbe.push(`bytes-error:${error.constructor.name}`)
          );
          __responseBodyStreamProbe.push(`after-call:${response.bodyUsed}`);

          const invalidChunk = new ReadableStream({
            start(controller) {
              controller.enqueue(new Uint8Array([9]).buffer);
              controller.close();
            }
          });
          const invalidPromise = new Response(invalidChunk).arrayBuffer().then(
            () => __responseBodyStreamProbe.push("invalid:resolved"),
            (error) => __responseBodyStreamProbe.push(`invalid:${error.constructor.name}`)
          );
          Promise.allSettled([bodyPromise, invalidPromise]).then(() => {
            __responseBodyStreamProbe.push("settled");
          });
        })()
        "#,
    )
    .expect("Response stream body probe should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__responseBodyStreamProbe.includes('settled'))",
        "true",
        "response_body_consumers_materialize_readable_stream_chunks",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__responseBodyStreamProbe.sort())")
        .expect("Response stream body probe result should evaluate");

    assert_eq!(
        result,
        r#"["after-call:true","body:true:false","bytes:1,2,3:true","invalid:TypeError","settled"]"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn response_clone_tees_user_readable_stream_body() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://response-clone-stream.test/",
        &loader,
    );

    vm.eval(
        r#"
        (() => {
          globalThis.__responseCloneStreamProbe = [];
          const stream = new ReadableStream({
            start(controller) {
              controller.enqueue(new Uint8Array([65, 66]));
              controller.close();
            }
          });
          const response = new Response(stream);
          const clone = response.clone();
          __responseCloneStreamProbe.push([
            "body",
            response.body !== stream,
            clone.body instanceof ReadableStream,
            response.body !== clone.body,
            response.bodyUsed,
            clone.bodyUsed
          ].join(":"));
          Promise.all([response.text(), clone.text()]).then(
            ([originalText, cloneText]) => {
              __responseCloneStreamProbe.push([
                "text",
                originalText,
                cloneText,
                response.bodyUsed,
                clone.bodyUsed
              ].join(":"));
            },
            (error) => __responseCloneStreamProbe.push(`error:${error.constructor.name}`)
          );

          const asyncStream = new ReadableStream({
            start(controller) {
              Promise.resolve()
                .then(() => controller.enqueue(new Uint8Array([67])))
                .then(() => controller.enqueue(new Uint8Array([68])))
                .then(() => controller.close());
            }
          });
          const asyncResponse = new Response(asyncStream);
          const asyncClone = asyncResponse.clone();
          Promise.all([asyncResponse.text(), asyncClone.text()]).then(
            ([originalText, cloneText]) => {
              __responseCloneStreamProbe.push(`async:${originalText}:${cloneText}`);
            },
            (error) => __responseCloneStreamProbe.push(`async-error:${error.constructor.name}`)
          );
        })()
        "#,
    )
    .expect("Response clone stream setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__responseCloneStreamProbe.length === 3)",
        "true",
        "response_clone_tees_user_readable_stream_body",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__responseCloneStreamProbe.sort())")
        .expect("Response clone stream probe result should evaluate");

    assert_eq!(
        result,
        r#"["async:CD:CD","body:true:true:true:false:false","text:AB:AB:true:true"]"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn response_clone_tees_pending_network_body_after_parent_consumption() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://response-clone-pending-stream.test/",
        &loader,
    );
    let body_source_id = crate::network_host::new_network_body_source_id();
    let document_url = Url::parse("https://response-clone-pending-stream.test/")
        .expect("document URL should parse");
    let response_url = Url::parse("https://response-clone-pending-stream.test/data.json")
        .expect("response URL should parse");

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let response =
                crate::network_host::build_fetch_response_object_from_stream_for_request_mode(
                    scope,
                    &document_url,
                    crate::network_host::FetchResponseRequest {
                        method: "GET",
                        mode: moli_fetch::RequestMode::Cors,
                    },
                    moli_fetch::ResponseHead {
                        final_url: response_url,
                        status: 200,
                        status_text: None,
                        headers: vec![("content-type".to_owned(), b"application/json".to_vec())],
                        request_cookie_report: None,
                        cookie_set_reports: Vec::new(),
                        redirected: false,
                        redirect_chain: Vec::new(),
                        from_cache: false,
                        cache_state: Default::default(),
                        negotiated_http_version: None,
                    },
                    body_source_id,
                );
            let global = context.global(scope);
            let _ = global.set(
                scope,
                v8str(scope, "__pendingFetchResponse").into(),
                response.into(),
            );
            Ok(())
        })
        .expect("pending fetch response should be installed");

    vm.eval(
        r#"
(() => {
  globalThis.__pendingFetchCloneProbe = [];
  const original = globalThis.__pendingFetchResponse;
  const firstClone = original.clone();
  const secondClone = firstClone.clone();
  const record = label => value => {
    globalThis.__pendingFetchCloneProbe.push(`${label}:${value}`);
  };
  const recordError = label => error => {
    globalThis.__pendingFetchCloneProbe.push(
      `${label}-error:${error && error.constructor && error.constructor.name}:${error && error.message}`
    );
  };
  Promise.allSettled([
    original.text().then(record("original"), recordError("original")),
    firstClone.text().then(record("first"), recordError("first"))
  ]).then(() => {
    secondClone.text().then(record("second"), recordError("second"));
  });
})()
"#,
    )
    .expect("pending fetch clone fan-out should evaluate");

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::network_host::enqueue_pending_network_body_chunk(
                scope,
                body_source_id,
                br#"{"ok":true}"#.to_vec(),
            );
            crate::network_host::close_pending_network_body_stream(scope, body_source_id);
            Ok(())
        })
        .expect("pending fetch response body should close");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__pendingFetchCloneProbe.length === 3)",
        "true",
        "response_clone_tees_pending_network_body_after_parent_consumption",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__pendingFetchCloneProbe.sort())")
        .expect("pending fetch clone probe result should evaluate");

    assert_eq!(
        result,
        r#"["first:{\"ok\":true}","original:{\"ok\":true}","second:{\"ok\":true}"]"#
    );
}

#[test]
fn pending_fetch_body_pipe_through_text_decoder_stream_pulls_future_chunks() {
    let mut vm = new_storage_test_vm("https://pending-fetch-pipe-through.test/");
    let body_source_id = crate::network_host::new_network_body_source_id();
    let document_url =
        Url::parse("https://pending-fetch-pipe-through.test/").expect("document URL should parse");
    let response_url = Url::parse("https://pending-fetch-pipe-through.test/stream.txt")
        .expect("response URL should parse");

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let response =
                crate::network_host::build_fetch_response_object_from_stream_for_request_mode(
                    scope,
                    &document_url,
                    crate::network_host::FetchResponseRequest {
                        method: "GET",
                        mode: moli_fetch::RequestMode::Cors,
                    },
                    moli_fetch::ResponseHead {
                        final_url: response_url,
                        status: 200,
                        status_text: None,
                        headers: vec![("content-type".to_owned(), b"text/plain".to_vec())],
                        request_cookie_report: None,
                        cookie_set_reports: Vec::new(),
                        redirected: false,
                        redirect_chain: Vec::new(),
                        from_cache: false,
                        cache_state: Default::default(),
                        negotiated_http_version: None,
                    },
                    body_source_id,
                );
            let global = context.global(scope);
            let _ = global.set(
                scope,
                v8str(scope, "__pendingPipeResponse").into(),
                response.into(),
            );
            Ok(())
        })
        .expect("pending fetch response should be installed");

    vm.eval(
        r#"
(() => {
  globalThis.__pendingPipeEvents = [];
  const reader = globalThis.__pendingPipeResponse.body
    .pipeThrough(new TextDecoderStream())
    .getReader();
  (async () => {
    for (;;) {
      const { value, done } = await reader.read();
      globalThis.__pendingPipeEvents.push(done ? "done" : `chunk:${value}`);
      if (done) break;
    }
  })().then(
    () => globalThis.__pendingPipeEvents.push("settled"),
    error => globalThis.__pendingPipeEvents.push(`error:${error && error.constructor && error.constructor.name}`)
  );
})()
"#,
    )
    .expect("pending fetch pipeThrough setup should evaluate");

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::network_host::enqueue_pending_network_body_chunk(
                scope,
                body_source_id,
                b"O".to_vec(),
            );
            Ok(())
        })
        .expect("first pending fetch response body chunk should enqueue");

    for _ in 0..4 {
        vm.eval("0")
            .expect("first pending pipeThrough chunk should drain");
    }
    let first = vm
        .eval("JSON.stringify(globalThis.__pendingPipeEvents)")
        .expect("first pending pipeThrough result should evaluate");
    assert_eq!(first, r#"["chunk:O"]"#);

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::network_host::enqueue_pending_network_body_chunk(
                scope,
                body_source_id,
                b"K".to_vec(),
            );
            crate::network_host::close_pending_network_body_stream(scope, body_source_id);
            Ok(())
        })
        .expect("second pending fetch response body chunk should enqueue and close");

    for _ in 0..8 {
        vm.eval("0")
            .expect("pending pipeThrough close should drain");
    }
    let result = vm
        .eval("JSON.stringify(globalThis.__pendingPipeEvents)")
        .expect("pending pipeThrough result should evaluate");

    assert_eq!(result, r#"["chunk:O","chunk:K","done","settled"]"#);
}

#[test]
fn materialize_response_object_preserves_redirected_slot() {
    let vm = new_storage_test_vm("https://response-materialize-redirected.test/");
    let document_url = Url::parse("https://response-materialize-redirected.test/")
        .expect("document URL should parse");
    let final_url = Url::parse("https://response-materialize-redirected.test/final.txt")
        .expect("final URL should parse");
    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;

    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let response = crate::network_host::build_fetch_response_object_for_request_mode(
                scope,
                &document_url,
                crate::network_host::FetchResponseRequest {
                    method: "GET",
                    mode: moli_fetch::RequestMode::Cors,
                },
                moli_fetch::Response::from_head_and_text_body(
                    moli_fetch::ResponseHead {
                        final_url: final_url.clone(),
                        status: 200,
                        status_text: None,
                        headers: vec![("content-type".to_owned(), b"text/plain".to_vec())],
                        request_cookie_report: None,
                        cookie_set_reports: Vec::new(),
                        redirected: true,
                        redirect_chain: Vec::new(),
                        from_cache: false,
                        cache_state: Default::default(),
                        negotiated_http_version: None,
                    },
                    "redirected-body".to_owned(),
                ),
            );
            let materialized =
                crate::network_host::materialize_response_object(scope, response.into(), "test")
                    .expect("materialized response should be accepted");
            assert_eq!(materialized.head.metadata.final_url(), Some(&final_url));
            assert_eq!(materialized.head.metadata.response_type.as_str(), "basic");
            assert!(materialized.head.metadata.redirected);
            assert_eq!(materialized.head.status, 200);
            assert_eq!(materialized.body, b"redirected-body".to_vec());
            Ok(())
        })
        .expect("redirected response should materialize");
}

#[tokio::test]
async fn filtered_response_materialization_preserves_urls_across_clone_and_cache() {
    use crate::types::FetchResponseType::{Opaque, OpaqueRedirect};
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    for (response_type, filter) in [("opaque", Opaque), ("opaqueredirect", OpaqueRedirect)] {
        let mut vm = new_storage_page_task_executor_test_vm_with_loader(
            "https://response-materialize-filtered.test/",
            &loader,
        );
        let final_url = Url::parse(
            "https://cross-response-materialize-filtered.test/redirect-start?x=%23#hidden",
        )
        .expect("final URL should parse");
        let context_ptr: *const v8::Global<v8::Context> =
            &vm.current_main_world().unwrap().context as *const _;

        vm.renderer_document_isolate
        .with_entered_renderer_document_isolate({
            let final_url = final_url.clone();
            move |isolate| {
                let scope = std::pin::pin!(v8::HandleScope::new(isolate));
                let scope = &mut scope.init();
                let context = unsafe { v8::Local::new(scope, &*context_ptr) };
                let scope = &mut v8::ContextScope::new(scope, context);
                let response = crate::network_host::build_fetch_response_object_from_body_source_with_metadata(
                    scope,
                    "GET",
                    moli_fetch::ResponseHead {
                        final_url: final_url.clone(),
                        status: 302,
                            status_text: None,
                        headers: vec![("location".to_owned(), b"target.html".to_vec())],
                        request_cookie_report: None,
                        cookie_set_reports: Vec::new(),
                        redirected: false,
                        redirect_chain: Vec::new(),
                        from_cache: false,
                        cache_state: Default::default(),
                        negotiated_http_version: None,
                    },
                    moli_fetch::ResponseBody::materialized_bytes(Vec::new()),
                    &moli_fetch_types::FetchResponseMetadata { response_type: filter, url_list: vec![final_url.clone()], timing_allow_passed: false, redirected: false },
                );
                let global = context.global(scope);
                let _ = global.set(
                    scope,
                    v8str(scope, "__filteredResponse").into(),
                    response.into(),
                );
                let (head, _) =
                    crate::network_host::materialize_response_object_head(
                        scope,
                        response.into(),
                        "test",
                    )
                    .expect("filtered response head should materialize with internal URL");
                assert_eq!(head.metadata.final_url(), Some(&final_url));
                assert_eq!(head.metadata.response_type.as_str(), response_type);
                assert_eq!(head.status, 0);
                Ok(())
            }
        })
        .expect("filtered response should install");

        let visible_url = vm
            .eval("globalThis.__filteredResponse.url")
            .expect("filtered response visible URL should evaluate");
        let expected_url = if response_type == "opaque" {
            ""
        } else {
            "https://cross-response-materialize-filtered.test/redirect-start?x=%23"
        };
        assert_eq!(visible_url, expected_url);

        vm.exec(
            r#"
        globalThis.__filteredResponseClone = globalThis.__filteredResponse.clone();
        globalThis.__filteredResponseCacheClone = globalThis.__filteredResponse.clone();
        globalThis.__filteredResponseCacheProbe = "pending";
        (async () => {
          const bucket = await navigator.storageBuckets.open("filtered-response-url");
          const cache = await bucket.caches.open("responses");
          await cache.put("redirect", globalThis.__filteredResponseCacheClone);
          globalThis.__filteredResponseCached = await cache.match("redirect");
          await navigator.storageBuckets.delete("filtered-response-url");
          globalThis.__filteredResponseCacheProbe = [
            globalThis.__filteredResponseCached.type,
            globalThis.__filteredResponseCached.status,
            globalThis.__filteredResponseCached.url,
            globalThis.__filteredResponseCached.body === null
          ].join("|");
        })().catch(error => {
          globalThis.__filteredResponseCacheProbe =
            "error:" + String(error && error.name) + ":" + String(error && error.message);
        });
        "#,
            None,
        )
        .expect("filtered response cache roundtrip should schedule");

        advance_page_task_executor_until_eval_equals(
            &mut vm,
            &loader,
            "String(globalThis.__filteredResponseCacheProbe !== 'pending')",
            "true",
            "filtered response cache roundtrip should settle",
        )
        .await;
        let cache_probe = vm
            .eval("String(globalThis.__filteredResponseCacheProbe)")
            .expect("filtered response cache roundtrip should settle");
        assert_eq!(
            cache_probe,
            format!("{response_type}|0|{expected_url}|true")
        );
        assert_eq!(
            vm.eval("__filteredResponseClone.url").unwrap(),
            expected_url
        );

        let context_ptr: *const v8::Global<v8::Context> =
            &vm.current_main_world().unwrap().context as *const _;
        vm.renderer_document_isolate
            .with_entered_renderer_document_isolate(move |isolate| {
                let scope = std::pin::pin!(v8::HandleScope::new(isolate));
                let scope = &mut scope.init();
                let context = unsafe { v8::Local::new(scope, &*context_ptr) };
                let scope = &mut v8::ContextScope::new(scope, context);
                let global = context.global(scope);
                let clone = global
                    .get(scope, v8str(scope, "__filteredResponseClone").into())
                    .expect("filtered response clone should exist");
                let materialized_clone =
                    crate::network_host::materialize_response_object(scope, clone, "clone")
                        .expect("filtered response clone should preserve internal URL");
                assert_eq!(
                    materialized_clone.head.metadata.final_url(),
                    Some(&final_url)
                );
                assert_eq!(
                    materialized_clone.head.metadata.response_type.as_str(),
                    response_type
                );

                let cached = global
                    .get(scope, v8str(scope, "__filteredResponseCached").into())
                    .expect("cached filtered response should exist");
                let materialized_cached =
                    crate::network_host::materialize_response_object(scope, cached, "cache")
                        .expect("cached filtered response should preserve internal URL");
                assert_eq!(
                    materialized_cached.head.metadata.final_url(),
                    Some(&final_url)
                );
                assert_eq!(
                    materialized_cached.head.metadata.response_type.as_str(),
                    response_type
                );
                Ok(())
            })
            .expect("filtered response clone/cache should materialize");
    }
}

#[test]
fn materialize_response_object_rejects_locked_response_body() {
    let mut vm = new_storage_test_vm("https://response-materialize-locked.test/");
    let state = vm
        .eval(
            r#"
(() => {
  const response = new Response(new ReadableStream({
    start(controller) {
      controller.enqueue(new Uint8Array([1]));
    }
  }));
  globalThis.__lockedMaterializeResponse = response;
  globalThis.__lockedMaterializeReader = response.body.getReader();
  return String(response.body.locked) + "|" + String(response.bodyUsed);
})()
"#,
        )
        .expect("locked response setup should evaluate");
    assert_eq!(state, "true|false");

    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let global = context.global(scope);
            let response = global
                .get(scope, v8str(scope, "__lockedMaterializeResponse").into())
                .expect("locked response should be installed");
            let error = crate::network_host::materialize_response_object(scope, response, "test")
                .expect_err("locked response body should be rejected");
            assert_eq!(error, "test rejected a Response whose body is locked.");
            Ok(())
        })
        .expect("locked response should reject materialization");
}

#[tokio::test(flavor = "current_thread")]
async fn fetch_body_text_removes_one_initial_utf8_bom() {
    assert_body_utf8_bom_probe("text").await;
}

#[tokio::test(flavor = "current_thread")]
async fn fetch_body_json_removes_initial_utf8_bom_and_preserves_syntax_errors() {
    assert_body_utf8_bom_probe("json").await;
}

#[tokio::test(flavor = "current_thread")]
async fn fetch_body_binary_and_form_methods_preserve_bom_bytes() {
    assert_body_utf8_bom_probe("bytes").await;
}

#[test]
fn fetched_null_bodies_discard_payloads_without_registering_pending_streams() {
    use crate::network_host::{FetchResponseRequest, MaterializedResponseBody};

    let vm = new_storage_test_vm("https://null-response.test/");
    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;
    let host = vm._context_host.clone();
    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let document_url = Url::parse("https://null-response.test/").unwrap();
            for (method, status) in [
                ("HEAD", 200), ("HEAD", 302), ("CONNECT", 200),
                ("GET", 101), ("GET", 103), ("GET", 204), ("GET", 205), ("GET", 304),
            ] {
                for opaque in [false, true] {
                    for source in ["response", "bytes", "stream", "preload"] {
                        let request = FetchResponseRequest {
                            method,
                            mode: if opaque { moli_fetch::RequestMode::NoCors } else { moli_fetch::RequestMode::Cors },
                        };
                        let head = moli_fetch::ResponseHead {
                            status_text: None,
                            final_url: Url::parse("https://cross-null-response.test/data").unwrap(),
                            status,
                            headers: vec![("content-type".to_owned(), b"text/plain".to_vec())],
                            request_cookie_report: None,
                            cookie_set_reports: Vec::new(),
                            redirected: false,
                            redirect_chain: Vec::new(),
                            from_cache: false,
                            cache_state: Default::default(),
                            negotiated_http_version: None,
                        };
                        let id = crate::network_host::new_network_body_source_id();
                        let metadata = head.fetch_metadata(&(&document_url).into(), request.mode);
                        let response = match source {
                            "response" => crate::network_host::build_fetch_response_object_for_request_mode(
                                scope, &document_url, request,
                                moli_fetch::Response::from_head_and_text_body(head, "discard me".to_owned()),
                            ),
                            "bytes" => crate::network_host::build_fetch_response_object_from_body_source_with_metadata(
                                scope, request.method, head,
                                moli_fetch::ResponseBody::materialized_bytes(b"discard me".to_vec()),
                                &metadata,
                            ),
                            "stream" => crate::network_host::build_fetch_response_object_from_stream_for_request_mode(
                                scope, &document_url, request, head, id,
                            ),
                            "preload" => crate::network_host::build_navigation_preload_response_object_from_stream_with_metadata(
                                scope, &document_url, request.method, head, id, &metadata,
                            ),
                            _ => unreachable!(),
                        };
                        assert!(response.get(scope, v8str(scope, "body").into()).unwrap().is_null(),
                            "{method}/{status}/{opaque}/{source}");
                        assert!(!host.borrow().pending_network_body_sources.contains_key(&id));
                        crate::network_host::enqueue_pending_network_body_chunk(scope, id, b"late bytes".to_vec());
                        crate::network_host::error_pending_network_body_stream(scope, id, "late error".to_owned());
                        crate::network_host::close_pending_network_body_stream(scope, id);
                        match crate::network_host::materialize_response_object_body(scope, response, "null body") {
                            MaterializedResponseBody::Ready(bytes) => assert!(bytes.is_empty()),
                            _ => panic!("null internal body must materialize immediately: {method}/{status}/{opaque}/{source}"),
                        }
                        assert!(host.borrow().pending_network_body_sources.is_empty());
                        assert!(host.borrow().pending_network_body_clones.is_empty());
                    }
                }
            }
            Ok(())
        })
        .expect("null response body checks should complete");
}

#[test]
fn url_search_params_internal_objects_ignore_public_constructor_replacements() {
    let mut vm = new_storage_test_vm("https://url-intrinsic-query.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/url-intrinsic-query-objects.js"
    ))
    .expect("URL intrinsic query fixture should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__uiEventResults)")
            .expect("URL intrinsic query results should serialize"),
    )
    .expect("URL intrinsic query results should be valid JSON");
    let checks = facts["checks"].as_array().expect("query checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 10);
}
