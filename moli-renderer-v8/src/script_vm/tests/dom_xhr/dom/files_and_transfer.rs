use super::*;

#[cfg(feature = "devtools")]
fn install_transfer_view_for_test(
    vm: &mut StandaloneScriptVmHarness,
    store: &crate::context_bootstrap::NativeDragDataStore,
    name: &str,
    mode: crate::context_bootstrap::DragDataStoreMode,
    drop_effect: &str,
) {
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _| {
        let view = crate::context_bootstrap::create_drag_data_transfer_view(
            scope,
            store,
            mode,
            drop_effect,
        )
        .unwrap();
        let global = scope.get_current_context().global(scope);
        let key = crate::util::v8_string(scope, name).unwrap();
        assert_eq!(
            global.create_data_property(scope, key.into(), view.into()),
            Some(true)
        );
        Ok(())
    })
    .unwrap();
}

#[cfg(feature = "devtools")]
fn finish_transfer_view_for_test(vm: &mut StandaloneScriptVmHarness, name: &str) -> String {
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _| {
        let global = scope.get_current_context().global(scope);
        let key = crate::util::v8_string(scope, name).unwrap();
        let view =
            v8::Local::<v8::Object>::try_from(global.get(scope, key.into()).unwrap()).unwrap();
        Ok(crate::context_bootstrap::finish_drag_data_transfer_view(
            scope, view,
        ))
    })
    .unwrap()
}

#[cfg(feature = "devtools")]
#[test]
fn native_drag_store_initialization_is_distinct_from_external_all_mask() {
    use crate::context_bootstrap::DragDataStoreMode;
    let mut vm = new_storage_test_vm("https://native-drag-store-initialization.test/");
    vm.eval("globalThis.DataTransfer = function() { throw Error('author constructor'); }")
        .unwrap();
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _| {
        let native_store = crate::context_bootstrap::create_native_drag_data_store(scope).unwrap();
        let external_store = crate::context_bootstrap::create_external_drag_data_store(
            scope,
            &crate::runtime::RendererDragData {
                items: Vec::new(),
                files: Vec::new(),
                directories: Vec::new(),
                drag_operations_mask: 19,
            },
        )
        .unwrap();
        let native = crate::context_bootstrap::create_drag_data_transfer_view(
            scope,
            &native_store,
            DragDataStoreMode::ReadWrite,
            "none",
        )
        .expect("native view must not call the author constructor");
        let external = crate::context_bootstrap::create_drag_data_transfer_view(
            scope,
            &external_store,
            DragDataStoreMode::Protected,
            "none",
        )
        .unwrap();
        let global = scope.get_current_context().global(scope);
        for (name, view) in [("nativeTransfer", native), ("externalTransfer", external)] {
            let key = crate::util::v8str(scope, name);
            assert_eq!(
                global.create_data_property(scope, key.into(), view.into()),
                Some(true)
            );
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(vm.eval("JSON.stringify([nativeTransfer.effectAllowed, nativeTransfer.dropEffect, externalTransfer.effectAllowed, externalTransfer.dropEffect])").unwrap(),
        r#"["uninitialized","none","all","none"]"#);
}

#[cfg(feature = "devtools")]
#[test]
fn native_drag_store_views_gate_access_without_reviving_retained_items() {
    use crate::context_bootstrap::DragDataStoreMode;
    let mut vm = new_storage_test_vm("https://native-drag-store-modes.test/");
    let store = vm
        .with_default_context_scope_and_checkpoint_for_test(|scope, _| {
            Ok(crate::context_bootstrap::create_native_drag_data_store(scope).unwrap())
        })
        .unwrap();
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "sourceTransfer",
        DragDataStoreMode::ReadWrite,
        "none",
    );
    vm.eval(r#"
        globalThis.assertTransfer = (condition, message) => {
          if (!condition) throw Error(message);
        };
        sourceTransfer.setData('text/plain', 'seed');
        globalThis.sourceString = sourceTransfer.items[0];
        globalThis.dragFile = new File(['payload'], 'drag.txt', {type:'text/plain'});
        globalThis.sourceFile = sourceTransfer.items.add(dragFile);
        globalThis.sourceFiles = sourceTransfer.files;
        sourceTransfer.effectAllowed = 'copyMove';
        assertTransfer(sourceTransfer.getData('text/plain') === 'seed', 'writable data');
        assertTransfer(sourceFile.getAsFile() === dragFile && sourceFiles[0] === dragFile, 'writable files');
        globalThis.tryForbiddenWrites = transfer => {
          transfer.setData('text/plain', 'changed');
          transfer.clearData();
          transfer.items.clear();
          assertTransfer(transfer.items.add('extra', 'text/html') === null, 'add outside writable');
          let name = '';
          try { transfer.items.remove(0); } catch (error) { name = error.name; }
          assertTransfer(name === 'InvalidStateError', 'remove outside writable');
          transfer.effectAllowed = 'none';
          assertTransfer(transfer.effectAllowed === 'copyMove', 'effectAllowed outside writable');
        };
    "#).unwrap();
    finish_transfer_view_for_test(&mut vm, "sourceTransfer");
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "protectedTransfer",
        DragDataStoreMode::Protected,
        "none",
    );
    vm.eval(r#"
        tryForbiddenWrites(protectedTransfer);
        globalThis.protectedString = protectedTransfer.items[0];
        globalThis.protectedFile = protectedTransfer.items[1];
        globalThis.protectedItems = protectedTransfer.items;
        globalThis.protectedFiles = protectedTransfer.files;
        globalThis.protectedTypes = protectedTransfer.types;
        assertTransfer(protectedTransfer !== sourceTransfer, 'distinct event view');
        assertTransfer(protectedTransfer.getData('text/plain') === '' && protectedFiles.length === 0, 'protected data');
        assertTransfer(protectedFile.getAsFile() === null && protectedFile.webkitGetAsEntry() === null, 'protected file item');
        assertTransfer(protectedItems.length === 2 && protectedString !== sourceString, 'fresh item wrappers');
        assertTransfer(protectedString.kind === 'string' && protectedString.type === 'text/plain', 'protected item metadata');
        assertTransfer(protectedTypes === protectedTransfer.types && protectedTypes.join() === 'text/plain,Files', 'protected cached types');
        assertTransfer(sourceTransfer.items.length === 0 && sourceFiles.length === 0 && sourceString.kind === '', 'source view remains disabled');
        protectedTransfer.dropEffect = 'move';
    "#).unwrap();
    assert_eq!(
        finish_transfer_view_for_test(&mut vm, "protectedTransfer"),
        "move"
    );
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "dropTransfer",
        DragDataStoreMode::ReadOnly,
        "move",
    );
    vm.eval(r#"
        tryForbiddenWrites(dropTransfer);
        globalThis.dropString = dropTransfer.items[0];
        globalThis.dropFile = dropTransfer.items[1];
        assertTransfer(dropTransfer.getData('text/plain') === 'seed', 'drop original string');
        assertTransfer(dropTransfer.files !== sourceFiles && dropTransfer.files !== protectedFiles, 'fresh file list');
        assertTransfer(dropTransfer.files.length === 1 && dropTransfer.files[0] === dragFile && dropFile.getAsFile() === dragFile, 'shared file data');
        assertTransfer(dropString !== sourceString && dropString !== protectedString, 'distinct readable item wrapper');
        assertTransfer(sourceString.kind === '' && protectedString.kind === '' && protectedFile.getAsFile() === null, 'old items never revive');
        assertTransfer(protectedItems.length === 0 && protectedFiles.length === 0, 'old live views remain empty');
        assertTransfer(dropTransfer.dropEffect === 'move', 'accepted operation is explicitly carried to drop');
    "#).unwrap();
    finish_transfer_view_for_test(&mut vm, "dropTransfer");
    vm.eval(r#"
        tryForbiddenWrites(dropTransfer);
        assertTransfer(dropTransfer.getData('text/plain') === '' && dropTransfer.items.length === 0 && dropTransfer.types.length === 0 && dropTransfer.files.length === 0, 'finished drop view is disabled');
        assertTransfer(dropString.kind === '' && dropString.type === '' && dropFile.getAsFile() === null, 'finished items are disabled');
        sourceTransfer.dropEffect = 'copy';
        assertTransfer(sourceTransfer.dropEffect === 'copy', 'dropEffect remains settable after disabling');
    "#).unwrap();
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "nextTransfer",
        DragDataStoreMode::ReadOnly,
        "none",
    );
    assert_eq!(vm.eval("JSON.stringify([sourceTransfer.items.length, protectedTransfer.items.length, dropTransfer.items.length, nextTransfer.getData('text/plain')])").unwrap(), r#"[0,0,0,"seed"]"#);
    finish_transfer_view_for_test(&mut vm, "nextTransfer");
}

#[cfg(feature = "devtools")]
#[test]
fn native_drag_payload_replacement_preserves_store_and_isolates_event_views() {
    use crate::context_bootstrap::DragDataStoreMode;
    use crate::runtime::{
        RendererDragData, RendererDragDataItem, RendererDraggedDirectory, RendererDraggedFile,
    };
    let mut vm = new_storage_test_vm("https://native-drag-payload-replacement.test/");
    let store = vm
        .with_default_context_scope_and_checkpoint_for_test(|scope, _| {
            Ok(crate::context_bootstrap::create_native_drag_data_store(scope).unwrap())
        })
        .unwrap();
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "previousTransfer",
        DragDataStoreMode::ReadWrite,
        "none",
    );
    vm.eval(r#"
        previousTransfer.setData('text/plain', 'original');
        globalThis.previousString = previousTransfer.items[0];
        globalThis.previousFile = previousTransfer.items.add(new File(['old'], 'old.txt'));
        globalThis.previousItems = previousTransfer.items;
        globalThis.previousFiles = previousTransfer.files;
        previousTransfer.clearData = previousTransfer.setData = () => { throw Error('author method'); };
        previousTransfer.items.clear = previousTransfer.items.add = () => { throw Error('author item method'); };
    "#).unwrap();
    finish_transfer_view_for_test(&mut vm, "previousTransfer");
    let incoming = RendererDragData {
        items: vec![RendererDragDataItem {
            mime_type: "TEXT".to_owned(),
            data: "client".to_owned(),
            title: None,
            base_url: None,
        }],
        files: vec![RendererDraggedFile {
            bytes: b"new".to_vec(),
            mime_type: "text/plain".to_owned(),
            name: "client.txt".to_owned(),
            last_modified: 9.0,
        }],
        directories: vec![RendererDraggedDirectory {
            name: "client-directory".to_owned(),
            files: Vec::new(),
            directories: Vec::new(),
        }],
        drag_operations_mask: 17,
    };
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _| {
        crate::context_bootstrap::replace_drag_data_store_contents(scope, &store, &incoming)
            .unwrap();
        Ok(())
    })
    .unwrap();
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "overTransfer",
        DragDataStoreMode::Protected,
        "none",
    );
    assert_eq!(vm.eval("JSON.stringify([overTransfer === previousTransfer, overTransfer.items === previousItems, overTransfer.files === previousFiles, overTransfer.getData('text/plain'), overTransfer.items.length, overTransfer.files.length, previousString.kind, previousFile.kind, overTransfer.effectAllowed, overTransfer.dropEffect])").unwrap(),
        r#"[false,false,false,"",3,0,"","","copyMove","none"]"#);
    finish_transfer_view_for_test(&mut vm, "overTransfer");
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "dropTransfer",
        DragDataStoreMode::ReadOnly,
        "move",
    );
    assert_eq!(vm.eval("JSON.stringify([dropTransfer.getData('text/plain'), dropTransfer.types.join(','), dropTransfer.files.length, dropTransfer.files[0].name, dropTransfer.items[1].getAsFile() === dropTransfer.files[0], dropTransfer.items[2].webkitGetAsEntry().name, previousString.kind, previousFile.getAsFile(), overTransfer.items.length])").unwrap(),
        r#"["client","text/plain,Files",1,"client.txt",true,"client-directory","",null,0]"#);
    finish_transfer_view_for_test(&mut vm, "dropTransfer");
    let empty = RendererDragData {
        items: Vec::new(),
        files: Vec::new(),
        directories: Vec::new(),
        drag_operations_mask: 2,
    };
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _| {
        crate::context_bootstrap::replace_drag_data_store_contents(scope, &store, &empty).unwrap();
        Ok(())
    })
    .unwrap();
    install_transfer_view_for_test(
        &mut vm,
        &store,
        "emptyTransfer",
        DragDataStoreMode::ReadOnly,
        "none",
    );
    assert_eq!(vm.eval("JSON.stringify([emptyTransfer.items.length, emptyTransfer.types.length, emptyTransfer.files.length, emptyTransfer.getData('text/plain'), emptyTransfer.effectAllowed, dropTransfer.items.length, previousItems.length, previousFiles.length])").unwrap(),
        r#"[0,0,0,"","link",0,0,0]"#);
    finish_transfer_view_for_test(&mut vm, "emptyTransfer");
}

#[cfg(feature = "devtools")]
#[test]
fn drop_default_actions_do_not_expose_private_views_to_author_readers() {
    use crate::runtime::{RendererDragData, RendererDragDataItem, RendererDraggedFile};

    for markup in [
        "<input id=target>",
        "<textarea id=target></textarea>",
        "<div id=target contenteditable=true></div>",
        "<input id=target type=file>",
    ] {
        let is_file = markup.contains("type=file");
        let mut vm = new_rendered_test_vm(
            "https://drop-native-readers.test/",
            &format!(
                "<html><head><style>body{{margin:0}}#target{{position:absolute;left:0;top:0;width:200px;height:80px}}</style></head><body>{markup}</body></html>"
            ),
        );
        vm.eval(r#"
            window.__readerCalls = [];
            window.__leakedView = null;
            window.__dropView = null;
            window.__dropData = '';
            window.__dropFiles = 0;
            window.__beforeInputs = [];
            window.__inputs = [];
            window.__editingViews = [];
            const originalGetData = DataTransfer.prototype.getData;
            const originalFiles = Object.getOwnPropertyDescriptor(DataTransfer.prototype, 'files').get;
            DataTransfer.prototype.getData = function(format) {
              __readerCalls.push('getData');
              __leakedView = this;
              return originalGetData.call(this, format);
            };
            Object.defineProperty(FileList.prototype, '0', {
              configurable: true,
              set(file) {
                __readerCalls.push('FileList[0]');
                __leakedView = this;
              }
            });
            for (const name of ['files', 'dropEffect', 'effectAllowed']) {
              const descriptor = Object.getOwnPropertyDescriptor(DataTransfer.prototype, name);
              Object.defineProperty(DataTransfer.prototype, name, {
                ...descriptor,
                get() {
                  __readerCalls.push(name);
                  __leakedView = this;
                  return descriptor.get.call(this);
                }
              });
            }
            const target = document.getElementById('target');
            target.addEventListener('drop', event => {
              __dropView = event.dataTransfer;
              __dropData = originalGetData.call(__dropView, 'text/plain');
              __dropFiles = originalFiles.call(__dropView).length;
            });
            const closedDrop = () => originalGetData.call(__dropView, 'text/plain') === ''
              && originalFiles.call(__dropView).length === 0 && __leakedView === null;
            target.addEventListener('beforeinput', event => {
              __beforeInputs.push(closedDrop());
              if (event.dataTransfer) __editingViews.push(event.dataTransfer);
            });
            target.addEventListener('input', event => {
              __inputs.push(closedDrop());
              if (event.dataTransfer) __editingViews.push(event.dataTransfer);
            });
        "#).unwrap();
        let data = RendererDragData {
            items: if is_file {
                Vec::new()
            } else {
                vec![RendererDragDataItem {
                    mime_type: "text/plain".to_owned(),
                    data: "payload".to_owned(),
                    title: None,
                    base_url: None,
                }]
            },
            files: if is_file {
                vec![RendererDraggedFile {
                    bytes: b"file payload".to_vec(),
                    mime_type: "text/plain".to_owned(),
                    name: "probe.txt".to_owned(),
                    last_modified: 7.0,
                }]
            } else {
                Vec::new()
            },
            directories: Vec::new(),
            drag_operations_mask: 1,
        };
        for event in ["dragenter", "dragover", "drop"] {
            vm.dispatch_drag_event_at_point(20.0, 20.0, event, data.clone(), 0)
                .unwrap();
        }
        let observed: serde_json::Value = serde_json::from_str(&vm.eval(r#"(() => {
            const target = document.getElementById('target');
            const isFile = target.type === 'file';
            return JSON.stringify({
              readerCalls: __readerCalls,
              leaked: __leakedView !== null,
              dropData: __dropData,
              dropFiles: __dropFiles,
              beforeInputs: __beforeInputs,
              inputs: __inputs,
              editingTransfers: __editingViews.map(transfer => ({
                text: originalGetData.call(transfer, 'text/plain'),
                sameAsDrop: transfer === __dropView,
              })),
              sharedEditingTransfer: __editingViews.length === 2 && __editingViews[0] === __editingViews[1],
              value: isFile ? target.files[0]?.name : ('value' in target ? target.value : target.textContent),
            });
        })()"#).unwrap()).unwrap();
        assert_eq!(
            observed["readerCalls"],
            serde_json::json!([]),
            "{markup}: native readers"
        );
        assert_eq!(
            observed["leaked"], false,
            "{markup}: private view must stay private"
        );
        assert_eq!(observed["dropData"], if is_file { "" } else { "payload" });
        assert_eq!(observed["dropFiles"], usize::from(is_file));
        let rich = markup.contains("contenteditable");
        assert_eq!(
            observed["editingTransfers"],
            if rich {
                serde_json::json!([
                    {"text": "payload", "sameAsDrop": false},
                    {"text": "payload", "sameAsDrop": false},
                ])
            } else {
                serde_json::json!([])
            },
            "{markup}: public editing snapshot remains readable independently"
        );
        assert_eq!(observed["sharedEditingTransfer"], rich);
        assert_eq!(
            observed["value"],
            if is_file { "probe.txt" } else { "payload" }
        );
        let before = observed["beforeInputs"].as_array().unwrap();
        assert_eq!(
            before.is_empty(),
            is_file,
            "{markup}: beforeinput should run only for text editing"
        );
        assert!(
            before.iter().all(|value| value.as_bool() == Some(true)),
            "{markup}: closed drop at beforeinput"
        );
        let inputs = observed["inputs"].as_array().unwrap();
        assert!(
            !inputs.is_empty() && inputs.iter().all(|value| value.as_bool() == Some(true)),
            "{markup}: closed drop at input"
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn input_file_list_cache_refreshes_after_external_file_selection_replacement() {
    let mut vm = new_storage_test_vm("https://input-files-external-replace.test/");

    let initial = vm
        .eval(
            r#"
(() => {
  const host = document.body || document.documentElement || document;
  const input = document.createElement('input');
  input.id = 'upload';
  input.type = 'file';
  host.appendChild(input);
  globalThis.__emptyFiles = input.files;
  return [input.files.length, input.files === globalThis.__emptyFiles].join('|');
})()
"#,
        )
        .expect("initial file input cache probe should run");
    assert_eq!(initial, "0|true");

    let upload = vm
        .document_runtime
        .get_element_by_id("upload")
        .expect("upload input should exist");
    assert!(
        vm.set_file_input_files(
            upload,
            vec![crate::dom::native::SelectedFile {
                relative_path: String::new(),
                data: b"alpha".to_vec().into(),
                mime_type: "text/plain".to_owned(),
                name: "first.txt".to_owned(),
                last_modified: 1.0,
            }],
            false,
        )
        .expect("first external file selection should run")
    );
    let first = vm
        .eval(
            r#"
(() => {
  const input = document.getElementById('upload');
  globalThis.__firstFiles = input.files;
  return [
    input.files.length,
    input.files[0].name,
    input.files === globalThis.__emptyFiles,
    input.files === globalThis.__firstFiles
  ].join('|');
})()
"#,
        )
        .expect("first file input cache probe should run");
    assert_eq!(first, "1|first.txt|false|true");

    assert!(
        vm.set_file_input_files(
            upload,
            vec![crate::dom::native::SelectedFile {
                relative_path: String::new(),
                data: b"bravo".to_vec().into(),
                mime_type: "text/plain".to_owned(),
                name: "second.txt".to_owned(),
                last_modified: 2.0,
            }],
            false,
        )
        .expect("second external file selection should run")
    );
    let second = vm
        .eval(
            r#"
(() => {
  const input = document.getElementById('upload');
  const files = input.files;
  return [
    globalThis.__firstFiles[0].name,
    files.length,
    files[0].name,
    files === globalThis.__firstFiles,
    input.files === files
  ].join('|');
})()
"#,
        )
        .expect("second file input cache probe should run");
    assert_eq!(second, "first.txt|1|second.txt|false|true");
}

#[cfg(feature = "devtools")]
#[test]
fn data_transfer_directory_entries_use_private_slots_for_reflection_and_spoofing() {
    use crate::runtime::{RendererDragData, RendererDraggedDirectory, RendererDraggedFile};

    let mut vm = new_rendered_test_vm(
        "https://data-transfer-directory-slots.test/",
        r#"<html><body><div id="drop" style="width: 100px; height: 100px">drop</div></body></html>"#,
    );

    vm.eval(
        r#"
(() => {
  const target = document.getElementById('drop');
  target.addEventListener('dragover', event => event.preventDefault());
  const internalNames = object => Object.getOwnPropertyNames(object)
    .filter(name => name.startsWith('__lmDataTransfer') || name.startsWith('__lmFileSystem'))
    .sort();
  window.__directoryDropReport = 'missing';
  target.addEventListener('drop', event => {
    const item = event.dataTransfer.items[0];
    const types = event.dataTransfer.types;
    const entry = item.webkitGetAsEntry();
    const reader = entry.createReader();

    const ownNamesBefore = {
      dataTransfer: internalNames(event.dataTransfer),
      itemList: internalNames(event.dataTransfer.items),
      item: internalNames(item),
      entry: internalNames(entry),
      reader: internalNames(reader)
    };

    event.dataTransfer.__lmDataTransferItems = null;
    event.dataTransfer.__lmDataTransferTypes = ['own/type'];
    event.dataTransfer.items.__lmDataTransferItemArray = [];
    item.__lmDataTransferItemKind = 'string';
    item.__lmDataTransferItemType = 'own/type';
    entry.__lmFileSystemEntryName = 'own';
    entry.__lmFileSystemEntryFullPath = '/own';
    entry.__lmFileSystemEntryIsDirectory = false;
    entry.__lmFileSystemEntryIsFile = true;
    entry.__lmFileSystemDirectoryEntryEntries = [];
    reader.__lmFileSystemDirectoryReaderEntries = [];
    reader.__lmFileSystemDirectoryReaderOffset = 0;

    const reader2 = entry.createReader();

    window.__directoryDropReport = JSON.stringify({
      ownNamesBefore,
      transfer: [
        types.join(','),
        types === event.dataTransfer.types,
        Object.isFrozen(types),
        event.dataTransfer.items.length,
        item.kind,
        item.type,
        entry.name,
        entry.fullPath,
        entry.isDirectory,
        entry.isFile
      ].join('|'),
      freshReaderOwnNames: internalNames(reader2)
    });
  });
})()
"#,
    )
    .expect("directory drop listener setup should evaluate");

    let drag_data = RendererDragData {
        items: Vec::new(),
        files: Vec::new(),
        directories: vec![RendererDraggedDirectory {
            name: "docs".to_owned(),
            files: vec![RendererDraggedFile {
                bytes: b"hello".to_vec(),
                mime_type: "text/plain".to_owned(),
                name: "child.txt".to_owned(),
                last_modified: 7.0,
            }],
            directories: vec![RendererDraggedDirectory {
                name: "nested".to_owned(),
                files: Vec::new(),
                directories: Vec::new(),
            }],
        }],
        drag_operations_mask: 1,
    };
    for event_name in ["dragenter", "dragover"] {
        vm.dispatch_drag_event_at_point(10.0, 10.0, event_name, drag_data.clone(), 0)
            .expect("directory drag target should accept the drag");
    }
    vm.dispatch_drag_event_at_point(10.0, 10.0, "drop", drag_data, 0)
        .expect("directory drop should dispatch");

    let result = vm
        .eval("window.__directoryDropReport")
        .expect("directory drop report should be readable");

    assert_eq!(
        result,
        r#"{"ownNamesBefore":{"dataTransfer":[],"itemList":[],"item":[],"entry":[],"reader":[]},"transfer":"Files|true|true|1|file||docs|/docs|true|false","freshReaderOwnNames":[]}"#
    );
}

#[test]
fn readonly_input_data_transfer_retains_native_items_after_source_changes() {
    let mut vm = new_storage_test_vm("https://input-transfer-snapshot.test/");
    vm.eval(
        r#"
        globalThis.sourceTransfer = new DataTransfer();
        sourceTransfer.setData('text/plain', 'alpha');
        globalThis.sourceItems = sourceTransfer.items;
        globalThis.sourceFile = new File(['payload'], 'a.txt', {type: 'text/plain'});
        sourceItems.add(sourceFile);
        for (const key of ['getData', 'items', 'types', 'files', 'effectAllowed']) {
            Object.defineProperty(sourceTransfer, key, {get() { throw new Error('page getter'); }});
        }
    "#,
    )
    .expect("source DataTransfer fixture");
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _host_ptr| {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "sourceTransfer").unwrap();
        let source = global.get(scope, key.into()).unwrap();
        let source = v8::Local::<v8::Object>::try_from(source).unwrap();
        let snapshot = crate::context_bootstrap::readonly_data_transfer_for_input(scope, source)
            .expect("copy native DataTransfer state without page getters");
        let key = v8::String::new(scope, "snapshotTransfer").unwrap();
        assert_eq!(global.set(scope, key.into(), snapshot.into()), Some(true));
        Ok(())
    })
    .expect("input transfer snapshot");
    assert_eq!(
        vm.eval(
            r#"(() => {
        sourceItems.clear();
        sourceTransfer.setData('text/plain', 'beta');
        const retainedFile = snapshotTransfer.items[1].getAsFile();
        snapshotTransfer.items.clear();
        snapshotTransfer.setData('text/plain', 'changed');
        return [snapshotTransfer instanceof DataTransfer,
            snapshotTransfer.getData('text/plain'), snapshotTransfer.types.join(','),
            snapshotTransfer.items.length, snapshotTransfer.files.length,
            retainedFile === sourceFile, snapshotTransfer.files[0] === sourceFile,
            retainedFile.size, retainedFile.name].join('|');
    })()"#
        )
        .expect("read-only retained payload"),
        "true|alpha|text/plain,Files|2|1|true|true|7|a.txt"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn mouse_dragstart_bubbles_to_window_once() {
    let mut vm = new_rendered_test_vm(
        "https://dragstart-bubbles-once.test/",
        r#"<html><body><div id="drag" draggable="true">drag</div></body></html>"#,
    );
    vm.eval(
        r#"
(() => {
  window.__dragStarts = 0;
  window.__dragStartLog = [];
  window.addEventListener('dragstart', event => {
    window.__dragStarts += 1;
    window.__dragStartLog.push([
      event.type,
      event.currentTarget === window,
      !!event.dataTransfer
    ].join(':'));
  });
})()
"#,
    )
    .expect("dragstart listener setup should evaluate");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(20.0, 20.0, "mousedown", 0, None, 0.0, 0.0)
        .expect("mousedown should dispatch");
    vm.dispatch_mouse_event_at_point(30.0, 20.0, "mousemove", 0, Some(1), 0.0, 0.0)
        .expect("mousemove should start drag");

    let result = vm
        .eval(
            r#"
(() => [window.__dragStarts, window.__dragStartLog.join('|')].join('|'))()
"#,
        )
        .expect("dragstart log should evaluate");
    assert_eq!(result, "1|dragstart:true:true");
}
