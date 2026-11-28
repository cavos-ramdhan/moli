use super::*;

#[test]
fn blob_and_fetch_body_streams_expose_the_readable_byte_stream_byob_contract() {
    let mut vm = new_storage_page_task_executor_test_vm("https://body-byte-streams.test/");

    vm.eval(
        r#"
        (() => {
          globalThis.__bodyByteStreamsResult = null;
          (async () => {
            const blobReader = new Blob([new Uint8Array([1, 2, 3, 4])])
              .stream()
              .getReader({ mode: "byob" });
            const blob = await blobReader.read(new Uint8Array(8));
            const blobDone = await blobReader.read(new Uint8Array(2));

            const response = new Response(new Uint8Array([5, 6, 7]));
            const responseReader = response.body.getReader({ mode: "byob" });
            const body = await responseReader.read(new Uint8Array(8));
            const bodyDone = await responseReader.read(new Uint8Array(2));

            globalThis.__bodyByteStreamsResult = JSON.stringify({
              blob: [Array.from(blob.value), blob.done, blobDone.value.byteLength, blobDone.done],
              response: [Array.from(body.value), body.done, bodyDone.value.byteLength, bodyDone.done],
              bodyUsed: response.bodyUsed
            });
          })();
        })()
        "#,
    )
    .expect("body byte streams should initialize");

    vm.eval_after_selected_page_tasks("0")
        .expect("body byte stream file-reading tasks should complete");
    let result = vm
        .eval("globalThis.__bodyByteStreamsResult")
        .expect("body byte stream result should evaluate");
    assert_eq!(
        result,
        r#"{"blob":[[1,2,3,4],false,0,true],"response":[[5,6,7],false,0,true],"bodyUsed":true}"#
    );
}

#[test]
fn resize_observer_entries_expose_box_size_arrays() {
    let mut vm = new_storage_test_vm("https://resize-observer-box-size.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const target = document.createElement('div');
  target.style.cssText = 'width: 41px; height: 23px';
  body.appendChild(target);
yield; // Publish this scene before reading its geometry.
  const observer = new ResizeObserver(() => {});
  observer.observe(target, { box: 'border-box' });
  const first = observer.takeRecords()[0];
  observer.observe(target, { box: 'device-pixel-content-box' });
  const second = observer.takeRecords()[0];
  return [
    first.target === target,
    Array.isArray(first.contentBoxSize),
    Array.isArray(first.borderBoxSize),
    Array.isArray(first.devicePixelContentBoxSize),
    first.contentBoxSize.length,
    first.contentBoxSize[0].inlineSize,
    first.contentBoxSize[0].blockSize,
    first.borderBoxSize[0].inlineSize,
    first.borderBoxSize[0].blockSize,
    second.devicePixelContentBoxSize[0].inlineSize,
    second.devicePixelContentBoxSize[0].blockSize,
    Object.keys(first.contentBoxSize[0]).length,
    Object.keys(ResizeObserverSize.prototype).join(','),
    first instanceof ResizeObserverEntry,
    first.contentBoxSize[0] instanceof ResizeObserverSize,
    ['contentBoxSize', 'borderBoxSize', 'devicePixelContentBoxSize']
      .every(name => Object.isFrozen(first[name]))
  ].join('|');
})()
"#,
    )
    .expect("ResizeObserver box-size entries should evaluate");

    assert_eq!(
        result,
        "true|true|true|true|1|41|23|41|23|41|23|0|inlineSize,blockSize|true|true|true"
    );
}

#[test]
fn resize_observer_observed_records_ignore_public_spoofing() {
    let mut vm = new_storage_test_vm("https://resize-observer-record-slots.test/");

    let result = eval_with_layout_publications(&mut vm,
            r#"
(function* () {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const target = document.createElement('div');
  const other = document.createElement('section');
  target.style.cssText = 'width: 10px; height: 20px';
  other.style.cssText = 'width: 30px; height: 40px';
  body.append(target, other);

  Object.prototype.__moliResizeObserverRecordTarget = other;
  Object.prototype.__moliResizeObserverRecordBox = 'device-pixel-content-box';
  target.__moliResizeObserverRecordTarget = other;
  target.__moliResizeObserverRecordBox = 'border-box';

yield; // Publish this scene before reading its geometry.
  const observer = new ResizeObserver(() => {});
  observer.observe(target, { box: 'content-box' });
  observer.observe(target, { box: 'border-box' });
  const first = observer.takeRecords();

  observer.observe(target);
  observer.observe(other);
  observer.unobserve(target);
  const second = observer.takeRecords();

  return JSON.stringify({
    first: [
      first.length,
      first[0] && first[0].target === target,
      first[0] && first[0].contentRect.width,
      first[0] && Object.getOwnPropertyNames(first[0]).some(name => name.startsWith('__moliResizeObserverRecord'))
    ].join('|'),
    second: [
      second.length,
      second[0] && second[0].target === other,
      second[0] && second[0].contentRect.width
    ].join('|'),
    targetSpoofVisible: target.__moliResizeObserverRecordTarget === other
  });
})()
"#,
        )
        .expect("ResizeObserver observed records should ignore public spoofing");

    assert_eq!(
        result,
        r#"{"first":"1|true|10|false","second":"1|true|30","targetSpoofVisible":true}"#
    );
}
