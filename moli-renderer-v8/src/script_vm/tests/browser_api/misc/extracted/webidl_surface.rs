use super::*;

mod policy_interface;

#[cfg(feature = "wpt-extensions")]
#[test]
fn wpt_webdriver_delete_all_cookies_is_declared_on_prototype() {
    let mut vm = new_storage_test_vm("https://wpt-webdriver-prototype.test/");
    vm.set_wpt_extensions_enabled(true)
        .expect("WPT WebDriver extension should install");

    let result = vm
        .eval(
            r#"
(() => {
  const descriptor = Object.getOwnPropertyDescriptor(WebDriver.prototype, "deleteAllCookies");
  const value = descriptor && descriptor.value;
  return [
    typeof WebDriver,
    Object.prototype.toString.call(webdriver),
    webdriver instanceof WebDriver,
    typeof webdriver.deleteAllCookies,
    typeof value,
    value && value.name,
    value && value.length,
    descriptor && descriptor.enumerable,
    descriptor && descriptor.configurable,
    descriptor && descriptor.writable,
    /\[native code\]/.test(String(value)),
    String(webdriver.deleteAllCookies())
  ].join("|");
})()
"#,
        )
        .expect("WPT WebDriver prototype method shape should evaluate");

    assert_eq!(
        result,
        "function|[object WebDriver]|true|function|function|deleteAllCookies|0|false|true|true|true|undefined"
    );
}

#[test]
fn navigator_prototype_declared_methods_keep_descriptors_and_behavior() {
    let mut vm = new_storage_test_vm("https://navigator-prototype-methods.test/");

    let result = vm
        .eval(
            r#"
            (() => {
              const proto = Navigator.prototype;
              const names = ["javaEnabled", "sendBeacon", "getBattery", "vibrate"];
              const fakeNavigator = Object.create(proto);
              const summarize = name => {
                const descriptor = Object.getOwnPropertyDescriptor(proto, name);
                return [
                  !!descriptor,
                  typeof descriptor?.value,
                  descriptor?.value?.name,
                  descriptor?.value?.length,
                  descriptor?.enumerable,
                  descriptor?.writable,
                  descriptor?.configurable
                ].join(":");
              };
              const typeErrorName = callback => {
                try {
                  callback();
                  return "ok";
                } catch (error) {
                  return error && error.name;
                }
              };
              const sendBeaconMissingArg = (() => {
                try {
                  navigator.sendBeacon();
                  return "ok";
                } catch (error) {
                  return error && error.name;
                }
              })();
              let iteratorReads = 0;
              const iterablePattern = {
                get [Symbol.iterator]() {
                  iteratorReads++;
                  return [1, 2, 3][Symbol.iterator];
                }
              };
              const vibrateMissingArg = typeErrorName(() => navigator.vibrate());
              const vibrateInvalidValues = [
                undefined,
                null,
                "one",
                new String("one"),
                NaN,
                {},
                iterablePattern
              ].map(value => typeErrorName(() => navigator.vibrate(value))).join(",");
              const batteryPromise = navigator.getBattery();
              const fakeBatteryPromise = proto.getBattery.call(fakeNavigator);
              globalThis.__navigatorPrototypeReceiverProbe = {
                fakeBatteryReject: "pending"
              };
              fakeBatteryPromise.then(
                () => {
                  globalThis.__navigatorPrototypeReceiverProbe.fakeBatteryReject = "resolved";
                },
                error => {
                  globalThis.__navigatorPrototypeReceiverProbe.fakeBatteryReject =
                    error && error.name;
                }
              );
              const cookieEnabledGetter =
                Object.getOwnPropertyDescriptor(proto, "cookieEnabled").get;
              return JSON.stringify({
                descriptors: names.map(summarize).join("|"),
                prototypeKeys: Object.keys(proto)
                  .filter(name => names.includes(name))
                  .join(","),
                navigatorOwnMethods: names
                  .map(name => Object.hasOwn(navigator, name))
                  .join(","),
                javaEnabledResult: navigator.javaEnabled(),
                sendBeaconMissingArg,
                vibrateMissingArg,
                vibrateInvalidValues,
                vibrateIteratorReads: iteratorReads,
                vibrateWithoutActivation: navigator.vibrate([1, 2, 3]),
                fakeJavaEnabled: typeErrorName(() => proto.javaEnabled.call(fakeNavigator)),
                fakeSendBeacon: typeErrorName(() => proto.sendBeacon.call(fakeNavigator, "/beacon")),
                fakeVibrate: typeErrorName(() => proto.vibrate.call(fakeNavigator, 1)),
                fakeCookieEnabled: typeErrorName(() => cookieEnabledGetter.call(fakeNavigator)),
                batteryPromiseTag: Object.prototype.toString.call(batteryPromise),
                batteryThenType: typeof batteryPromise.then,
                fakeBatteryPromiseTag: Object.prototype.toString.call(fakeBatteryPromise)
              });
            })()
            "#,
        )
        .expect("navigator prototype method probe should evaluate");

    assert_eq!(
        result,
        r#"{"descriptors":"true:function:javaEnabled:0:true:true:true|true:function:sendBeacon:1:true:true:true|true:function:getBattery:0:true:true:true|true:function:vibrate:1:true:true:true","prototypeKeys":"javaEnabled,sendBeacon,getBattery,vibrate","navigatorOwnMethods":"false,false,false,false","javaEnabledResult":false,"sendBeaconMissingArg":"TypeError","vibrateMissingArg":"TypeError","vibrateInvalidValues":"ok,ok,ok,ok,ok,ok,ok","vibrateIteratorReads":1,"vibrateWithoutActivation":false,"fakeJavaEnabled":"TypeError","fakeSendBeacon":"TypeError","fakeVibrate":"TypeError","fakeCookieEnabled":"TypeError","batteryPromiseTag":"[object Promise]","batteryThenType":"function","fakeBatteryPromiseTag":"[object Promise]"}"#
    );

    let activated_vibration = vm
        .evaluate_expression_payload_with_await("navigator.vibrate([1, 2, 3])", false, true)
        .expect("activated navigator.vibrate probe should complete");
    assert_eq!(activated_vibration["type"], "boolean");
    assert_eq!(activated_vibration["value"], true);

    let receiver_result = vm
        .eval("JSON.stringify(globalThis.__navigatorPrototypeReceiverProbe)")
        .expect("navigator prototype receiver promise should settle");
    assert_eq!(receiver_result, r#"{"fakeBatteryReject":"TypeError"}"#);
}

#[test]
fn screen_orientation_lock_converts_webidl_enum_before_device_rejection() {
    let mut vm = new_storage_test_vm("https://screen-orientation-lock.test/");

    let result = vm
        .evaluate_expression_payload_with_await(
            r#"
            (() => {
              const orientation = screen.orientation;
              const outcome = callback => {
                let promise;
                try {
                  promise = callback();
                } catch (error) {
                  return Promise.resolve(`throw:${error && error.name}`);
                }
                return Promise.resolve(promise).then(
                  () => "resolve",
                  error => `reject:${error && error.name}${
                    error && error.message === "sentinel" ? ":sentinel" : ""
                  }`
                );
              };
              let conversions = 0;
              const validObject = {
                toString() {
                  conversions++;
                  return "portrait-primary";
                }
              };
              return Promise.all([
                outcome(() => orientation.lock("invalid-orientation")),
                outcome(() => orientation.lock(null)),
                outcome(() => orientation.lock(undefined)),
                outcome(() => orientation.lock(123)),
                outcome(() => orientation.lock(window)),
                outcome(() => orientation.lock("")),
                outcome(() => orientation.lock(true)),
                outcome(() => orientation.lock(["portrait-primary", "landscape-primary"])),
                outcome(() => orientation.lock()),
                outcome(() => orientation.lock("portrait-primary")),
                outcome(() => orientation.lock({
                  toString() {
                    throw new RangeError("sentinel");
                  }
                })),
                outcome(() => orientation.lock(validObject))
              ]).then(results => JSON.stringify({ results, conversions }));
            })()
            "#,
            true,
            false,
        )
        .expect("screen orientation lock conversion probe should settle");

    assert_eq!(result["type"], "string");
    assert_eq!(
        result["value"],
        r#"{"results":["reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:TypeError","reject:NotSupportedError","reject:RangeError:sentinel","reject:NotSupportedError"],"conversions":1}"#
    );
}
