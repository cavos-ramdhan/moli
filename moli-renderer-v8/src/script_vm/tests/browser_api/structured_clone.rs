use super::*;

#[test]
fn structured_clone_deserializes_in_the_receiver_realm() {
    let mut vm = new_storage_test_vm("https://structured-clone-receiver-realm.test/");

    vm.eval(
        r#"
        (() => {
          const frame = document.createElement("iframe");
          (document.body || document.documentElement || document).appendChild(frame);
          globalThis.__structuredCloneRealmFrame = frame;
          return "ready";
        })()
        "#,
    )
    .expect("structuredClone receiver Realm setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const frame = globalThis.__structuredCloneRealmFrame;
              const child = frame.contentWindow;
              const constructors = ["Object", "Array", "Date", "RegExp"];
              const intoTop = constructors.map(name => {
                const clone = child.structuredClone.call(window, new child[name]);
                return Object.getPrototypeOf(clone) === window[name].prototype;
              });
              const intoChild = constructors.map(name => {
                const clone = window.structuredClone.call(child, new window[name]);
                return Object.getPrototypeOf(clone) === child[name].prototype;
              });

              const buffer = new child.ArrayBuffer(8);
              const transferred = child.structuredClone.call(window, buffer, {
                transfer: [buffer]
              });

              const exceptionRealm = callback => {
                try {
                  callback();
                  return "missing";
                } catch (error) {
                  return error instanceof child.TypeError ? "child" : "other";
                }
              };
              const illegalInvocation = exceptionRealm(() =>
                child.structuredClone.call({}, 1));
              const missingArgument = exceptionRealm(() =>
                child.structuredClone.call(window));

              frame.remove();
              const detached = child.structuredClone("detached") === undefined;

              return JSON.stringify({
                intoTop,
                intoChild,
                transfer: [
                  buffer.byteLength,
                  transferred.byteLength,
                  transferred instanceof window.ArrayBuffer
                ],
                illegalInvocation,
                missingArgument,
                detached
              });
            })()
            "#,
        )
        .expect("cross-Realm structuredClone probe should evaluate");

    assert_eq!(
        result,
        r#"{"intoTop":[true,true,true,true],"intoChild":[true,true,true,true],"transfer":[0,8,true],"illegalInvocation":"child","missingArgument":"child","detached":true}"#,
    );
}

#[test]
fn structured_clone_rejects_real_performance_entries_without_prototype_spoofing() {
    let document_url = Url::parse("https://performance-entry-clone.test/").expect("document URL");
    let mut vm = new_storage_test_vm(document_url.as_str());
    vm.record_script_subresource_network_result(
        document_url.clone(),
        document_url.join("resource.js").expect("resource URL"),
        &Err("synthetic resource failure".to_owned()),
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const probe = callback => {
                try {
                  callback();
                  return "ok";
                } catch (error) {
                  return error && error.name;
                }
              };
              const navigation = performance.getEntriesByType("navigation")[0];
              const resource = performance.getEntriesByType("resource")[0];
              performance.mark("clone-mark");
              const mark = performance.getEntriesByName("clone-mark")[0];
              performance.measure("clone-measure");
              const measure = performance.getEntriesByName("clone-measure")[0];
              navigation.expando = "still not clonable";

              const fake = Object.create(PerformanceEntry.prototype);
              fake.value = 7;
              const fakeClone = structuredClone(fake);
              const plainClone = structuredClone({
                name: navigation.name,
                entryType: navigation.entryType,
                startTime: navigation.startTime,
                duration: navigation.duration
              });

              return JSON.stringify({
                navigation: probe(() => structuredClone(navigation)),
                resource: probe(() => structuredClone(resource)),
                mark: probe(() => structuredClone(mark)),
                measure: probe(() => structuredClone(measure)),
                postMessage: probe(() => window.postMessage(navigation, "*")),
                fake: [fakeClone.value, fakeClone instanceof PerformanceEntry],
                plain: [plainClone.entryType, typeof plainClone.startTime]
              });
            })()
            "#,
        )
        .expect("PerformanceEntry structured clone probe should evaluate");

    assert_eq!(
        result,
        r#"{"navigation":"DataCloneError","resource":"DataCloneError","mark":"DataCloneError","measure":"DataCloneError","postMessage":"DataCloneError","fake":[7,false],"plain":["navigation","number"]}"#
    );
}

#[test]
fn structured_clone_preserves_opfs_locator_and_source_handle() {
    let mut vm = new_storage_page_task_executor_test_vm("https://opfs-structured-clone.test/");

    vm.exec(
        r#"
        globalThis.__opfsStructuredCloneProbe = "pending";
        (async () => {
          const root = await navigator.storage.getDirectory();
          const directory = await root.getDirectoryHandle("clone-dir", { create: true });
          const file = await directory.getFileHandle("clone.txt", { create: true });
          const writer = await file.createWritable();
          await writer.write("clone bytes");
          await writer.close();

          const cloned = structuredClone({ root, handles: [file, file] });
          const clonedFile = cloned.handles[0];
          globalThis.__opfsStructuredCloneProbe = JSON.stringify({
            rootBrand: cloned.root instanceof FileSystemDirectoryHandle,
            fileBrand: clonedFile instanceof FileSystemFileHandle,
            sharedReference: cloned.handles[0] === cloned.handles[1],
            distinctFromSource: clonedFile !== file,
            sameEntry: await clonedFile.isSameEntry(file),
            resolved: await cloned.root.resolve(clonedFile),
            text: await (await clonedFile.getFile()).text()
          });
        })().catch(error => {
          globalThis.__opfsStructuredCloneProbe =
            `error:${error && error.name}:${error && error.message}`;
        });
        "#,
        None,
    )
    .expect("OPFS structuredClone probe should schedule");

    let result = vm
        .eval_after_selected_page_tasks("String(globalThis.__opfsStructuredCloneProbe)")
        .expect("OPFS structuredClone probe should settle");
    assert_eq!(
        result,
        r#"{"rootBrand":true,"fileBrand":true,"sharedReference":true,"distinctFromSource":true,"sameEntry":true,"resolved":["clone-dir","clone.txt"],"text":"clone bytes"}"#
    );
}

#[tokio::test]
async fn blob_iframe_inherits_secure_origin_for_opfs_handle_messages() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://opfs-blob-frame-clone.test/page.html",
        &loader,
    );

    let setup = vm
        .eval(
            r#"
(() => {
  globalThis.__opfsBlobFrameCloneProbe = "pending";
  let frame;
  addEventListener("message", async event => {
    if (!event.data || event.source !== frame.contentWindow) {
      return;
    }
    if (event.data.kind === "ready") {
      const root = await navigator.storage.getDirectory();
      frame.contentWindow.postMessage({ kind: "handle", root }, "*");
      return;
    }
    if (event.data.kind === "result" || event.data.kind === "messageerror") {
      globalThis.__opfsBlobFrameCloneProbe = JSON.stringify(event.data);
    }
  });

  const childMarkup = `<!doctype html><script>
    addEventListener("message", event => {
      const root = event.data && event.data.root;
      parent.postMessage({
        kind: "result",
        secure: isSecureContext,
        interfaceExposed: "FileSystemHandle" in globalThis,
        directoryInterfaceExposed: "FileSystemDirectoryHandle" in globalThis,
        directoryBrand: root instanceof FileSystemDirectoryHandle,
        rootName: root.name
      }, "*");
    });
    addEventListener("messageerror", () => {
      parent.postMessage({ kind: "messageerror", secure: isSecureContext }, "*");
    });
    parent.postMessage({ kind: "ready" }, "*");
  <\/script>`;
  frame = document.createElement("iframe");
  frame.src = URL.createObjectURL(new Blob([childMarkup], { type: "text/html" }));
  (document.body || document.documentElement || document).appendChild(frame);
  return "queued";
})()
"#,
        )
        .expect("blob iframe OPFS clone setup should evaluate");
    assert_eq!(setup, "queued");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__opfsBlobFrameCloneProbe)",
        r#"{"kind":"result","secure":true,"interfaceExposed":true,"directoryInterfaceExposed":true,"directoryBrand":true,"rootName":""}"#,
        "blob iframe OPFS clone",
    )
    .await;
}

#[tokio::test]
async fn sandboxed_blob_iframe_keeps_opaque_storage_context_for_opfs_messages() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://sandboxed-blob-frame.test/page.html",
        &loader,
    );

    let setup = vm
        .eval(
            r#"
(() => {
  globalThis.__sandboxedBlobFrameProbe = "pending";
  let frame;
  let sourceFile;
  let sourceDirectory;
  let rejectionCount = 0;
  addEventListener("message", async event => {
    if (!event.data || event.source !== frame.contentWindow) {
      return;
    }
    if (event.data.kind === "ready") {
      const root = await navigator.storage.getDirectory();
      sourceFile = await root.getFileHandle("sequential-file", { create: true });
      sourceDirectory =
        await root.getDirectoryHandle("sequential-directory", { create: true });
      frame.contentWindow.postMessage({ kind: "handle", handle: sourceFile }, "*");
      return;
    }
    if (event.data.kind === "message") {
      globalThis.__sandboxedBlobFrameProbe = "unexpected-message";
      return;
    }
    if (event.data.kind === "messageerror") {
      rejectionCount += 1;
      if (rejectionCount === 1) {
        frame.contentWindow.postMessage(
          { kind: "handle", handle: sourceDirectory },
          "*"
        );
        return;
      }
      globalThis.__sandboxedBlobFrameProbe = JSON.stringify({
        rejectionCount,
        origin: event.data.origin,
        secure: event.data.secure,
        interfaceExposed: event.data.interfaceExposed,
        storageExposed: event.data.storageExposed,
        getDirectory: event.data.getDirectory,
        sourceStillUsable:
          sourceFile.name === "sequential-file" &&
          sourceDirectory.name === "sequential-directory"
      });
    }
  });
  const childMarkup = `<!doctype html><script>
    addEventListener("message", () => {
      parent.postMessage({ kind: "message" }, "*");
    });
    addEventListener("messageerror", async () => {
      let getDirectory;
      try {
        await navigator.storage.getDirectory();
        getDirectory = "resolved";
      } catch (error) {
        getDirectory = error && error.name;
      }
      parent.postMessage({
        kind: "messageerror",
        origin: location.origin,
        secure: isSecureContext,
        interfaceExposed: "FileSystemHandle" in globalThis,
        storageExposed: "storage" in navigator,
        getDirectory
      }, "*");
    });
    parent.postMessage({ kind: "ready" }, "*");
  <\/script>`;
  frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.src = URL.createObjectURL(new Blob([childMarkup], { type: "text/html" }));
  (document.body || document.documentElement || document).appendChild(frame);
  return "queued";
})()
"#,
        )
        .expect("sandboxed blob iframe setup should evaluate");
    assert_eq!(setup, "queued");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__sandboxedBlobFrameProbe)",
        r#"{"rejectionCount":2,"origin":"null","secure":true,"interfaceExposed":true,"storageExposed":true,"getDirectory":"SecurityError","sourceStillUsable":true}"#,
        "sandboxed blob iframe OPFS rejection",
    )
    .await;
}

#[test]
fn dom_exception_factories_capture_v8_stacks_without_author_lookup() {
    let mut vm = new_storage_page_task_executor_test_vm("https://native-error-stack.test/");
    assert_eq!(vm.eval(r#"(() => {
      document.body.innerHTML = '<iframe></iframe>';
      const other = document.querySelector('iframe').contentWindow;
      for (const realm of [window, other]) {
        const descriptor = Object.getOwnPropertyDescriptor(realm.Error, 'captureStackTrace');
        Object.defineProperty(realm.Error, 'captureStackTrace', {configurable:true, get() {throw 42;}});
        try {
          for (const error of [new realm.DOMException('message', 'AbortError'),
            new realm.QuotaExceededError('full'), new realm.RTCError({errorDetail:'dtls-failure'}, 'rtc')]) {
            if (typeof error.stack !== 'undefined' || Object.hasOwn(error,'stack')) throw Error('script data stack');
          }
          let syntax;
          try { document.querySelector('['); } catch(error) { syntax = error; }
          if (!(syntax instanceof DOMException) || typeof syntax.stack !== 'string') throw Error('native factory');
        } finally {
          if(descriptor)Object.defineProperty(realm.Error,'captureStackTrace',descriptor);
          else delete realm.Error.captureStackTrace;
        }
      }
      return true;
    })()"#).unwrap(), "true");
}

#[test]
fn dom_exception_getters_read_registered_native_proxy_targets() {
    let mut vm = new_storage_page_task_executor_test_vm("https://native-error-receiver.test/");
    vm.eval("globalThis.errors = [new DOMException('message','AbortError'),new QuotaExceededError('full',{quota:12}),new RTCError({errorDetail:'dtls-failure'},'rtc')]").unwrap();
    let context_ptr = &vm.current_main_world().unwrap().context as *const _;
    vm.with_context_scope_by_ptr_and_checkpoint_for_test(context_ptr, |scope, _| {
        let global = scope.get_current_context().global(scope);
        let key = crate::util::v8str(scope, "errors");
        let errors =
            v8::Local::<v8::Array>::try_from(global.get(scope, key.into()).unwrap()).unwrap();
        let proxies = v8::Array::new(scope, 3);
        for index in 0..3 {
            let error =
                v8::Local::<v8::Object>::try_from(errors.get_index(scope, index).unwrap()).unwrap();
            let handler = crate::util::new_null_prototype_object(scope);
            let proxy = v8::Proxy::new(scope, error, handler).unwrap();
            moli_webapi_declare::register_web_api_proxy(scope, proxy).unwrap();
            assert!(crate::web_api_interfaces::DOMException::is_instance(
                scope,
                proxy.into()
            ));
            assert_eq!(proxies.set_index(scope, index, proxy.into()), Some(true));
        }
        let key = crate::util::v8str(scope, "nativeProxies");
        assert_eq!(
            global.create_data_property(scope, key.into(), proxies.into()),
            Some(true)
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(vm.eval(r#"(() => {
      for(let index=0;index<errors.length;index++) {
        const original=errors[index],proxy=nativeProxies[index];
        for(const name of ['name','message','code']) {
          const getter=Object.getOwnPropertyDescriptor(DOMException.prototype,name).get;
          if(getter.call(proxy)!==getter.call(original))throw Error('native target '+name);
          let traps=0,error;
          const author=new Proxy(proxy,{get(){traps++;throw 42;},getPrototypeOf(){traps++;throw 43;}});
          try{getter.call(author);}catch(caught){error=caught;}
          if(!(error instanceof TypeError)||traps)throw Error('author proxy');
        }
      }
      if(nativeProxies[1].quota!==12||nativeProxies[2].errorDetail!=='dtls-failure')throw Error('derived native target');
      return true;
    })()"#).unwrap(), "true");
}
