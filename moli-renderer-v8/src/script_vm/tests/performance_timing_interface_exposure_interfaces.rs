#[test]
fn performance_timing_interface_exposure_interfaces_worker_exposure_follows_realm_and_security_rules()
 {
    use crate::context_bootstrap::exposed_interfaces::RealmKind;
    use std::pin::pin;
    crate::ensure_v8_for_test();
    for realm in [
        RealmKind::DedicatedWorker,
        RealmKind::SharedWorker,
        RealmKind::ServiceWorker,
    ] {
        let mut isolate = v8::Isolate::new(Default::default());
        let scope = pin!(v8::HandleScope::new(&mut isolate));
        let scope = &mut scope.init();
        for secure in [false, true] {
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            let global = context.global(scope);
            crate::context_bootstrap::install_worker_lazy_exposed_interfaces(
                scope, global, realm, secure,
            )
            .expect("worker interfaces");
            let name = "PerformanceServerTiming";
            let expected = true;
            let key = crate::util::v8str(scope, name);
            assert_eq!(
                global.has_own_property(scope, key.into()),
                Some(expected),
                "{realm:?}/{secure}/{name}"
            );
            if expected {
                assert!(
                    global.get(scope, key.into()).unwrap().is_function(),
                    "{name} materialization"
                );
            }
            for name in [
                "LargestContentfulPaint",
                "PerformanceEventTiming",
                "PerformancePaintTiming",
            ] {
                let key = crate::util::v8str(scope, name);
                assert_eq!(
                    global.has_own_property(scope, key.into()),
                    Some(false),
                    "{realm:?}/{name}"
                );
            }
        }
    }
}
