use super::*;

#[tokio::test(flavor = "current_thread")]
async fn compression_streams_roundtrip_through_response_and_multiple_buffer_sources() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://stream-runtime.test/", &loader);
    vm.eval(r#"
globalThis.compressionResult = 'pending';
(async () => {
  const result = [];
  for (const format of ['deflate-raw','deflate','gzip','brotli']) {
    const source = new ReadableStream({start(c) {
      c.enqueue(new Uint8Array([65,66]).buffer);
      c.enqueue(new DataView(new Uint8Array([0,67,68,0]).buffer, 1, 2));
      c.enqueue(new Uint8Array([0,69,70,0]).subarray(1,3));
      c.enqueue(new Uint8Array(0));
      c.close();
    }});
    const compressed = await new Response(source.pipeThrough(new CompressionStream(format))).arrayBuffer();
    const bytes = new Uint8Array(compressed);
    const split = new ReadableStream({start(c) {
      for (const byte of bytes) c.enqueue(new Uint8Array([byte]));
      c.close();
    }});
    const text = await new Response(split.pipeThrough(new DecompressionStream(format))).text();
    const empty = new ReadableStream({start(c) { c.close(); }});
    const emptyResult = await new Response(empty.pipeThrough(new CompressionStream(format))
      .pipeThrough(new DecompressionStream(format))).text();
    result.push([text, emptyResult, bytes.length > 0]);
  }
  return result;
})().then(result => compressionResult = result, e => compressionResult = [e.name, e.message]);
"#).unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(compressionResult !== 'pending')",
        "true",
        "compression_streams_roundtrip_through_response_and_multiple_buffer_sources",
    )
    .await;
    assert_eq!(
        vm.eval("JSON.stringify(compressionResult)").unwrap(),
        r#"[["ABCDEF","",true],["ABCDEF","",true],["ABCDEF","",true],["ABCDEF","",true]]"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn compression_streams_reject_invalid_chunks_and_corrupt_or_truncated_data() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://stream-runtime.test/", &loader);
    vm.eval(r#"
globalThis.compressionErrors = 'pending';
(async () => {
  const rejects = promise => promise.then(() => 'resolved', e => e.name);
  const results = [];
  for (const C of [CompressionStream, DecompressionStream]) {
    for (const chunk of ['bytes', {}, 1, null]) {
      const s = new C('gzip');
      const writer = s.writable.getWriter();
      const reader = s.readable.getReader();
      results.push(await Promise.all([rejects(reader.read()), rejects(writer.write(chunk))]));
    }
  }
  for (const format of ['deflate-raw','deflate','gzip','brotli']) {
    const source = new ReadableStream({start(c) { c.enqueue(new Uint8Array([65])); c.close(); }});
    const bytes = new Uint8Array(await new Response(source.pipeThrough(new CompressionStream(format))).arrayBuffer());
    for (const bad of [bytes.slice(0,-1), new Uint8Array([...bytes,0]), new Uint8Array([255,255])]) {
      const source = new ReadableStream({start(c) { c.enqueue(bad); c.close(); }});
      results.push(await rejects(new Response(source.pipeThrough(new DecompressionStream(format))).arrayBuffer()));
    }
  }
  return results;
})().then(result => compressionErrors = result, e => compressionErrors = [e.name,e.message]);
"#).unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(compressionErrors !== 'pending')",
        "true",
        "compression_streams_reject_invalid_chunks_and_corrupt_or_truncated_data",
    )
    .await;
    let result = vm.eval("JSON.stringify(compressionErrors)").unwrap();
    let result: serde_json::Value = serde_json::from_str(&result).unwrap();
    let result = result.as_array().unwrap();
    assert_eq!(result.len(), 20);
    for value in &result[..8] {
        assert_eq!(*value, serde_json::json!(["TypeError", "TypeError"]));
    }
    for value in &result[8..] {
        assert_eq!(*value, "TypeError");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn brotli_compression_preserves_backpressure_and_flushes_on_close() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://stream-runtime.test/", &loader);
    vm.eval(
        r#"
globalThis.brotliEvents = [];
globalThis.brotliStream = new CompressionStream('brotli');
globalThis.brotliWriter = brotliStream.writable.getWriter();
brotliWriter.write(new Uint8Array([65,66])).then(() => brotliEvents.push('write'));
"#,
    )
    .unwrap();
    assert_eq!(vm.eval("JSON.stringify(brotliEvents)").unwrap(), "[]");
    vm.eval(
        r#"
globalThis.brotliBytes = new Response(brotliStream.readable).arrayBuffer();
"#,
    )
    .unwrap();
    assert_eq!(
        vm.eval("JSON.stringify(brotliEvents)").unwrap(),
        r#"["write"]"#
    );
    vm.eval(
        r#"
globalThis.brotliResult = 'pending';
(async () => {
  await brotliWriter.close();
  const bytes = await brotliBytes;
  const source = new ReadableStream({start(c) { c.enqueue(bytes); c.close(); }});
  return await new Response(source.pipeThrough(new DecompressionStream('brotli'))).text();
})().then(value => brotliResult = value, error => brotliResult = error.message);
"#,
    )
    .unwrap();
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(brotliResult !== 'pending')",
        "true",
        "brotli_compression_preserves_backpressure_and_flushes_on_close",
    )
    .await;
    assert_eq!(vm.eval("brotliResult").unwrap(), "AB");
}
