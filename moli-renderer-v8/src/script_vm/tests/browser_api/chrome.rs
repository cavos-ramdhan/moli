use super::*;

#[test]
fn chrome_app_install_state_is_async_and_validates_its_callback() {
    let mut vm = new_storage_test_vm("https://chrome-app.test/");

    assert_eq!(
        vm.eval(
            r#"
            globalThis.chromeInstallStateResult = "pending";
            globalThis.chromeInstallStateOrder = [];
            let synchronous = true;
            const returned = chrome.app.installState((state) => {
                globalThis.chromeInstallStateResult = `${state}:${synchronous}`;
                chromeInstallStateOrder.push("app");
            });
            Promise.resolve().then(() => chromeInstallStateOrder.push("promise"));
            synchronous = false;
            String(returned)
            "#,
        )
        .expect("schedule chrome.app.installState callback"),
        "undefined"
    );
    assert_eq!(
        vm.eval("JSON.stringify([chromeInstallStateResult, chromeInstallStateOrder])")
            .expect("inspect chrome.app.installState before its task"),
        r#"["pending",["promise"]]"#
    );
    assert!(matches!(
        vm.run_next_timeout_for_test()
            .expect("chrome.app.installState task should run"),
        crate::host::HostTimeoutRunResult::Consumed
    ));
    assert_eq!(
        vm.eval("JSON.stringify([chromeInstallStateResult, chromeInstallStateOrder])")
            .expect("read chrome.app.installState callback result"),
        r#"["not_installed:false",["promise","app"]]"#
    );
    assert_eq!(
        vm.eval(
            r#"
            JSON.stringify([
                chrome.app.installState() === undefined,
                (() => { try { chrome.app.getDetails(1); return false; } catch (error) { return error.message; } })(),
                (() => { try { chrome.app.installState(1); return false; } catch (error) { return error.message; } })(),
            ])
            "#,
        )
        .expect("validate chrome.app argument handling"),
        r#"[true,"Error in invocation of app.getDetails(): ","Error in invocation of app.installState(function callback): "]"#
    );
}
