use super::*;

#[test]
fn media_player_initialization_can_register_controls_and_connect_gain_nodes() {
    let mut vm = new_storage_html_test_vm("http://media-player.test/");
    assert_eq!(
        vm.eval(include_str!("media_player_init.js"))
            .expect("media-player initialization should complete"),
        "ok"
    );
}

#[test]
fn media_element_source_ownership_is_shared_between_wrapper_worlds() {
    let mut vm = new_storage_html_test_vm("https://source-worlds.test/");
    vm.eval(r#"
      const audio = document.createElement('audio'); audio.id = 'main-source'; audio.mainOnly = true;
      document.body.append(audio); globalThis.mainSource = new AudioContext().createMediaElementSource(audio);
    "#).unwrap();
    let isolated = vm
        .create_isolated_world("media-source-owner", false)
        .unwrap();
    assert_eq!(
        vm.eval_in_isolated_context(
            isolated,
            r#"(() => {
      const audio = document.querySelector('#main-source');
      if (audio.mainOnly !== undefined) throw Error('wrappers must be isolated');
      try { new AudioContext().createMediaElementSource(audio); } catch(e) { return e.name; }
      return 'allowed';
    })()"#
        )
        .unwrap(),
        "InvalidStateError"
    );
    vm.eval_in_isolated_context(isolated, r#"
      const video = document.createElement('video'); video.id = 'isolated-source';
      document.body.append(video); globalThis.isolatedSource = new AudioContext().createMediaElementSource(video);
    "#).unwrap();
    assert_eq!(vm.eval(r#"(() => {
      try { new AudioContext().createMediaElementSource(document.querySelector('#isolated-source')); }
      catch(e) { return e.name; }
      return 'allowed';
    })()"#).unwrap(), "InvalidStateError");
    vm.destroy_isolated_world_context(isolated);
}

#[test]
fn media_session_playback_state_is_shared_between_wrapper_worlds() {
    let mut vm = new_storage_html_test_vm("https://media-session-worlds.test/");
    vm.eval(
        "navigator.mediaSession.marker = 'main'; navigator.mediaSession.playbackState = 'playing'",
    )
    .unwrap();
    let isolated = vm
        .create_isolated_world("media-session-state", false)
        .unwrap();
    assert_eq!(vm.eval_in_isolated_context(isolated,
      "JSON.stringify([navigator.mediaSession.playbackState,navigator.mediaSession.marker===undefined,navigator.mediaSession instanceof MediaSession])").unwrap(),
      "[\"playing\",true,true]");
    vm.eval_in_isolated_context(isolated, "navigator.mediaSession.playbackState = 'paused'")
        .unwrap();
    assert_eq!(
        vm.eval("navigator.mediaSession.playbackState").unwrap(),
        "paused"
    );
    vm.destroy_isolated_world_context(isolated);
    assert_eq!(
        vm.eval("navigator.mediaSession.playbackState").unwrap(),
        "paused"
    );
}

#[test]
fn media_session_releases_isolated_worlds_and_unregistered_handlers() {
    for register_handler in [false, true] {
        let mut vm = new_storage_html_test_vm("https://media-session-gc.test/");
        let isolated = vm.create_isolated_world("media-session-gc", false).unwrap();
        vm.eval_in_isolated_context(
            isolated,
            if register_handler {
                "navigator.mediaSession.setActionHandler('play', () => {}); 'registered'"
            } else {
                "navigator.mediaSession.playbackState"
            },
        )
        .unwrap();
        let context = vm
            .renderer_document_isolate
            .with_renderer_document_isolate_mut(|isolate| {
                let scope = std::pin::pin!(v8::HandleScope::new(isolate));
                let scope = &mut scope.init();
                let context = v8::Local::new(
                    scope,
                    &vm.page_isolated_world_contexts
                        .context(isolated)
                        .unwrap()
                        .context,
                );
                v8::Weak::new(scope, context)
            });
        vm.destroy_isolated_world_context(isolated);
        for _ in 0..2 {
            vm.renderer_document_isolate
                .with_renderer_document_isolate_mut(|isolate| isolate.low_memory_notification());
        }
        assert_eq!(
            !context.is_empty(),
            register_handler,
            "only an explicitly registered callback should retain its realm"
        );
        if register_handler {
            vm.eval("navigator.mediaSession.setActionHandler('play', null)")
                .unwrap();
            for _ in 0..2 {
                vm.renderer_document_isolate
                    .with_renderer_document_isolate_mut(|isolate| {
                        isolate.low_memory_notification()
                    });
            }
            assert!(
                context.is_empty(),
                "unregistering from another world must release the callback's realm"
            );
        }
    }
}

#[cfg(feature = "devtools")]
#[tokio::test(flavor = "current_thread")]
async fn media_session_state_belongs_to_each_window_and_resets_on_navigation() {
    let mut vm = new_storage_html_test_vm("https://media-session-navigation.test/");
    vm.eval("navigator.mediaSession.playbackState = 'playing'")
        .unwrap();
    let isolated = crate::script_vm::tests::window_node_worlds::child_node_world(
        &mut vm,
        "media-session-child",
    )
    .await;
    assert_eq!(
        vm.eval_in_isolated_context(isolated, "navigator.mediaSession.playbackState")
            .unwrap(),
        "none"
    );
    vm.eval_in_isolated_context(isolated, "navigator.mediaSession.playbackState = 'paused'")
        .unwrap();
    assert_eq!(
        vm.eval("JSON.stringify([navigator.mediaSession.playbackState,frame.contentWindow.navigator.mediaSession.playbackState])")
            .unwrap(),
        "[\"playing\",\"paused\"]"
    );
    vm.eval("globalThis.oldSession=frame.contentWindow.navigator.mediaSession; frame.srcdoc='<!doctype html><body>next</body>'")
        .unwrap();
    run_child_navigation_commit_and_host_load_for_test(&mut vm, "MediaSession navigation").await;
    assert_eq!(
        vm.eval("JSON.stringify([navigator.mediaSession.playbackState,frame.contentWindow.navigator.mediaSession.playbackState,oldSession.playbackState,oldSession===frame.contentWindow.navigator.mediaSession])")
            .unwrap(),
        "[\"playing\",\"none\",\"paused\",false]"
    );
}
