use super::*;

#[test]
fn compression_streams_have_branded_endpoints_and_validate_formats() {
    let mut vm = stream_test_vm();
    let result = vm.eval_json(r#"
JSON.stringify([CompressionStream, DecompressionStream].map(C => {
  const stream = new C('gzip');
  const other = new (C === CompressionStream ? DecompressionStream : CompressionStream)('gzip');
  const throws = fn => { try { fn(); return false; } catch (e) { return e instanceof TypeError; } };
  return {
    length: C.length,
    own: Object.getOwnPropertyNames(stream),
    endpoints: stream.readable instanceof ReadableStream && stream.writable instanceof WritableStream,
    same: stream.readable === stream.readable && stream.writable === stream.writable,
    newRequired: throws(() => C('gzip')),
    notTransform: throws(() => Object.getOwnPropertyDescriptor(TransformStream.prototype, 'readable').get.call(stream)),
    formats: [undefined, '', 'GZIP', 'gzip ', 'zip', 'br', 'BROTLI', 'brotli ', Symbol()].every(f => throws(() => new C(f))),
    receiver: ['readable','writable'].every(key => {
      const get = Object.getOwnPropertyDescriptor(C.prototype, key).get;
      return [C.prototype, {}, Object.create(C.prototype), other, new TransformStream()]
        .every(receiver => throws(() => get.call(receiver)));
    })
  };
}))
"#).unwrap();
    let expected = serde_json::json!({
        "length": 1, "own": [], "endpoints": true, "same": true,
        "newRequired": true, "notTransform": true, "formats": true, "receiver": true
    });
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result).unwrap(),
        serde_json::json!([expected, expected])
    );
    vm.close().unwrap();
}

#[test]
fn compression_streams_preserve_backpressure_and_cancel_or_abort_reasons() {
    let mut vm = stream_test_vm();
    vm.eval_json(
        r#"
globalThis.compressionEvents = [];
globalThis.compressor = new CompressionStream('gzip');
globalThis.compressionWriter = compressor.writable.getWriter();
compressionWriter.write(new Uint8Array([65])).then(() => compressionEvents.push('write'));
"#,
    )
    .unwrap();
    assert_eq!(
        vm.eval_json("JSON.stringify(compressionEvents)").unwrap(),
        "[]"
    );
    vm.eval_json(r#"
compressor.readable.getReader().read().then(({value,done}) => compressionEvents.push(`${value instanceof Uint8Array}:${done}`));
"#).unwrap();
    assert_eq!(
        vm.eval_json("JSON.stringify(compressionEvents.sort())")
            .unwrap(),
        r#"["true:false","write"]"#
    );
    vm.eval_json(
        r#"
globalThis.compressionCancellation = 'pending';
(async () => {
  const reason = {};
  const result = [];
  for (const format of ['deflate-raw','deflate','gzip','brotli']) {
    for (const C of [CompressionStream, DecompressionStream]) {
      const s = new C(format);
      const writer = s.writable.getWriter();
      const closed = writer.closed.catch(e => e === reason);
      const write = writer.write(new Uint8Array([1])).catch(e => e === reason);
      await s.readable.cancel(reason);
      result.push(await closed, await write);
      const aborted = new C(format);
      const reader = aborted.readable.getReader();
      const read = reader.read().catch(e => e === reason);
      await aborted.writable.abort(reason);
      result.push(await read);
    }
  }
  return result;
})().then(result => compressionCancellation = result, e => compressionCancellation = e.message);
"#,
    )
    .unwrap();
    let result = vm
        .eval_json("JSON.stringify(compressionCancellation)")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<bool>>(&result).unwrap(),
        vec![true; 24]
    );
    vm.close().unwrap();
}
