use super::*;

#[test]
fn pointer_event_interface_sequences_preserve_backing_checks_and_getter_order() {
    let mut vm = new_parsed_test_vm(
        "https://pointer-sequence-conversion.test/",
        "<!doctype html><body><iframe id=child></iframe></body>",
    );
    let result = vm.eval_json(r#"
        (() => {
          const assert = (ok, message) => { if (!ok) throw new Error(message); };
          const child = document.getElementById('child').contentWindow;
          const foreign = new child.PointerEvent('pointermove');
          Object.setPrototypeOf(foreign, null);
          const order = [];
          const event = new PointerEvent('pointermove', {
            get pointerType() {order.push('pointerType'); return 'mouse';},
            get coalescedEvents() {order.push('coalesced'); return new Set([foreign]);},
            get predictedEvents() {order.push('predicted'); return [foreign];},
            get bubbles() {order.push('bubbles'); return false;},
            get view() {order.push('view'); return null;}
          });
          assert(event.getCoalescedEvents()[0] === foreign && event.getPredictedEvents()[0] === foreign, 'cross realm backing identity');
          assert(order.join() === 'bubbles,view,coalesced,pointerType,predicted',
            'inherited UI members precede lexical pointer members: ' + order);
          let reads = 0, closes = 0;
          let error;
          try {
            new child.PointerEvent('pointermove', {
              coalescedEvents: {[Symbol.iterator]() {return {
                next() {reads++; return {done: false, value: new Event('invalid')};},
                return() {closes++; return {done: true};}
              };}},
              get predictedEvents() {reads++; throw 'late predicted';},
              get view() {reads++; throw 'late view';}
            });
          } catch (caught) {error = caught;}
          assert(error === 'late view' && reads === 1 && closes === 0,
            'ancestor conversion failure must precede the pointer sequence');
          reads = 0;
          const conversionOrder = [];
          try {
            new child.PointerEvent('pointermove', {
              get view() {conversionOrder.push('view'); return null;},
              coalescedEvents: {[Symbol.iterator]() {return {
                next() {reads++; conversionOrder.push('next'); return {done:false,value:new Event('invalid')};},
                return() {closes++; return {done:true};}
              };}},
              get predictedEvents() {reads++; throw 'late predicted';}
            });
          } catch (caught) {error=caught;}
          assert(error instanceof child.TypeError && reads === 1 && closes === 0 &&
            conversionOrder.join() === 'view,next', 'backing rejection must stop before later pointer fields');
          return 'ok';
        })()
    "#).unwrap();
    assert_eq!(result, "ok");
    vm.close().unwrap();
}

#[test]
fn event_listener_exceptions_report_window_error_and_continue_dispatch() {
    let mut vm = new_storage_test_vm("https://event-listener-error-report.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const target = document.createElement("div");
              const thrown = { name: "test" };
              const calls = [];
              const errors = [];
              window.onerror = function(message, source, line, column, error) {
                errors.push({
                  messageType: typeof message,
                  exact: error === thrown,
                  sourceType: typeof source,
                  lineType: typeof line,
                  columnType: typeof column
                });
                return true;
              };

              target.addEventListener("foo", {
                get handleEvent() {
                  calls.push("get");
                  throw thrown;
                }
              });
              target.addEventListener("foo", () => calls.push("after"));

              const returned = target.dispatchEvent(new Event("foo"));
              return JSON.stringify({ returned, calls, errors });
            })()
            "#,
        )
        .expect("event listener exception report probe should evaluate");

    assert_eq!(
        result,
        r#"{"returned":true,"calls":["get","after"],"errors":[{"messageType":"string","exact":true,"sourceType":"string","lineType":"number","columnType":"number"}]}"#
    );
    vm.close().unwrap();
}

#[test]
fn synthetic_error_event_uses_normal_window_event_handler_arguments() {
    let mut vm = new_storage_test_vm("https://synthetic-window-error-event.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              const observations = {};
              document.body.onerror = (...args) => {
                observations.argumentCount = args.length;
                observations.receivedEvent = args[0] === event;
                return true;
              };
              const event = new Event("error", { bubbles: true, cancelable: true });
              document.body.dispatchEvent(event);
              observations.defaultPrevented = event.defaultPrevented;

              const errorEventObservations = {};
              document.body.onerror = (...args) => {
                errorEventObservations.argumentCount = args.length;
                errorEventObservations.message = args[0];
                errorEventObservations.source = args[1];
                errorEventObservations.errorMatches = args[4] === errorEvent.error;
                return true;
              };
              const errorEvent = new ErrorEvent("error", {
                cancelable: true,
                message: "boom",
                filename: "probe.js"
              });
              window.dispatchEvent(errorEvent);
              errorEventObservations.defaultPrevented = errorEvent.defaultPrevented;
              observations.errorEvent = errorEventObservations;
              return JSON.stringify(observations);
            })()
            "#,
        )
        .expect("synthetic error event handler probe should evaluate");

    assert_eq!(
        result,
        r#"{"argumentCount":1,"receivedEvent":true,"defaultPrevented":false,"errorEvent":{"argumentCount":5,"message":"boom","source":"probe.js","errorMatches":true,"defaultPrevented":true}}"#
    );
    vm.close().unwrap();
}

#[test]
fn cross_realm_event_listener_object_errors_report_to_listener_window() {
    let mut vm = new_storage_test_vm("https://event-listener-cross-realm.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              frame.name = "eventListenerGlobalObject";
              (document.body || document.documentElement || document).appendChild(frame);
              const child = eventListenerGlobalObject;
              const target = new EventTarget();
              const missingHandleEvent = new child.Object();
              const events = [];

              child.addEventListener("error", event => {
                events.push({
                  targetIsChild: event.target === child,
                  errorIsChildTypeError: event.error &&
                    event.error.constructor === child.TypeError
                });
                event.preventDefault();
              });

              target.addEventListener("boom", missingHandleEvent);
              target.dispatchEvent(new Event("boom"));

              return JSON.stringify(events);
            })()
            "#,
        )
        .expect("cross-realm EventListener object error probe should evaluate");

    assert_eq!(
        result,
        r#"[{"targetIsChild":true,"errorIsChildTypeError":true}]"#
    );
    vm.close().unwrap();
}

#[test]
fn cross_realm_event_listener_error_cases_report_to_listener_window() {
    let mut vm = new_storage_test_vm("https://event-listener-cross-realm-cases.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              frame.name = "eventListenerGlobalObject";
              (document.body || document.documentElement || document).appendChild(frame);
              const child = eventListenerGlobalObject;
              const target = new EventTarget();
              const results = [];

              function record(name, expectedConstructor, listener) {
                function onerror(event) {
                  results.push([
                    name,
                    event.target === child,
                    !!event.error && event.error.constructor === expectedConstructor
                  ]);
                  event.preventDefault();
                }
                child.addEventListener("error", onerror);
                target.addEventListener(name, listener);
                target.dispatchEvent(new Event(name));
                child.removeEventListener("error", onerror);
              }

              record("missing", child.TypeError, new child.Object());

              const nonCallable = new child.Object();
              nonCallable.handleEvent = null;
              record("non-callable", child.TypeError, nonCallable);

              const revokedHandle = new child.Object();
              const handleProxy = child.Proxy.revocable(function() {}, {});
              revokedHandle.handleEvent = handleProxy.proxy;
              handleProxy.revoke();
              record("revoked-handle", child.TypeError, revokedHandle);

              const objectProxy = child.Proxy.revocable({}, {});
              objectProxy.revoke();
              record("revoked-object", child.TypeError, objectProxy.proxy);

              const functionProxy = child.Proxy.revocable(function() {}, {});
              functionProxy.revoke();
              record("revoked-function", child.TypeError, functionProxy.proxy);

              return JSON.stringify(results);
            })()
            "#,
        )
        .expect("cross-realm EventListener error matrix should evaluate");

    assert_eq!(
        result,
        r#"[["missing",true,true],["non-callable",true,true],["revoked-handle",true,true],["revoked-object",true,true],["revoked-function",true,true]]"#
    );
    vm.close().unwrap();
}

#[test]
fn child_window_listener_markers_avoid_public_getters_and_preserve_error_surface() {
    let mut vm = new_storage_test_vm("https://event-listener-child-marker.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              frame.name = "childMarkerWindow";
              (document.body || document.documentElement || document).appendChild(frame);
              const child = childMarkerWindow;
              const target = new EventTarget();
              const errors = [];
              const registration = [];

              const getterListener = {};
              Object.defineProperty(getterListener, "__moliCallbackErrorWindowHandle", {
                get() {
                  throw new Error("marker getter should not run");
                }
              });
              try {
                target.addEventListener("getter", getterListener);
                registration.push("ok");
              } catch (error) {
                registration.push(error.message);
              }
              try {
                matchMedia("(min-width: 0px)").addEventListener("change", getterListener);
                registration.push("mql-ok");
              } catch (error) {
                registration.push(`mql:${error.message}`);
              }

              child.onerror = function(message, source, line, column, error, extra) {
                errors.push({
                  argc: arguments.length,
                  messageType: typeof message,
                  sourceType: typeof source,
                  lineType: typeof line,
                  columnType: typeof column,
                  errorIsChildTypeError: !!error && error.constructor === child.TypeError,
                  extraIsUndefined: extra === undefined,
                  currentTargetIsChild: event.currentTarget === child
                });
                return true;
              };

              const created = child.Object.create(null);
              target.addEventListener("created", created);
              target.dispatchEvent(new Event("created"));

              let proxyCallName = "none";
              try {
                child.Proxy({}, {});
              } catch (error) {
                proxyCallName = error.name;
              }
              const proxyConstructWorks = !!new child.Proxy({}, {});

              return JSON.stringify({
                registration,
                errors,
                proxyCallName,
                proxyConstructWorks
              });
            })()
            "#,
        )
        .expect("child listener marker and error surface probe should evaluate");

    assert_eq!(
        result,
        r#"{"registration":["ok","mql-ok"],"errors":[{"argc":5,"messageType":"string","sourceType":"string","lineType":"number","columnType":"number","errorIsChildTypeError":true,"extraIsUndefined":true,"currentTargetIsChild":true}],"proxyCallName":"TypeError","proxyConstructWorks":true}"#
    );
    vm.close().unwrap();
}

#[test]
fn child_window_forwarded_constructors_use_captured_native_intrinsics() {
    let mut vm = new_storage_test_vm("https://child-window-native-intrinsics.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const frame = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(frame);
              const child = frame.contentWindow;
              const childDocument = frame.contentDocument;

              const object = new child.Object();
              const nullPrototypeObject = child.Object.create(null);
              const proxyTarget = {};
              const proxy = new child.Proxy(proxyTarget, {});
              const revocable = child.Proxy.revocable({}, {});
              const range = new child.Range();
              const staticRange = new child.StaticRange({
                startContainer: childDocument,
                startOffset: 0,
                endContainer: childDocument,
                endOffset: childDocument.childNodes.length
              });
              const readable = new child.ReadableStream();

              let proxyCallError = "none";
              try {
                child.Proxy({}, {});
              } catch (error) {
                proxyCallError = error.name;
              }
              revocable.revoke();

              return [
                Object.getPrototypeOf(object) === child.Object.prototype,
                Object.getPrototypeOf(nullPrototypeObject) === null,
                proxy !== proxyTarget,
                proxyCallError,
                range.startContainer === childDocument,
                range.endContainer === childDocument,
                staticRange.startContainer === childDocument,
                staticRange.endContainer === childDocument,
                typeof readable.getReader === "function"
              ].join("|");
            })()
            "#,
        )
        .expect("child window forwarded constructors should evaluate without recursion");

    assert_eq!(result, "true|true|true|TypeError|true|true|true|true|true");
    vm.close().unwrap();
}

#[test]
fn event_timestamp_uses_performance_origin_and_safe_resolution() {
    let mut vm = new_storage_test_vm("https://event-timestamp.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const before = performance.now();
              const event = new MouseEvent("click");
              const after = performance.now();
              const descriptor = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp");
              const getterValue = descriptor.get.call(event);
              const delta = Math.round((new Event("b").timeStamp - event.timeStamp) * 1000);

              return JSON.stringify({
                hasGetter: typeof descriptor.get === "function",
                getterName: descriptor.get && descriptor.get.name,
                getterLength: descriptor.get && descriptor.get.length,
                enumerable: descriptor.enumerable,
                configurable: descriptor.configurable,
                hasOwnTimeStamp: Object.prototype.hasOwnProperty.call(event, "timeStamp"),
                withinNowRange: event.timeStamp >= before && event.timeStamp <= after,
                getterMatchesOwnValue: Object.is(getterValue, event.timeStamp),
                safeResolution: delta >= 0 && delta % 5 === 0
              });
            })()
            "#,
        )
        .expect("event timestamp probe should evaluate");

    assert_eq!(
        result,
        r#"{"hasGetter":true,"getterName":"get timeStamp","getterLength":0,"enumerable":true,"configurable":true,"hasOwnTimeStamp":false,"withinNowRange":true,"getterMatchesOwnValue":true,"safeResolution":true}"#
    );
    vm.close().unwrap();
}

#[test]
fn ui_event_pseudo_target_is_declared_once_and_inherited() {
    let mut vm = new_storage_test_vm("https://ui-event-pseudo-target.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const descriptor =
                Object.getOwnPropertyDescriptor(UIEvent.prototype, "pseudoTarget");
              const getter = descriptor.get;
              const thrownName = receiver => {
                try {
                  getter.call(receiver);
                  return "none";
                } catch (error) {
                  return error && error.name;
                }
              };
              const textEvent = document.createEvent("TextEvent");

              return JSON.stringify({
                descriptor: [
                  getter.name,
                  getter.length,
                  typeof descriptor.set,
                  descriptor.enumerable,
                  descriptor.configurable
                ],
                placement: [
                  Object.prototype.hasOwnProperty.call(Event.prototype, "pseudoTarget"),
                  Object.prototype.hasOwnProperty.call(UIEvent.prototype, "pseudoTarget"),
                  Object.prototype.hasOwnProperty.call(MouseEvent.prototype, "pseudoTarget"),
                  "pseudoTarget" in MouseEvent.prototype
                ],
                values: [
                  new UIEvent("ui").pseudoTarget,
                  new MouseEvent("mouse").pseudoTarget,
                  getter.call(textEvent)
                ],
                illegalReceivers: [
                  thrownName(new Event("event")),
                  thrownName({})
                ]
              });
            })()
            "#,
        )
        .expect("UIEvent pseudoTarget prototype probe should evaluate");

    assert_eq!(
        result,
        r#"{"descriptor":["get pseudoTarget",0,"undefined",true,true],"placement":[false,true,false,true],"values":[null,null,null],"illegalReceivers":["TypeError","TypeError"]}"#
    );
    vm.close().unwrap();
}

#[test]
fn performance_entry_accessors_return_entries_sorted_by_start_time() {
    let mut vm = new_storage_test_vm("https://performance-entry-order.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              performance.measure("late", { start: 20, duration: 1 });
              performance.measure("early", { start: 0, duration: 1 });
              return [
                performance.getEntriesByType("measure").map(entry => entry.name).join(","),
                performance.getEntries().filter(entry => entry.entryType === "measure").map(entry => entry.name).join(",")
              ].join("|");
            })()
            "#,
        )
        .expect("performance entry ordering probe should evaluate");

    assert_eq!(result, "early,late|early,late");
    vm.close().unwrap();
}

#[test]
fn legacy_event_init_methods_short_circuit_while_dispatching() {
    let mut vm = new_storage_test_vm("https://event-init-while-dispatching.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const target = document.createElement("div");
              const event = new MouseEvent("x", {
                bubbles: false,
                cancelable: false,
                screenX: 7,
                clientX: 9,
                ctrlKey: false,
                button: 0
              });
              target.addEventListener("x", () => {
                event.initMouseEvent(
                  "changed",
                  true,
                  true,
                  window,
                  1,
                  2,
                  3,
                  4,
                  5,
                  true,
                  true,
                  true,
                  true,
                  1,
                  document
                );
              });
              target.dispatchEvent(event);

              const keyboard = new KeyboardEvent("key", { key: "A", repeat: false });
              target.addEventListener("key", () => {
                keyboard.initKeyboardEvent("changed", true, true, window, "B", 1, "", true, "");
              });
              target.dispatchEvent(keyboard);

              return JSON.stringify({
                mouseType: event.type,
                mouseBubbles: event.bubbles,
                mouseCancelable: event.cancelable,
                screenX: event.screenX,
                clientX: event.clientX,
                ctrlKey: event.ctrlKey,
                button: event.button,
                keyType: keyboard.type,
                key: keyboard.key,
                repeat: keyboard.repeat,
                location: keyboard.location
              });
            })()
            "#,
        )
        .expect("legacy event init while dispatching probe should evaluate");

    assert_eq!(
        result,
        r#"{"mouseType":"x","mouseBubbles":false,"mouseCancelable":false,"screenX":7,"clientX":9,"ctrlKey":false,"button":0,"keyType":"key","key":"A","repeat":false,"location":0}"#
    );
    vm.close().unwrap();
}

#[test]
fn legacy_event_init_methods_short_circuit_for_all_wpt_event_classes() {
    let mut vm = new_storage_test_vm("https://event-init-while-dispatching-all.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const failures = [];
              const cases = {
                KeyboardEvent: {
                  event: new KeyboardEvent("type", { key: "A" }),
                  init: event => event.initKeyboardEvent("type2", true, true, null, "a", 1, "", true, ""),
                  check: event => {
                    if (event.key !== "A") failures.push("KeyboardEvent:key");
                    if (event.repeat !== false) failures.push("KeyboardEvent:repeat");
                    if (event.location !== 0) failures.push("KeyboardEvent:location");
                  }
                },
                MouseEvent: {
                  event: new MouseEvent("type"),
                  init: event => event.initMouseEvent("type2", true, true, null, 0, 1, 1, 1, 1, true, true, true, true, 1, null),
                  check: event => {
                    for (const name of ["screenX", "screenY", "clientX", "clientY", "button"]) {
                      if (event[name] !== 0) failures.push(`MouseEvent:${name}:${event[name]}`);
                    }
                    for (const name of ["ctrlKey", "altKey", "shiftKey", "metaKey"]) {
                      if (event[name] !== false) failures.push(`MouseEvent:${name}`);
                    }
                  }
                },
                CustomEvent: {
                  event: new CustomEvent("type"),
                  init: event => event.initCustomEvent("type2", true, true, 1),
                  check: event => {
                    if (event.detail !== null) failures.push(`CustomEvent:detail:${event.detail}`);
                  }
                },
                UIEvent: {
                  event: new UIEvent("type"),
                  init: event => event.initUIEvent("type2", true, true, window, 1),
                  check: event => {
                    if (event.view !== null) failures.push("UIEvent:view");
                    if (event.detail !== 0) failures.push(`UIEvent:detail:${event.detail}`);
                  }
                },
                Event: {
                  event: new Event("type"),
                  init: event => event.initEvent("type2", true, true),
                  check: event => {
                    if (event.type !== "type") failures.push(`Event:type:${event.type}`);
                    if (event.bubbles !== false) failures.push("Event:bubbles");
                    if (event.cancelable !== false) failures.push("Event:cancelable");
                  }
                }
              };

              for (const [name, entry] of Object.entries(cases)) {
                const target = document.createElement("div");
                target.addEventListener("type", () => {
                  try {
                    entry.init(entry.event);
                    entry.check(entry.event);
                  } catch (error) {
                    failures.push(`${name}:throw:${error && error.name}`);
                  }
                });
                target.dispatchEvent(entry.event);
              }
              return failures.join("|") || "ok";
            })()
            "#,
        )
        .expect("all-class legacy init short-circuit probe should evaluate");

    assert_eq!(result, "ok");
    vm.close().unwrap();
}

#[test]
fn event_subclass_constructors_expose_legacy_keyboard_codes_and_validate_view() {
    let mut vm = new_storage_test_vm("https://event-subclass-constructors.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const defaults = new KeyboardEvent("key");
              const nonDefaults = new KeyboardEvent("key", {
                charCode: 7,
                keyCode: 8,
                which: 9,
                view: window
              });
              let wrongViewName = "none";
              try {
                new UIEvent("x", { view: 7 });
              } catch (error) {
                wrongViewName = error && error.name;
              }
              return JSON.stringify({
                defaults: [defaults.charCode, defaults.keyCode, defaults.which],
                nonDefaults: [nonDefaults.charCode, nonDefaults.keyCode, nonDefaults.which],
                viewIsWindow: nonDefaults.view === window,
                wrongViewName,
                lengths: [
                  KeyboardEvent.prototype.initKeyboardEvent.length,
                  MouseEvent.prototype.initMouseEvent.length
                ]
              });
            })()
            "#,
        )
        .expect("event subclass constructor probe should evaluate");

    assert_eq!(
        result,
        r#"{"defaults":[0,0,0],"nonDefaults":[7,8,9],"viewIsWindow":true,"wrongViewName":"TypeError","lengths":[1,1]}"#
    );
    vm.close().unwrap();
}

#[test]
fn mouse_event_exposes_pointer_lock_movement_dictionary_members() {
    let mut vm = new_storage_test_vm("https://mouse-event-movement.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const defaults = new MouseEvent("default");
              const initialized = new MouseEvent("initialized", {
                movementX: 10,
                movementY: -11
              });
              const wheel = new WheelEvent("wheel", {
                movementX: 12,
                movementY: -13
              });
              const pointer = new PointerEvent("pointer", {
                movementX: 14,
                movementY: -15
              });
              return JSON.stringify({
                present: "movementX" in defaults && "movementY" in defaults,
                defaults: [defaults.movementX, defaults.movementY],
                initialized: [initialized.movementX, initialized.movementY],
                wheel: [wheel.movementX, wheel.movementY],
                pointer: [pointer.movementX, pointer.movementY]
              });
            })()
            "#,
        )
        .expect("MouseEvent movement member probe should evaluate");

    assert_eq!(
        result,
        r#"{"present":true,"defaults":[0,0],"initialized":[10,-11],"wheel":[12,-13],"pointer":[14,-15]}"#
    );
    vm.close().unwrap();
}

#[test]
fn pointer_event_converts_tilt_and_spherical_angles() {
    let mut vm = new_storage_test_vm("https://pointer-event-angles.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const defaults = new PointerEvent('pointer');
              const fromTilt = new PointerEvent('pointer', { tiltX: -45 });
              const fromSpherical = new PointerEvent('pointer', {
                azimuthAngle: 3 * Math.PI / 2,
                altitudeAngle: Math.PI / 4
              });
              const mixed = new PointerEvent('pointer', {
                tiltX: 45,
                azimuthAngle: Math.PI / 4
              });
              let tiltReads = 0;
              const observed = new PointerEvent('pointer', {
                get tiltX() {
                  tiltReads += 1;
                  return 45;
                }
              });
              let nonFinite = 'accepted';
              try {
                new PointerEvent('pointer', { altitudeAngle: Infinity });
              } catch (error) {
                nonFinite = error && error.name;
              }
              return JSON.stringify({
                defaults: [
                  defaults.tiltX,
                  defaults.tiltY,
                  defaults.azimuthAngle,
                  defaults.altitudeAngle
                ],
                fromTilt: [
                  fromTilt.tiltX,
                  fromTilt.tiltY,
                  fromTilt.azimuthAngle,
                  fromTilt.altitudeAngle
                ],
                fromSpherical: [
                  fromSpherical.tiltX,
                  fromSpherical.tiltY,
                  fromSpherical.azimuthAngle,
                  fromSpherical.altitudeAngle
                ],
                mixed: [
                  mixed.tiltX,
                  mixed.tiltY,
                  mixed.azimuthAngle,
                  mixed.altitudeAngle
                ],
                observed: [tiltReads, observed.tiltX, observed.altitudeAngle],
                nonFinite
              });
            })()
            "#,
        )
        .expect("PointerEvent angle conversion probe should evaluate");

    assert_eq!(
        result,
        r#"{"defaults":[0,0,0,1.5707963267948966],"fromTilt":[-45,0,3.141592653589793,0.7853981633974483],"fromSpherical":[0,-45,4.71238898038469,0.7853981633974483],"mixed":[45,0,0.7853981633974483,1.5707963267948966],"observed":[1,45,0.7853981633974483],"nonFinite":"TypeError"}"#
    );
    vm.close().unwrap();
}

#[test]
fn character_data_setters_apply_replace_all_live_range_offsets() {
    let mut vm = new_storage_test_vm("https://character-data-range.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const text = document.createTextNode("abc");
              const dataRange = document.createRange();
              dataRange.setStart(text, 1);
              dataRange.setEnd(text, 2);
              text.data = "abc";
              const textContentRange = document.createRange();
              textContentRange.setStart(text, 1);
              textContentRange.setEnd(text, 3);
              text.textContent = "abc";
              const nodeValueRange = document.createRange();
              nodeValueRange.setStart(text, 1);
              nodeValueRange.setEnd(text, 3);
              text.nodeValue = "abc";

              const foreignDoc = document.implementation.createHTMLDocument("");
              const foreignText = foreignDoc.createTextNode("abc");
              const foreignRange = foreignDoc.createRange();
              foreignRange.setStart(foreignText, 0);
              foreignRange.setEnd(foreignText, 1);
              foreignText.textContent = "foo";

              const xmlDoc = document.implementation.createDocument(null, "root");
              const xmlComment = xmlDoc.createComment("abc");
              const xmlRange = xmlDoc.createRange();
              xmlRange.setStart(xmlComment, 1);
              xmlRange.setEnd(xmlComment, xmlComment.length);
              xmlComment.textContent = "foo";

              const detachedForeignText = foreignDoc.createTextNode("abcdef");
              const detachedForeignRange = foreignDoc.createRange();
              detachedForeignRange.setStart(detachedForeignText, 1);
              detachedForeignRange.setEnd(detachedForeignText, detachedForeignText.length);
              detachedForeignText.textContent += "foo";

              return [
                dataRange.startContainer === text,
                dataRange.endContainer === text,
                dataRange.startOffset,
                dataRange.endOffset,
                textContentRange.startOffset,
                textContentRange.endOffset,
                nodeValueRange.startOffset,
                nodeValueRange.endOffset,
                text.data,
                foreignRange.startContainer === foreignText,
                foreignRange.startOffset,
                foreignRange.endContainer === foreignText,
                foreignRange.endOffset,
                xmlRange.startContainer === xmlComment,
                xmlRange.startOffset,
                xmlRange.endContainer === xmlComment,
                xmlRange.endOffset,
                detachedForeignRange.startContainer === detachedForeignText,
                detachedForeignRange.startOffset,
                detachedForeignRange.endContainer === detachedForeignText,
                detachedForeignRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("character data setters should apply replace-all live range offsets");

    assert_eq!(
        result,
        "true|true|0|0|0|0|0|0|abc|true|0|true|0|true|0|true|0|true|0|true|0"
    );
    vm.close().unwrap();
}

#[test]
fn range_clone_contents_empty_character_data_range_returns_empty_fragment() {
    let mut vm = new_storage_test_vm("https://range-clone-empty-character-data.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const text = document.createTextNode("abc");
              const range = document.createRange();
              range.setStart(text, 0);
              range.setEnd(text, 0);
              const fragment = range.cloneContents();
              return [
                fragment.nodeType,
                fragment.childNodes.length,
                fragment.textContent,
                range.startContainer === text,
                range.endContainer === text,
                range.startOffset,
                range.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("empty CharacterData Range.cloneContents should evaluate");

    assert_eq!(result, "11|0||true|true|0|0");
    vm.close().unwrap();
}

#[test]
fn detached_character_data_edits_update_live_ranges() {
    let mut vm = new_storage_test_vm("https://detached-character-data-range.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const doc = document.implementation.createHTMLDocument("");

              const deleteText = doc.createTextNode("abcdef");
              const deleteRange = doc.createRange();
              deleteRange.setStart(deleteText, 1);
              deleteRange.setEnd(deleteText, 4);
              deleteText.deleteData(1, 2);

              const insertText = doc.createTextNode("abcdef");
              const insertRange = doc.createRange();
              insertRange.setStart(insertText, 1);
              insertRange.setEnd(insertText, 4);
              insertText.insertData(2, "XYZ");

              const replaceText = doc.createTextNode("abcdef");
              const replaceRange = doc.createRange();
              replaceRange.setStart(replaceText, 1);
              replaceRange.setEnd(replaceText, 4);
              replaceText.replaceData(1, 2, "XYZ");

              const resetText = doc.createTextNode("abcdef");
              const resetRange = doc.createRange();
              resetRange.setStart(resetText, 1);
              resetRange.setEnd(resetText, 4);
              resetText.data = resetText.data;

              const nodeValueText = doc.createTextNode("abcdef");
              const nodeValueRange = doc.createRange();
              nodeValueRange.setStart(nodeValueText, 1);
              nodeValueRange.setEnd(nodeValueText, 4);
              nodeValueText.nodeValue = nodeValueText.nodeValue;

              const splitHost = doc.createElement("p");
              const splitText = doc.createTextNode("abcdef");
              splitHost.appendChild(splitText);
              doc.body.appendChild(splitHost);
              const splitTextRange = doc.createRange();
              splitTextRange.setStart(splitText, 1);
              splitTextRange.setEnd(splitText, 4);
              const splitParentRange = doc.createRange();
              splitParentRange.setStart(splitHost, 1);
              splitParentRange.setEnd(splitHost, 1);
              const splitNew = splitText.splitText(2);

              const detachedSplitText = doc.createTextNode("abcdef");
              const detachedSplitRange = doc.createRange();
              detachedSplitRange.setStart(detachedSplitText, 1);
              detachedSplitRange.setEnd(detachedSplitText, 4);
              detachedSplitText.splitText(2);

              return [
                deleteText.data,
                deleteRange.startOffset,
                deleteRange.endOffset,
                insertText.data,
                insertRange.startOffset,
                insertRange.endOffset,
                replaceText.data,
                replaceRange.startOffset,
                replaceRange.endOffset,
                resetRange.startOffset,
                resetRange.endOffset,
                nodeValueRange.startOffset,
                nodeValueRange.endOffset,
                splitText.data,
                splitNew.data,
                splitTextRange.startContainer === splitText,
                splitTextRange.startOffset,
                splitTextRange.endContainer === splitNew,
                splitTextRange.endOffset,
                splitParentRange.startOffset,
                splitParentRange.endOffset,
                detachedSplitText.data,
                detachedSplitRange.startContainer === detachedSplitText,
                detachedSplitRange.startOffset,
                detachedSplitRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("detached character data edits should update live ranges");

    assert_eq!(
        result,
        "adef|1|2|abXYZcdef|1|7|aXYZdef|1|5|0|0|0|0|ab|cdef|true|1|true|2|2|2|ab|true|1|2"
    );
    vm.close().unwrap();
}

#[test]
fn range_select_node_rejects_parentless_nodes_and_doctype_contents() {
    let mut vm = new_storage_test_vm("https://range-select-node-errors.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const range = document.createRange();
              const detachedElement = document.createElement("div");
              const detachedText = document.createTextNode("abc");
              const fragment = document.createDocumentFragment();
              const docType = document.implementation.createDocumentType("html", "", "");
              const host = document.createElement("section");
              const child = document.createElement("span");
              host.appendChild(child);
              (document.body || document.documentElement || document).appendChild(host);

              function thrownName(callback) {
                try {
                  callback();
                  return "no-throw";
                } catch (error) {
                  return `${error.name}:${error.code}`;
                }
              }

              const parentlessElement = thrownName(() => range.selectNode(detachedElement));
              const parentlessText = thrownName(() => range.selectNode(detachedText));
              const parentlessFragment = thrownName(() => range.selectNode(fragment));
              const parentlessDocument = thrownName(() => range.selectNode(document));
              const doctypeContents = thrownName(() => range.selectNodeContents(docType));

              range.selectNode(child);
              const selectNodeState = [
                range.startContainer === host,
                range.startOffset,
                range.endContainer === host,
                range.endOffset
              ].join(",");

              range.selectNodeContents(child);
              const contentsState = [
                range.startContainer === child,
                range.startOffset,
                range.endContainer === child,
                range.endOffset
              ].join(",");

              return [
                parentlessElement,
                parentlessText,
                parentlessFragment,
                parentlessDocument,
                doctypeContents,
                selectNodeState,
                contentsState
              ].join("|");
            })()
            "#,
        )
        .expect("Range selectNode error checks should evaluate");

    assert_eq!(
        result,
        "InvalidNodeTypeError:24|InvalidNodeTypeError:24|InvalidNodeTypeError:24|InvalidNodeTypeError:24|InvalidNodeTypeError:24|true,0,true,1|true,0,true,0"
    );
    vm.close().unwrap();
}

#[test]
fn range_intersects_node_uses_exclusive_adjacent_boundaries() {
    let mut vm = new_storage_test_vm("https://range-intersects-node.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const a = document.createElement("a");
              const b = document.createElement("b");
              const c = document.createElement("c");
              host.append(a, b, c);
              (document.body || document.documentElement || document).appendChild(host);
              const range = document.createRange();
              range.setStart(host, 1);
              range.setEnd(host, 2);

              function thrownName(callback) {
                try {
                  callback();
                  return "no-throw";
                } catch (error) {
                  return error.name;
                }
              }

              return [
                range.intersectsNode(a),
                range.intersectsNode(b),
                range.intersectsNode(c),
                thrownName(() => range.intersectsNode()),
                thrownName(() => range.intersectsNode(null)),
                thrownName(() => range.intersectsNode({}))
              ].join("|");
            })()
            "#,
        )
        .expect("Range intersectsNode checks should evaluate");

    assert_eq!(result, "false|true|false|TypeError|TypeError|TypeError");
    vm.close().unwrap();
}

#[test]
fn static_range_constructor_sets_immutable_abstract_range_boundaries() {
    let mut vm = new_storage_test_vm("https://static-range.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              host.id = "host";
              host.append("a", document.createElement("span"), "b");
              (document.body || document.documentElement || document).append(host);
              const text = host.firstChild;
              const doctype = document.implementation.createDocumentType("html", "", "");
              const range = new StaticRange({
                startContainer: text,
                startOffset: 0,
                endContainer: host,
                endOffset: 3
              });
              host.insertBefore(document.createTextNode("x"), text);
              const attrError = (() => {
                try {
                  new StaticRange({
                    startContainer: host.getAttributeNode("id"),
                    startOffset: 0,
                    endContainer: host,
                    endOffset: 0
                  });
                } catch (error) {
                  return error.name;
                }
              })();
              const doctypeError = (() => {
                try {
                  new StaticRange({
                    startContainer: doctype,
                    startOffset: 0,
                    endContainer: doctype,
                    endOffset: 0
                  });
                } catch (error) {
                  return error.name;
                }
              })();
              const missingError = (() => {
                try {
                  new StaticRange({ startOffset: 0, endContainer: host, endOffset: 0 });
                } catch (error) {
                  return error.name;
                }
              })();
              return JSON.stringify({
                ctor: typeof StaticRange,
                abstract: range instanceof AbstractRange,
                staticRange: range instanceof StaticRange,
                startSame: range.startContainer === text,
                startOffset: range.startOffset,
                endSame: range.endContainer === host,
                endOffset: range.endOffset,
                collapsed: range.collapsed,
                attrError,
                doctypeError,
                missingError
              });
            })()
            "#,
        )
        .expect("StaticRange constructor checks should evaluate");

    assert_eq!(
        result,
        r#"{"ctor":"function","abstract":true,"staticRange":true,"startSame":true,"startOffset":0,"endSame":true,"endOffset":3,"collapsed":false,"attrError":"InvalidNodeTypeError","doctypeError":"InvalidNodeTypeError","missingError":"TypeError"}"#
    );
    vm.close().unwrap();
}

#[test]
fn range_uses_native_record_storage_and_static_range_keeps_boundary_slots() {
    let mut vm = new_storage_test_vm("https://range-declared-boundaries.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const accessorDescriptor = (prototype, name) => {
                const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
                return [
                  name,
                  typeof descriptor?.get,
                  descriptor?.get?.name,
                  descriptor?.get?.length,
                  descriptor?.enumerable,
                  typeof descriptor?.set,
                  descriptor?.configurable
                ].join(":");
              };
              const host = document.createElement("div");
              host.append("abc");
              (document.body || document.documentElement || document).append(host);
              const text = host.firstChild;
              const constructed = new Range();
              const created = document.createRange();
              const staticRange = new StaticRange({
                startContainer: text,
                startOffset: 1,
                endContainer: text,
                endOffset: 2
              });
              text.insertData(0, "z");
              return JSON.stringify({
                rangeTag: Object.prototype.toString.call(constructed),
                rangeCtor: constructed.constructor && constructed.constructor.name,
                rangeKeys: Object.keys(constructed).join(","),
                rangeOwnInternalSlotCount: Object.getOwnPropertyNames(constructed)
                  .filter((name) => name.startsWith("__moli")).length,
                rangeStartIsDocument: constructed.startContainer === document,
                rangeStartOffset: constructed.startOffset,
                rangeEndIsDocument: constructed.endContainer === document,
                rangeEndOffset: constructed.endOffset,
                rangeCollapsed: constructed.collapsed,
                rangeStartEnumerable: Object.prototype.propertyIsEnumerable.call(constructed, "startContainer"),
                createdTag: Object.prototype.toString.call(created),
                createdStartIsDocument: created.startContainer === document,
                createdOwnInternalSlotCount: Object.getOwnPropertyNames(created)
                  .filter((name) => name.startsWith("__moli")).length,
                staticTag: Object.prototype.toString.call(staticRange),
                staticCtor: staticRange.constructor && staticRange.constructor.name,
                staticAbstract: staticRange instanceof AbstractRange,
                staticKeys: Object.keys(staticRange).join(","),
                staticOwnInternalSlotCount: Object.getOwnPropertyNames(staticRange)
                  .filter((name) => name.startsWith("__moli")).length,
                staticStartSame: staticRange.startContainer === text,
                staticStartOffset: staticRange.startOffset,
                staticEndSame: staticRange.endContainer === text,
                staticEndOffset: staticRange.endOffset,
                staticCollapsed: staticRange.collapsed,
                staticStartEnumerable: Object.prototype.propertyIsEnumerable.call(staticRange, "startContainer"),
                abstractAccessors: [
                  accessorDescriptor(AbstractRange.prototype, "startContainer"),
                  accessorDescriptor(AbstractRange.prototype, "startOffset"),
                  accessorDescriptor(AbstractRange.prototype, "endContainer"),
                  accessorDescriptor(AbstractRange.prototype, "endOffset"),
                  accessorDescriptor(AbstractRange.prototype, "collapsed")
                ],
                rangeAccessor: accessorDescriptor(Range.prototype, "commonAncestorContainer")
              });
            })()
            "#,
        )
        .expect("Range native record storage probe should evaluate");

    assert_eq!(
        result,
        r#"{"rangeTag":"[object Range]","rangeCtor":"Range","rangeKeys":"","rangeOwnInternalSlotCount":0,"rangeStartIsDocument":true,"rangeStartOffset":0,"rangeEndIsDocument":true,"rangeEndOffset":0,"rangeCollapsed":true,"rangeStartEnumerable":false,"createdTag":"[object Range]","createdStartIsDocument":true,"createdOwnInternalSlotCount":0,"staticTag":"[object StaticRange]","staticCtor":"StaticRange","staticAbstract":true,"staticKeys":"","staticOwnInternalSlotCount":0,"staticStartSame":true,"staticStartOffset":1,"staticEndSame":true,"staticEndOffset":2,"staticCollapsed":false,"staticStartEnumerable":false,"abstractAccessors":["startContainer:function:get startContainer:0:true:undefined:true","startOffset:function:get startOffset:0:true:undefined:true","endContainer:function:get endContainer:0:true:undefined:true","endOffset:function:get endOffset:0:true:undefined:true","collapsed:function:get collapsed:0:true:undefined:true"],"rangeAccessor":"commonAncestorContainer:function:get commonAncestorContainer:0:true:undefined:true"}"#
    );
    vm.close().unwrap();
}

#[test]
fn document_create_range_declared_method_keeps_descriptor_and_behavior() {
    let mut vm = new_storage_test_vm("https://document-create-range-method.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const descriptor = Object.getOwnPropertyDescriptor(Document.prototype, "createRange");
              const range = document.createRange();
              return JSON.stringify({
                descriptor: [
                  !!descriptor,
                  typeof descriptor?.value,
                  descriptor?.value?.name,
                  descriptor?.value?.length,
                  descriptor?.enumerable,
                  descriptor?.writable,
                  descriptor?.configurable
                ].join(":"),
                prototypeKeys: Object.keys(Document.prototype).includes("createRange"),
                ownOnDocument: Object.hasOwn(document, "createRange"),
                tag: Object.prototype.toString.call(range),
                instance: range instanceof Range,
                startIsDocument: range.startContainer === document,
                collapsed: range.collapsed
              });
            })()
            "#,
        )
        .expect("Document.createRange method probe should evaluate");

    assert_eq!(
        result,
        r#"{"descriptor":"true:function:createRange:0:true:true:true","prototypeKeys":true,"ownOnDocument":false,"tag":"[object Range]","instance":true,"startIsDocument":true,"collapsed":true}"#
    );
    vm.close().unwrap();
}

#[test]
fn range_factories_ignore_replaced_public_constructors() {
    let mut vm = new_storage_html_test_vm("https://range-factory-intrinsics.test/");
    assert_eq!(vm.eval_json(r#"(() => {
        const assert = (ok, label) => { if (!ok) throw Error(label); };
        const child = document.body.appendChild(document.createElement('iframe')).contentWindow;
        for (const [owner, caller] of [[window, child], [child, window]]) {
            const OriginalRange = owner.Range;
            const text = owner.document.createTextNode('abcd'); owner.document.body.append(text);
            let reads = 0;
            Object.defineProperty(owner, 'Range', {configurable: true, get() { reads++; return function() { return {poison: true}; }; }});
            const range = caller.Document.prototype.createRange.call(owner.document);
            assert(range instanceof OriginalRange && Object.getPrototypeOf(range) === OriginalRange.prototype, 'createRange intrinsic realm');
            assert(range.startContainer === owner.document && range.endContainer === owner.document && range.collapsed, 'initial boundaries');
            range.setStart(text, 1); range.setEnd(text, 3);
            const clone = caller.Range.prototype.cloneRange.call(range);
            assert(clone instanceof OriginalRange && Object.getPrototypeOf(clone) === OriginalRange.prototype, 'cloneRange intrinsic realm');
            assert(clone.startContainer === text && clone.startOffset === 1 && clone.endContainer === text && clone.endOffset === 3, 'cloned boundaries');
            assert(clone.toString() === 'bc' && reads === 0, 'factory must not read public Range');
            Object.defineProperty(owner, 'Range', {value: OriginalRange, writable: true, configurable: true});
        }
        return true;
    })()"#).unwrap(), "true");
    vm.close().unwrap();
}

#[test]
fn cold_range_factory_ignores_a_public_constructor_getter() {
    let mut vm = new_storage_html_test_vm("https://cold-range-factory-intrinsic.test/");
    assert_eq!(vm.eval_json(r#"(() => {
        let reads = 0;
        Object.defineProperty(window, 'Range', {configurable: true, get() { reads++; throw Error('public Range'); }});
        const range = document.createRange();
        const clone = range.cloneRange();
        return reads === 0 && Object.prototype.toString.call(range) === '[object Range]' &&
            Object.getPrototypeOf(range) === Object.getPrototypeOf(clone) &&
            range.startContainer === document && clone.startContainer === document;
    })()"#).unwrap(), "true");
    vm.close().unwrap();
}

#[test]
fn relative_range_boundaries_share_selection_updates() {
    let mut vm = new_parsed_test_vm(
        "https://shared-binding-regression.test/",
        "<!doctype html><body></body>",
    );
    let result = vm
        .eval_json(
            r#"
      (() => {
        document.body.innerHTML = '<div><i>a</i><b>b</b><em>c</em></div>';
        const parent = document.body.firstChild;
        const selection = getSelection();
        const results = [];
        for (const method of ['setStartBefore', 'setStartAfter', 'setEndBefore', 'setEndAfter']) {
          const range = document.createRange();
          range.selectNodeContents(parent);
          selection.removeAllRanges();
          selection.addRange(range);
          range[method](parent.children[1]);
          results.push(selection.anchorNode === range.startContainer,
            selection.anchorOffset === range.startOffset,
            selection.focusNode === range.endContainer,
            selection.focusOffset === range.endOffset);
        }
        return results.every(Boolean);
      })()
    "#,
        )
        .unwrap();
    assert_eq!(result, "true");
    vm.close().unwrap();
}

#[test]
fn document_domain_setter_rejects_ip_suffix_relaxation() {
    let mut vm = new_storage_test_vm("http://127.0.0.1/path");

    let result = vm
        .eval_json(
            r#"
(() => {
  const initial = document.domain;
  document.domain = "127.0.0.1";
  const exact = document.domain;
  let suffix;
  try {
    document.domain = "0.0.1";
    suffix = "no-throw";
  } catch (error) {
    suffix = `${error.name}:${error instanceof DOMException}:${error.code}:${document.domain}`;
  }
  return `${initial}|${exact}|${suffix}`;
})()
"#,
        )
        .expect("document.domain IP setter probe should evaluate");

    assert_eq!(
        result,
        "127.0.0.1|127.0.0.1|SecurityError:true:18:127.0.0.1"
    );
    vm.close().unwrap();
}

#[test]
fn document_domain_setter_rejects_public_suffix_relaxation() {
    let mut vm = new_storage_test_vm("https://www.co.uk/path");

    let result = vm
        .eval_json(
            r#"
(() => {
  const initial = document.domain;
  let suffix;
  try {
    document.domain = "co.uk";
    suffix = "no-throw";
  } catch (error) {
    suffix = `${error.name}:${error instanceof DOMException}:${error.code}:${document.domain}`;
  }
  document.domain = "www.co.uk";
  const exact = document.domain;
  return `${initial}|${suffix}|${exact}`;
})()
"#,
        )
        .expect("document.domain public suffix setter probe should evaluate");

    assert_eq!(
        result,
        "www.co.uk|SecurityError:true:18:www.co.uk|www.co.uk"
    );
    vm.close().unwrap();
}

#[test]
fn message_port_is_not_constructible_and_channel_ports_keep_declared_state() {
    let mut vm = new_storage_test_vm("https://message-port-surface.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const methodDescriptor = (prototype, name) => {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    return [
      name,
      typeof descriptor?.value,
      descriptor?.value?.name,
      descriptor?.value?.length,
      descriptor?.enumerable,
      descriptor?.writable,
      descriptor?.configurable
    ].join(":");
  };
  const accessorDescriptor = (prototype, name) => {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    return [
      name,
      typeof descriptor?.get,
      descriptor?.get?.name,
      descriptor?.get?.length,
      descriptor?.enumerable,
      typeof descriptor?.set,
      descriptor?.configurable
    ].join(":");
  };
  let constructorResult;
  try {
    new MessagePort();
    constructorResult = "no-throw";
  } catch (error) {
    constructorResult = `${error.name}:${error instanceof TypeError}`;
  }
  const standalone = new MessageChannel().port1;
  const channel = new MessageChannel();
  const originalPort1 = channel.port1;
  const originalPort2 = channel.port2;
  const messagePortOwnSlots = Object.getOwnPropertyNames(standalone)
    .filter(name => name.startsWith("__lmMessagePort") ||
      name.startsWith("__moliMessagePort"))
    .sort();
  const messageChannelOwnSlots = Object.getOwnPropertyNames(channel)
    .filter(name => name.startsWith("__moliMessageChannel"))
    .sort();
  Object.defineProperties(MessagePort.prototype, {
    __lmMessagePortOnmessageHandler: { value: () => "proto-message", configurable: true },
    __lmMessagePortOnmessageerrorHandler: { value: () => "proto-error", configurable: true },
    __lmMessagePortOncloseHandler: { value: () => "proto-close", configurable: true },
    __moliMessagePortEventListeners: { value: [], configurable: true }
  });
  Object.defineProperties(standalone, {
    __lmMessagePortOnmessageHandler: { value: () => "own-message", configurable: true },
    __lmMessagePortOnmessageerrorHandler: { value: () => "own-error", configurable: true },
    __lmMessagePortOncloseHandler: { value: () => "own-close", configurable: true },
    __moliMessagePortEventListeners: { value: [], configurable: true }
  });
  Object.defineProperties(MessageChannel.prototype, {
    __moliMessageChannelPort1: { value: "proto-port1", configurable: true },
    __moliMessageChannelPort2: { value: "proto-port2", configurable: true }
  });
  Object.defineProperties(channel, {
    __moliMessageChannelPort1: { value: "own-port1", configurable: true },
    __moliMessageChannelPort2: { value: "own-port2", configurable: true }
  });
  standalone.onmessage = () => "real-message";
  standalone.onmessageerror = () => "real-error";
  standalone.onclose = () => "real-close";
  return JSON.stringify({
    constructorResult,
    standaloneTag: Object.prototype.toString.call(standalone),
    standaloneCtor: standalone.constructor && standalone.constructor.name,
    standaloneProtoCtor: Object.getPrototypeOf(standalone)?.constructor?.name ?? null,
    standaloneKeys: Object.keys(standalone).join(","),
    eventTargetMethodsInherited: ["addEventListener", "removeEventListener", "dispatchEvent"].every(name =>
      !Object.hasOwn(MessagePort.prototype, name) && standalone[name] === EventTarget.prototype[name]),
    messagePortMethods: [
      methodDescriptor(MessagePort.prototype, "postMessage"),
      methodDescriptor(MessagePort.prototype, "start"),
      methodDescriptor(MessagePort.prototype, "close"),
      methodDescriptor(EventTarget.prototype, "addEventListener"),
      methodDescriptor(EventTarget.prototype, "removeEventListener")
    ],
    messagePortAccessors: [
      accessorDescriptor(MessagePort.prototype, "onmessage"),
      accessorDescriptor(MessagePort.prototype, "onmessageerror"),
      accessorDescriptor(MessagePort.prototype, "onclose")
    ],
    messageChannelAccessors: [
      accessorDescriptor(MessageChannel.prototype, "port1"),
      accessorDescriptor(MessageChannel.prototype, "port2")
    ],
    messagePortOwnSlots,
    messageChannelOwnSlots,
    standaloneOnmessage: typeof standalone.onmessage,
    standaloneOnmessageIsSpoof: standalone.onmessage === standalone.__lmMessagePortOnmessageHandler,
    standaloneOnmessageerror: typeof standalone.onmessageerror,
    standaloneOnmessageerrorIsSpoof: standalone.onmessageerror === standalone.__lmMessagePortOnmessageerrorHandler,
    standaloneOnclose: typeof standalone.onclose,
    standaloneOncloseIsSpoof: standalone.onclose === standalone.__lmMessagePortOncloseHandler,
    portTag: Object.prototype.toString.call(channel.port1),
    portCtor: channel.port1.constructor && channel.port1.constructor.name,
    portKeys: Object.keys(channel.port1).join(","),
    portOnmessage: channel.port1.onmessage,
    channelKeys: Object.keys(channel).join(","),
    stablePortAccessor: channel.port1 === originalPort1 && channel.port2 === originalPort2,
    channelPortSpoofed: channel.port1 === channel.__moliMessageChannelPort1 ||
      channel.port2 === channel.__moliMessageChannelPort2
  });
})()
"#,
        )
        .expect("MessagePort surface probe should evaluate");

    assert_eq!(
        result,
        r#"{"constructorResult":"TypeError:true","standaloneTag":"[object MessagePort]","standaloneCtor":"MessagePort","standaloneProtoCtor":"MessagePort","standaloneKeys":"","eventTargetMethodsInherited":true,"messagePortMethods":["postMessage:function:postMessage:1:true:true:true","start:function:start:0:true:true:true","close:function:close:0:true:true:true","addEventListener:function:addEventListener:2:true:true:true","removeEventListener:function:removeEventListener:2:true:true:true"],"messagePortAccessors":["onmessage:function:get onmessage:0:true:function:true","onmessageerror:function:get onmessageerror:0:true:function:true","onclose:function:get onclose:0:true:function:true"],"messageChannelAccessors":["port1:function:get port1:0:true:undefined:true","port2:function:get port2:0:true:undefined:true"],"messagePortOwnSlots":[],"messageChannelOwnSlots":[],"standaloneOnmessage":"function","standaloneOnmessageIsSpoof":false,"standaloneOnmessageerror":"function","standaloneOnmessageerrorIsSpoof":false,"standaloneOnclose":"function","standaloneOncloseIsSpoof":false,"portTag":"[object MessagePort]","portCtor":"MessagePort","portKeys":"","portOnmessage":null,"channelKeys":"","stablePortAccessor":true,"channelPortSpoofed":false}"#
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_requires_message_argument() {
    let mut vm = new_storage_test_vm("https://window-post-message-required-argument.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const outcome = args => {
    try {
      postMessage(...args);
      return "ok";
    } catch (error) {
      return `${error.name}:${error instanceof TypeError}`;
    }
  };
  return [outcome([]), outcome([undefined])].join("|");
})()
"#,
        )
        .expect("Window.postMessage required argument conversion should evaluate");

    assert_eq!(result, "TypeError:true|ok");
    vm.close().unwrap();
}

#[test]
fn body_onmessageerror_content_attribute_reflects_window_handler() {
    let mut vm = new_storage_test_vm("https://body-window-messageerror-handler.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  globalThis.__messageErrorRuns = 0;
  const html = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || html.appendChild(document.createElement("body"));
  const initial = [body.onmessageerror, window.onmessageerror];
  body.setAttribute(
    "onmessageerror",
    "globalThis.__messageErrorRuns += 1;"
  );
  const compiled = body.onmessageerror;
  compiled();
  const reflected = window.onmessageerror === compiled;

  body.removeAttribute("onmessageerror");
  const removed = body.onmessageerror === null && window.onmessageerror === null;
  body.setAttribute(
    "onmessageerror",
    "globalThis.__messageErrorRuns += 10;"
  );
  window.dispatchEvent(new Event("messageerror"));

  return JSON.stringify({
    initial: initial.map(value => value === null),
    compiledType: typeof compiled,
    reflected,
    removed,
    runs: globalThis.__messageErrorRuns
  });
})()
"#,
        )
        .expect("body WindowEventHandlers onmessageerror probe should evaluate");

    assert_eq!(
        result,
        r#"{"initial":[true,true],"compiledType":"function","reflected":true,"removed":true,"runs":11}"#
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_dictionary_conversion_preserves_abrupt_completion() {
    let mut vm = new_storage_test_vm("https://window-message-conversion.test/");
    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = mode => {
    const log = [];
    const sentinel = {};
    const payload = { get value() { log.push('payload'); return 7; } };
    const dictionary = {
      get transfer() {
        log.push('transfer');
        if (mode === 'transfer') throw sentinel;
        if (mode === 'entry') return [17];
        if (mode === 'iterator') return {
          [Symbol.iterator]() {
            log.push('iterator');
            return { next() { log.push('next'); throw sentinel; } };
          }
        };
        return [];
      },
      get targetOrigin() {
        log.push('origin');
        if (mode === 'origin') throw sentinel;
        if (mode === 'string') return {
          toString() { log.push('string'); throw sentinel; }
        };
        return '*';
      }
    };
    let options = new Proxy(dictionary, {
      has() { log.push('has'); throw sentinel; }
    });
    if (mode === 'revoked') {
      const pair = Proxy.revocable(dictionary, {});
      pair.revoke();
      options = pair.proxy;
    }
    let error = null;
    let same = false;
    try { postMessage(payload, options); }
    catch (caught) {
      same = caught === sentinel;
      error = same ? 'sentinel' : caught.name;
    }
    return { mode, log, error, same };
  };
  return JSON.stringify([
    'valid', 'transfer', 'origin', 'iterator', 'entry', 'string', 'revoked'
  ].map(probe));
})()
"#,
        )
        .expect("Window postMessage dictionary conversion should evaluate");

    let result: serde_json::Value = serde_json::from_str(&result).expect("conversion results");
    assert_eq!(
        result,
        serde_json::json!([
            {"mode":"valid","log":["transfer","origin","payload"],"error":null,"same":false},
            {"mode":"transfer","log":["transfer"],"error":"sentinel","same":true},
            {"mode":"origin","log":["transfer","origin"],"error":"sentinel","same":true},
            {"mode":"iterator","log":["transfer","iterator","next"],"error":"sentinel","same":true},
            {"mode":"entry","log":["transfer"],"error":"TypeError","same":false},
            {"mode":"string","log":["transfer","origin","string"],"error":"sentinel","same":true},
            {"mode":"revoked","log":[],"error":"TypeError","same":false}
        ])
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_overloads_convert_only_the_selected_arguments() {
    let mut vm = new_storage_test_vm("https://window-message-overloads.test/");
    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = mode => {
    let clones = 0;
    let thirdReads = 0;
    const payload = { get value() { clones++; return 7; } };
    const unused = { get [Symbol.iterator]() { thirdReads++; throw new Error('unused'); } };
    let error = null;
    try {
      if (mode === 'null') postMessage(payload, null);
      else if (mode === 'undefined') postMessage(payload, undefined);
      else if (mode === 'omitted') postMessage(payload);
      else if (mode === 'third') postMessage(payload, {}, unused);
      else if (mode === 'third-null') postMessage(payload, null, unused);
      else if (mode === 'third-undefined') postMessage(payload, undefined, unused);
      else if (mode === 'legacy-object') postMessage(payload, {
        toString() { return '*'; },
        get targetOrigin() { throw new Error('unselected dictionary'); },
        get transfer() { throw new Error('unselected dictionary'); }
      }, []);
      else if (mode === 'entry') postMessage(payload, '*', [17]);
      else postMessage(payload, Symbol('origin'));
    } catch (caught) { error = caught.name; }
    return { mode, clones, thirdReads, error };
  };
  return JSON.stringify([
    'null','undefined','omitted','third','third-null','third-undefined',
    'legacy-object','entry','symbol'
  ].map(probe));
})()
"#,
        )
        .expect("Window postMessage overload conversion should evaluate");

    let result: serde_json::Value = serde_json::from_str(&result).expect("overload results");
    assert_eq!(
        result,
        serde_json::json!([
            {"mode":"null","clones":1,"thirdReads":0,"error":null},
            {"mode":"undefined","clones":1,"thirdReads":0,"error":null},
            {"mode":"omitted","clones":1,"thirdReads":0,"error":null},
            {"mode":"third","clones":0,"thirdReads":1,"error":"Error"},
            {"mode":"third-null","clones":0,"thirdReads":1,"error":"Error"},
            {"mode":"third-undefined","clones":0,"thirdReads":1,"error":"Error"},
            {"mode":"legacy-object","clones":1,"thirdReads":0,"error":null},
            {"mode":"entry","clones":0,"thirdReads":0,"error":"TypeError"},
            {"mode":"symbol","clones":0,"thirdReads":0,"error":"TypeError"}
        ])
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_serializes_before_target_origin_validation() {
    let mut vm = new_storage_test_vm("https://window-message-prepare.test/");
    let result = vm
        .eval_json(
            r#"
(() => {
  const rows = [];
  for (const mode of ['throw', 'uncloneable', 'transfer', 'undefined']) {
    const marker = {};
    const buffer = new ArrayBuffer(8);
    const channel = new MessageChannel();
    let clones = 0;
    const payload = {get value() {
      clones++;
      if (mode === 'throw') throw marker;
      return mode === 'uncloneable' ? () => {} : 7;
    }};
    let error = null, same = false;
    try {
      if (mode === 'undefined') postMessage(payload, undefined, undefined);
      else postMessage(payload, 'not a URL', mode === 'transfer' ? [channel.port2, buffer] : []);
    } catch (caught) { same = caught === marker; error = same ? 'marker' : caught.name; }
    let portUsable = false;
    try {
      const moved = structuredClone(channel.port2, {transfer: [channel.port2]});
      moved.close(); portUsable = true;
    } catch (_) {}
    rows.push({mode, clones, error, same, bytes: buffer.byteLength, portUsable});
    channel.port1.close(); channel.port2.close();
  }
  return JSON.stringify(rows);
})()
"#,
        )
        .expect("Window message preparation should evaluate");
    let result: serde_json::Value = serde_json::from_str(&result).expect("preparation results");
    assert_eq!(
        result,
        serde_json::json!([
            {"mode":"throw","clones":1,"error":"marker","same":true,"bytes":8,"portUsable":true},
            {"mode":"uncloneable","clones":1,"error":"DataCloneError","same":false,"bytes":8,"portUsable":true},
            {"mode":"transfer","clones":1,"error":"SyntaxError","same":false,"bytes":0,"portUsable":true},
            {"mode":"undefined","clones":1,"error":"SyntaxError","same":false,"bytes":8,"portUsable":true}
        ])
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_validates_all_ports_after_buffer_transfer() {
    let mut vm = new_storage_test_vm("https://window-message-port-commit.test/");
    let result = vm.eval_json(r#"
(() => {
  const rows = [];
  for (const mode of ['port', 'buffer']) for (const bufferFirst of [false, true]) {
    const first = new MessageChannel(), second = new MessageChannel();
    const buffer = new ArrayBuffer(8);
    const payload = {get value() {
      if (mode === 'port') {
        const moved = structuredClone(second.port2, {transfer: [second.port2]});
        moved.close();
      } else structuredClone(buffer, {transfer: [buffer]});
      return 7;
    }};
    const transfers = bufferFirst ? [buffer, first.port2, second.port2] : [first.port2, second.port2, buffer];
    let error = null;
    try { postMessage(payload, '*', transfers); } catch (caught) { error = caught.name; }
    const usable = port => {
      try { const moved = structuredClone(port, {transfer: [port]}); moved.close(); return true; }
      catch (_) { return false; }
    };
    rows.push({mode, bufferFirst, error, bytes: buffer.byteLength,
               first: usable(first.port2), second: usable(second.port2)});
    for (const port of [first.port1, first.port2, second.port1, second.port2]) port.close();
  }
  return JSON.stringify(rows);
})()
"#).expect("Window port commit should evaluate");
    let result: serde_json::Value = serde_json::from_str(&result).expect("port commit results");
    assert_eq!(
        result,
        serde_json::json!([
            {"mode":"port","bufferFirst":false,"error":"DataCloneError","bytes":0,"first":true,"second":false},
            {"mode":"port","bufferFirst":true,"error":"DataCloneError","bytes":0,"first":true,"second":false},
            {"mode":"buffer","bufferFirst":false,"error":"DataCloneError","bytes":0,"first":true,"second":true},
            {"mode":"buffer","bufferFirst":true,"error":"DataCloneError","bytes":0,"first":true,"second":true}
        ])
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_legacy_transfer_argument_must_be_iterable() {
    let mut vm = new_storage_test_vm("https://message-transfer-validation.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = value => {
    try {
      postMessage("", "*", value);
      return "no-throw";
    } catch (error) {
      return `${error.name}:${error instanceof TypeError}`;
    }
  };
  const channel = new MessageChannel();
  channel[0] = channel.port1;
  channel[1] = channel.port2;
  channel.length = 2;
  return [
    probe(null),
    probe(undefined),
    probe(1),
    probe({length: 1}),
    probe(channel)
  ].join("|");
})()
"#,
        )
        .expect("window postMessage transfer validation should evaluate");

    assert_eq!(
        result,
        "TypeError:true|no-throw|TypeError:true|TypeError:true|TypeError:true"
    );
    vm.close().unwrap();
}

#[test]
fn window_post_message_options_transfer_null_throws_type_error() {
    let mut vm = new_storage_test_vm("https://window-post-message-options.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const outcome = options => {
    try {
      postMessage("payload", options);
      return "ok";
    } catch (error) {
      return `${error.name}:${error instanceof TypeError}`;
    }
  };
  const arrayFrom = Array.from;
  Array.from = () => { throw new Error("postMessage transfer must not use Array.from"); };
  const iterableOutcome = outcome({
    transfer: {
      *[Symbol.iterator]() {}
    }
  });
  Array.from = arrayFrom;
  return [
    outcome({}),
    outcome({ transfer: undefined }),
    outcome({ transfer: null }),
    iterableOutcome
  ].join("|");
})()
"#,
        )
        .expect("Window.postMessage options transfer conversion should evaluate");

    assert_eq!(result, "ok|ok|TypeError:true|ok");
    vm.close().unwrap();
}

#[test]
fn window_post_message_wasm_memory_buffer_transfer_throws_type_error() {
    let mut vm = new_storage_test_vm("https://wasm-memory-transfer-validation.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const buffer = new WebAssembly.Memory({ initial: 1 }).buffer;
  try {
    postMessage("payload", "*", [buffer]);
    return "no-throw";
  } catch (error) {
    return `${error.name}:${error instanceof TypeError}:${error instanceof DOMException}`;
  }
})()
"#,
        )
        .expect("wasm memory buffer transfer validation should evaluate");

    assert_eq!(result, "TypeError:true:false");
    vm.close().unwrap();
}

#[test]
fn selection_range_methods_require_actual_range_objects() {
    let mut vm = new_storage_test_vm("https://selection-range-brand.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);
              const selection = getSelection();
              const range = document.createRange();
              range.setStart(text, 1);
              range.setEnd(text, 3);
              const equivalentRange = document.createRange();
              equivalentRange.setStart(text, 1);
              equivalentRange.setEnd(text, 3);
              const probe = callback => {
                try {
                  callback();
                  return "no-throw";
                } catch (error) {
                  return error && error.name;
                }
              };
              const addSelection = probe(() => selection.addRange(selection));
              const addPlainObject = probe(() => selection.addRange({}));
              selection.addRange(range);
              const removeSelection = probe(() => selection.removeRange(selection));
              const removeEquivalent = probe(() => selection.removeRange(equivalentRange));
              const rangeStillSelected = selection.rangeCount;
              selection.removeRange(range);
              return [
                addSelection,
                addPlainObject,
                removeSelection,
                removeEquivalent,
                rangeStillSelected,
                selection.rangeCount,
                selection.anchorNode === null,
                selection.focusNode === null
              ].join("|");
            })()
            "#,
        )
        .expect("Selection Range argument brand checks should evaluate");

    assert_eq!(
        result,
        "TypeError|TypeError|TypeError|NotFoundError|1|0|true|true"
    );
    vm.close().unwrap();
}

#[test]
fn selection_empty_state_operations_throw_invalid_state_error() {
    let mut vm = new_storage_test_vm("https://selection-empty-state.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const selection = getSelection();
              selection.removeAllRanges();
              const div = document.createElement("div");
              (document.body || document.documentElement || document).appendChild(div);
              const probe = callback => {
                try {
                  callback();
                  return "no-throw";
                } catch (error) {
                  return `${error && error.name}:${error && error.code}:${error instanceof DOMException}`;
                }
              };
              return [
                probe(() => selection.collapseToStart()),
                probe(() => selection.collapseToEnd()),
                probe(() => selection.extend(div))
              ].join("|");
            })()
            "#,
        )
        .expect("empty Selection operation checks should evaluate");

    assert_eq!(
        result,
        "InvalidStateError:11:true|InvalidStateError:11:true|InvalidStateError:11:true"
    );
    vm.close().unwrap();
}

#[test]
fn selection_add_range_ignores_detached_and_foreign_ranges() {
    let mut vm = new_storage_test_vm("https://selection-add-range-root.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const selection = getSelection();
              selection.removeAllRanges();

              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);

              const detachedText = document.createTextNode("detached");
              const detachedRange = document.createRange();
              detachedRange.setStart(detachedText, 1);
              detachedRange.setEnd(detachedText, 3);
              selection.addRange(detachedRange);
              const detachedState = [
                selection.rangeCount,
                selection.anchorNode === null,
                detachedRange.startContainer === detachedText,
                detachedRange.startOffset,
                detachedRange.endContainer === detachedText,
                detachedRange.endOffset
              ].join(":");

              const foreignDocument = document.implementation.createHTMLDocument("");
              const foreignText = foreignDocument.createTextNode("foreign");
              foreignDocument.body.appendChild(foreignText);
              const foreignRange = foreignDocument.createRange();
              foreignRange.setStart(foreignText, 1);
              foreignRange.setEnd(foreignText, 4);
              selection.addRange(foreignRange);
              const foreignState = [
                selection.rangeCount,
                selection.anchorNode === null,
                foreignRange.startContainer === foreignText,
                foreignRange.startOffset,
                foreignRange.endContainer === foreignText,
                foreignRange.endOffset
              ].join(":");

              const selectedRange = document.createRange();
              selectedRange.setStart(text, 1);
              selectedRange.setEnd(text, 3);
              selection.addRange(selectedRange);
              const selectedBefore = selection.getRangeAt(0);
              selection.addRange(detachedRange);
              const secondDetachedState = [
                selection.rangeCount,
                selection.getRangeAt(0) === selectedBefore,
                selection.anchorNode === text,
                selection.anchorOffset,
                selection.focusNode === text,
                selection.focusOffset
              ].join(":");

              const iframe = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(iframe);
              const childSelection = iframe.contentWindow.getSelection();
              const childOriginalSelection = childSelection;
              const childText = iframe.contentDocument.createTextNode("child");
              iframe.contentDocument.body.appendChild(childText);
              const childRange = iframe.contentDocument.createRange();
              childRange.selectNodeContents(iframe.contentDocument.body);
              childSelection.removeAllRanges();
              childSelection.addRange(childRange);
              const childSelectedRange = (() => {
                try {
                  return childSelection.getRangeAt(0);
                } catch (error) {
                  return error && error.name;
                }
              })();
              const childState = [
                iframe.contentWindow.getSelection() === childOriginalSelection,
                childSelection.rangeCount,
                childSelectedRange === childRange ? "same" : String(childSelectedRange),
                childSelection.anchorNode === iframe.contentDocument.body,
                childSelection.anchorOffset,
                childSelection.focusNode === iframe.contentDocument.body,
                childSelection.focusOffset
              ].join(":");

              return `${detachedState}|${foreignState}|${secondDetachedState}|${childState}`;
            })()
            "#,
        )
        .expect("Selection.addRange root checks should evaluate");

    assert_eq!(
        result,
        "0:true:true:1:true:3|0:true:true:1:true:4|1:true:true:1:true:3|true:1:same:true:0:true:1"
    );
    vm.close().unwrap();
}

#[test]
fn selection_get_composed_ranges_rescopes_shadow_boundaries() {
    let mut vm = new_storage_html_test_vm("https://selection-composed-ranges.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const start = document.createElement("span");
              start.id = "start";
              start.textContent = "Start";
              const host = document.createElement("div");
              const end = document.createElement("span");
              end.id = "end";
              end.textContent = "End";
              const container = document.body || document.documentElement || document;
              container.appendChild(start);
              container.appendChild(host);
              container.appendChild(end);

              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = '<span id="inner1">Inner1</span><span id="inner2">Inner2</span>';
              const inner2 = root.getElementById("inner2");
              const selection = getSelection();
              selection.removeAllRanges();
              selection.setBaseAndExtent(start.firstChild, 3, inner2.firstChild, 3);

              const exposed = selection.getComposedRanges({ shadowRoots: [root] })[0];
              const rescoped = selection.getComposedRanges()[0];
              return [
                typeof selection.getComposedRanges,
                selection.rangeCount,
                selection.isCollapsed,
                exposed instanceof StaticRange,
                exposed.startContainer === start.firstChild,
                exposed.startOffset,
                exposed.endContainer === inner2.firstChild,
                exposed.endOffset,
                rescoped.startContainer === start.firstChild,
                rescoped.startOffset,
                rescoped.endContainer === host.parentNode,
                rescoped.endOffset,
                Array.isArray(selection.getComposedRanges())
              ].join("|");
            })()
            "#,
        )
        .expect("Selection.getComposedRanges shadow rescope checks should evaluate");

    assert_eq!(
        result,
        "function|1|true|true|true|3|true|3|true|3|true|2|true"
    );
    vm.close().unwrap();
}

#[test]
fn selection_get_composed_ranges_static_range_init_ignores_prototype_setters() {
    let mut vm = new_storage_html_test_vm("https://selection-composed-ranges-init.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const setterHits = [];
              for (const name of ["startContainer", "startOffset", "endContainer", "endOffset"]) {
                Object.defineProperty(Object.prototype, name, {
                  configurable: true,
                  get() { return undefined; },
                  set(value) {
                    const receiverKind = this instanceof StaticRange ? "range" : "plain";
                    setterHits.push(`${receiverKind}:${name}`);
                    Object.defineProperty(this, name, {
                      configurable: true,
                      enumerable: true,
                      writable: true,
                      value
                    });
                  }
                });
              }

              const start = document.createElement("span");
              start.textContent = "Start";
              const host = document.createElement("div");
              const container = document.body || document.documentElement || document;
              container.appendChild(start);
              container.appendChild(host);
              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = '<span id="inner">Inner</span>';
              const inner = root.getElementById("inner");
              const selection = getSelection();
              selection.removeAllRanges();
              selection.setBaseAndExtent(start.firstChild, 2, inner.firstChild, 4);

              const exposed = selection.getComposedRanges({ shadowRoots: [root] })[0];
              const rescoped = selection.getComposedRanges()[0];
              return JSON.stringify({
                exposed: [
                  exposed instanceof StaticRange,
                  exposed.startContainer === start.firstChild,
                  exposed.startOffset,
                  exposed.endContainer === inner.firstChild,
                  exposed.endOffset
                ],
                rescoped: [
                  rescoped instanceof StaticRange,
                  rescoped.startContainer === start.firstChild,
                  rescoped.startOffset,
                  rescoped.endContainer === host.parentNode,
                  rescoped.endOffset
                ],
                plainSetterHits: setterHits.filter(hit => hit.startsWith("plain:"))
              });
            })()
            "#,
        )
        .expect("Selection.getComposedRanges StaticRange init setter probe should evaluate");

    assert_eq!(
        result,
        r#"{"exposed":[true,true,2,true,4],"rescoped":[true,true,2,true,2],"plainSetterHits":[]}"#
    );
    vm.close().unwrap();
}

#[test]
fn selection_get_range_at_returns_shadow_collapsed_range_for_cross_root_selection() {
    let mut vm = new_storage_html_test_vm("https://selection-cross-root-range-at.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const start = document.createElement("span");
              start.textContent = "Start";
              const host = document.createElement("div");
              const container = document.body || document.documentElement || document;
              container.appendChild(start);
              container.appendChild(host);

              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = '<span id="inner1">Inner1</span><span id="inner2">Inner2</span>';
              const inner1 = root.getElementById("inner1");
              const inner2 = root.getElementById("inner2");
              const selection = getSelection();
              selection.removeAllRanges();
              selection.setBaseAndExtent(start.firstChild, 3, inner2.firstChild, 3);

              const composed = selection.getComposedRanges({ shadowRoots: [root] })[0];
              const range = selection.getRangeAt(0);
              return [
                selection.isCollapsed,
                selection.anchorNode === inner2.firstChild,
                selection.anchorOffset,
                composed.startContainer === start.firstChild,
                composed.startOffset,
                composed.endContainer === inner2.firstChild,
                composed.endOffset,
                range.collapsed,
                range.startContainer === inner2.firstChild,
                range.startOffset,
                range.endContainer === inner2.firstChild,
                range.endOffset,
                range.isPointInRange(inner1, 0),
                range.comparePoint(inner1, 0)
              ].join("|");
            })()
            "#,
        )
        .expect("cross-root Selection.getRangeAt probe should evaluate");

    assert_eq!(
        result,
        "true|true|3|true|3|true|3|true|true|3|true|3|false|-1"
    );
    vm.close().unwrap();
}

#[test]
fn selection_cross_root_set_base_and_extent_collapses_legacy_to_focus() {
    let mut vm = new_storage_test_vm("https://selection-cross-root-collapse.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const container = document.createElement("div");
              const host = document.createElement("div");
              const outText = document.createElement("p");
              outText.textContent = "Outside shadow tree.";
              const host2 = document.createElement("div");
              container.appendChild(host);
              container.appendChild(outText);
              container.appendChild(host2);
              (document.body || document.documentElement || document).appendChild(container);

              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = "<p>Inside shadow tree 1.</p>";
              const root2 = host2.attachShadow({ mode: "open" });
              root2.innerHTML = "<p>Inside shadow tree 2.</p>";
              const inText = root.querySelector("p").firstChild;
              const inText2 = root2.querySelector("p").firstChild;
              const out = outText.firstChild;
              const selection = getSelection();
              const roots = { shadowRoots: [root, root2] };
              const records = [];
              const label = node =>
                node === inText ? "in1" :
                node === inText2 ? "in2" :
                node === out ? "out" :
                node === null ? "null" : "other";
              const state = name => {
                const composed = selection.getComposedRanges(roots)[0];
                records.push([
                  name,
                  selection.isCollapsed,
                  label(selection.anchorNode),
                  selection.anchorOffset,
                  label(selection.focusNode),
                  selection.focusOffset,
                  composed.collapsed,
                  label(composed.startContainer),
                  composed.startOffset,
                  label(composed.endContainer),
                  composed.endOffset
                ].join(":"));
              };

              selection.setBaseAndExtent(inText, 0, out, 1);
              state("shadow-to-light");
              selection.setBaseAndExtent(inText, 0, inText2, 1);
              state("shadow-to-shadow");
              selection.setBaseAndExtent(out, 1, inText, 0);
              state("light-to-shadow-backward");
              return records.join("|");
            })()
            "#,
        )
        .expect("cross-root Selection.setBaseAndExtent collapse probe should evaluate");

    assert_eq!(
        result,
        "shadow-to-light:true:out:1:out:1:false:in1:0:out:1|shadow-to-shadow:true:in2:1:in2:1:false:in1:0:in2:1|light-to-shadow-backward:true:out:1:out:1:false:in1:0:out:1"
    );
    vm.close().unwrap();
}

#[test]
fn selection_set_base_and_extent_to_earlier_shadow_root_collapses_to_anchor() {
    let mut vm = new_storage_html_test_vm("https://selection-cross-root-backward-collapse.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const anchor = document.createElement("div");
              const parent = document.body || document.documentElement || document;
              parent.appendChild(host);
              parent.appendChild(anchor);
              const root = host.attachShadow({ mode: "open" });
              root.textContent = "A";

              const selection = getSelection();
              selection.setBaseAndExtent(anchor, 0, root, 0);

              return [
                selection.anchorNode === anchor,
                selection.anchorOffset,
                selection.focusNode === anchor,
                selection.focusOffset,
                selection.isCollapsed,
                selection.getRangeAt(0).startContainer === anchor,
                selection.getRangeAt(0).startOffset,
                selection.getRangeAt(0).endContainer === anchor,
                selection.getRangeAt(0).endOffset
              ].join(":");
            })()
            "#,
        )
        .expect("cross-root backward Selection.setBaseAndExtent probe should evaluate");

    assert_eq!(result, "true:0:true:0:true:true:0:true:0");
    vm.close().unwrap();
}

#[test]
fn selection_set_base_and_extent_orders_descendant_boundary_before_ancestor_after_child() {
    let mut vm = new_storage_test_vm("https://selection-ancestor-boundary-order.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const parent = document.createElement("div");
              parent.innerHTML = "<span><b></b></span>";
              (document.body || document.documentElement || document).appendChild(parent);
              const span = parent.firstChild;
              const child = span.firstChild;
              const selection = getSelection();
              const record = label => {
                const range = selection.getRangeAt(0);
                return [
                  label,
                  range.startContainer === child,
                  range.startOffset,
                  range.endContainer === span,
                  range.endOffset,
                ].join(":");
              };
              selection.setBaseAndExtent(child, 0, span, 1);
              const forward = record("forward");
              selection.setBaseAndExtent(span, 1, child, 0);
              const backward = record("backward");
              return `${forward}|${backward}`;
            })()
            "#,
        )
        .expect("Selection.setBaseAndExtent descendant/ancestor order probe should evaluate");

    assert_eq!(result, "forward:true:0:true:1|backward:true:0:true:1");
    vm.close().unwrap();
}

#[test]
fn selection_get_composed_ranges_orders_slotted_boundary_like_chromium() {
    let mut vm = new_storage_test_vm("https://selection-composed-ranges-slot.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const container = document.createElement("div");
              const host = document.createElement("div");
              host.textContent = "Second";
              container.appendChild(host);
              (document.body || document.documentElement || document).appendChild(container);

              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = 'First <slot></slot> Third';
              const second = host.firstChild;
              const third = root.querySelector("slot").nextSibling;
              const selection = getSelection();

              selection.removeAllRanges();
              selection.setBaseAndExtent(second, 3, third, 4);
              const rescoped = selection.getComposedRanges()[0];
              const exposed = selection.getComposedRanges({ shadowRoots: [root] })[0];

              selection.setBaseAndExtent(third, 4, second, 3);
              const reversed = selection.getComposedRanges({ shadowRoots: [root] })[0];

              return [
                selection.isCollapsed,
                selection.anchorNode === second,
                selection.anchorOffset,
                selection.focusNode === second,
                selection.focusOffset,
                rescoped.startContainer === container,
                rescoped.startOffset,
                rescoped.endContainer === second,
                rescoped.endOffset,
                exposed.startContainer === third,
                exposed.startOffset,
                exposed.endContainer === second,
                exposed.endOffset,
                reversed.startContainer === third,
                reversed.startOffset,
                reversed.endContainer === second,
                reversed.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("Selection.getComposedRanges slot ordering checks should evaluate");

    assert_eq!(
        result,
        "true|true|3|true|3|true|0|true|3|true|4|true|3|true|4|true|3"
    );
    vm.close().unwrap();
}

#[test]
fn selection_get_composed_ranges_tracks_associated_range_updates() {
    let mut vm = new_storage_html_test_vm("https://selection-composed-range-update.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const container = document.body || document.documentElement || document;
              const light = document.createElement("div");
              light.textContent = "Start outside shadow DOM";
              const outerHost = document.createElement("div");
              outerHost.textContent = "outerHost";
              const lightEnd = document.createElement("div");
              lightEnd.textContent = "End outside shadow DOM";
              container.appendChild(light);
              container.appendChild(outerHost);
              container.appendChild(lightEnd);

              const outerRoot = outerHost.attachShadow({ mode: "open" });
              outerRoot.appendChild(document.createElement("slot"));
              const innerHost = document.createElement("div");
              innerHost.textContent = "innerHost";
              outerRoot.appendChild(innerHost);
              const innerRoot = innerHost.attachShadow({ mode: "open" });
              innerRoot.appendChild(document.createElement("slot"));

              const selection = getSelection();
              const lightText = light.firstChild;
              const lightEndText = lightEnd.firstChild;
              const innerText = innerHost.firstChild;
              const roots = { shadowRoots: [outerRoot, innerRoot] };
              const records = [];
              const thrown = (fn) => {
                try { fn(); return false; } catch (_) { return true; }
              };
              const state = (label, liveRange) => {
                const ranges = selection.getComposedRanges(roots);
                const composed = ranges[0];
                records.push([
                  label,
                  liveRange.collapsed,
                  liveRange.startContainer === innerText ? "inner" :
                    liveRange.startContainer === lightText ? "light" :
                    liveRange.startContainer === lightEndText ? "end" :
                    liveRange.startContainer === outerRoot ? "outerRoot" : "other",
                  liveRange.startOffset,
                  selection.isCollapsed,
                  selection.anchorNode === innerText ? "inner" :
                    selection.anchorNode === lightText ? "light" :
                    selection.anchorNode === lightEndText ? "end" :
                    selection.anchorNode === outerRoot ? "outerRoot" :
                    selection.anchorNode === null ? "null" : "other",
                  selection.anchorOffset,
                  ranges.length,
                  composed ? (
                    (composed.startContainer === innerText ? "inner" :
                     composed.startContainer === lightText ? "light" :
                     composed.startContainer === lightEndText ? "end" :
                     composed.startContainer === outerRoot ? "outerRoot" :
                     composed.startContainer === document ? "document" : "other") +
                    ":" + composed.startOffset + ">" +
                    (composed.endContainer === innerText ? "inner" :
                     composed.endContainer === lightText ? "light" :
                     composed.endContainer === lightEndText ? "end" :
                     composed.endContainer === outerRoot ? "outerRoot" :
                     composed.endContainer === document ? "document" : "other") +
                    ":" + composed.endOffset
                  ) : "none"
                ].join(":"));
              };

              selection.setBaseAndExtent(lightText, 10, innerText, 5);
              records.push("cross-getRangeAt:" + (() => {
                const range = selection.getRangeAt(0);
                return [
                  range.collapsed,
                  range.startContainer === innerText ? "inner" :
                    range.startContainer === lightText ? "light" :
                    range.startContainer === lightEndText ? "end" :
                    range.startContainer === outerRoot ? "outerRoot" : "other",
                  range.startOffset,
                  range.endContainer === innerText ? "inner" :
                    range.endContainer === lightText ? "light" :
                    range.endContainer === lightEndText ? "end" :
                    range.endContainer === outerRoot ? "outerRoot" : "other",
                  range.endOffset
                ].join(":");
              })());

              selection.setBaseAndExtent(lightText, 10, lightText, 20);
              let liveRange = selection.getRangeAt(0);
              liveRange.setEnd(innerText, 5);
              state("setEnd-cross-keeps-composed-start", liveRange);

              selection.setBaseAndExtent(lightEndText, 10, lightEndText, 20);
              liveRange = selection.getRangeAt(0);
              liveRange.setStart(innerText, 5);
              state("setStart-cross-keeps-composed-end", liveRange);

              selection.setBaseAndExtent(lightText, 10, lightText, 20);
              liveRange = selection.getRangeAt(0);
              liveRange.setStart(innerText, 5);
              state("setStart-cross-collapses-composed", liveRange);

              selection.setBaseAndExtent(lightText, 10, lightEndText, 20);
              liveRange = selection.getRangeAt(0);
              liveRange.selectNode(innerHost);
              state("selectNode-syncs-all", liveRange);

              selection.setBaseAndExtent(lightText, 10, lightEndText, 20);
              liveRange = selection.getRangeAt(0);
              liveRange.collapse();
              state("collapse-syncs-all", liveRange);

              selection.removeAllRanges();
              liveRange = document.createRange();
              selection.addRange(liveRange);
              liveRange.setEnd(innerText, 5);
              state("addRange-before-setEnd", liveRange);
              liveRange.setStart(lightText, 10);
              state("setStart-after-addRange-setEnd", liveRange);

              selection.setBaseAndExtent(lightText, 10, lightEndText, 20);
              liveRange = selection.getRangeAt(0);
              const detached = document.createElement("span");
              liveRange.setStart(detached, 0);
              records.push([
                "detached-clears-selection",
                liveRange.collapsed,
                selection.rangeCount,
                selection.anchorNode === null,
                selection.getComposedRanges(roots).length,
                thrown(() => selection.getRangeAt(0))
              ].join(":"));

              return records.join("|");
            })()
            "#,
        )
        .expect("Selection.getComposedRanges associated Range updates should evaluate");

    assert_eq!(
        result,
        "cross-getRangeAt:true:inner:5:inner:5|setEnd-cross-keeps-composed-start:true:inner:5:true:inner:5:1:light:10>inner:5|setStart-cross-keeps-composed-end:true:inner:5:true:inner:5:1:inner:5>end:20|setStart-cross-collapses-composed:true:inner:5:true:inner:5:1:inner:5>inner:5|selectNode-syncs-all:false:outerRoot:1:false:outerRoot:1:1:outerRoot:1>outerRoot:2|collapse-syncs-all:true:end:20:true:end:20:1:end:20>end:20|addRange-before-setEnd:true:inner:5:true:inner:5:1:document:0>inner:5|setStart-after-addRange-setEnd:true:light:10:true:light:10:1:light:10>inner:5|detached-clears-selection:true:0:true:0:true"
    );
    vm.close().unwrap();
}

#[test]
fn selection_get_composed_ranges_rescopes_after_dom_removals() {
    let mut vm = new_storage_test_vm("https://selection-composed-dom-removal.test/");

    let result = vm
        .eval_json(
            r##"
            (() => {
              const sel = getSelection();
              const container = document.createElement("div");
              (document.body || document.documentElement || document).appendChild(container);
              const failures = [];
              const expectBoundary = (name, range, side, node, offset) => {
                const actualNode = range[`${side}Container`];
                const actualOffset = range[`${side}Offset`];
                if (actualNode !== node || actualOffset !== offset) {
                  failures.push(`${name}:${side}:${actualNode?.nodeName}:${actualOffset}`);
                }
              };
              const composed = (...roots) =>
                sel.getComposedRanges({ shadowRoots: roots })[0];
              const reset = (html) => {
                sel.removeAllRanges();
                container.innerHTML = html;
              };

              for (const mode of ["open", "closed"]) {
                reset('a<div id="host"></div>b');
                let host = container.querySelector("#host");
                let root = host.attachShadow({ mode });
                root.innerHTML = "hello, world";
                sel.setBaseAndExtent(root.firstChild, 7, container, 2);
                host.remove();
                let range = composed(root);
                expectBoundary(`${mode}:host-remove`, range, "start", container, 1);
                expectBoundary(`${mode}:host-remove`, range, "end", container, 1);

                reset('<div id="wrapper">a<div id="host"></div>b</div>');
                const wrapper = container.querySelector("#wrapper");
                host = container.querySelector("#host");
                root = host.attachShadow({ mode });
                root.innerHTML = "hello, world";
                sel.setBaseAndExtent(root.firstChild, 4, root.firstChild, 7);
                wrapper.remove();
                range = composed(root);
                expectBoundary(`${mode}:wrapper-remove`, range, "start", container, 0);
                expectBoundary(`${mode}:wrapper-remove`, range, "end", container, 0);

                reset('<div id="hello">Hello,</div><div id="world"> World</div>');
                const hello = container.querySelector("#hello");
                const world = container.querySelector("#world");
                sel.setBaseAndExtent(hello.firstChild, 1, world.firstChild, 3);
                hello.firstChild.remove();
                range = sel.getComposedRanges()[0];
                expectBoundary(`${mode}:light-text-remove`, range, "start", hello, 0);
                expectBoundary(`${mode}:light-text-remove`, range, "end", world.firstChild, 3);

                reset('a<div id="host"></div>b');
                host = container.querySelector("#host");
                root = host.attachShadow({ mode });
                root.innerHTML = "hello, world";
                sel.setBaseAndExtent(root.firstChild, 7, container, 2);
                root.innerHTML = "";
                range = composed(root);
                expectBoundary(`${mode}:shadow-content-clear`, range, "start", root, 0);
                expectBoundary(`${mode}:shadow-content-clear`, range, "end", container, 2);

                reset('a<div id="outerhost"></div>b');
                const outerHost = container.querySelector("#outerhost");
                const outerRoot = outerHost.attachShadow({ mode });
                outerRoot.innerHTML = 'c<div id="innerHost"></div>d';
                const innerHost = outerRoot.querySelector("#innerHost");
                const innerRoot = innerHost.attachShadow({ mode });
                innerRoot.innerHTML = "hello, world";
                sel.setBaseAndExtent(container.firstChild, 0, innerRoot.firstChild, 4);
                outerHost.remove();
                range = composed(innerRoot, outerRoot);
                expectBoundary(`${mode}:outer-host-remove`, range, "start", container.firstChild, 0);
                expectBoundary(`${mode}:outer-host-remove`, range, "end", container, 1);
              }

              reset([
                '<div id=host>',
                '<div id=div1 slot=slot2>slotted content 1</div>',
                '<div id=div2 slot=slot1>slotted content 2</div>',
                '</div>'
              ].join(""));
              const host = container.querySelector("#host");
              const div1 = container.querySelector("#div1");
              const div2 = container.querySelector("#div2");
              const shadowRoot = host.attachShadow({ mode: "open" });
              shadowRoot.innerHTML = [
                '<span>before</span>',
                '<slot name=slot1></slot>',
                '<span>between</span>',
                '<slot name=slot2></slot>',
                '<span>after</span>',
              ].join("");
              sel.setBaseAndExtent(div1.firstChild, 2, div2.firstChild, 2);
              div1.remove();
              const range = composed(shadowRoot);
              expectBoundary("slot-start-remove", range, "start", host, 0);
              expectBoundary("slot-start-remove", range, "end", div2.firstChild, 2);

              return failures.join("|") || "ok";
            })()
            "##,
        )
        .expect("Selection.getComposedRanges removal rescope checks should evaluate");

    assert_eq!(result, "ok");
    vm.close().unwrap();
}

#[test]
fn document_get_selection_uses_associated_window_selection() {
    let mut vm = new_storage_test_vm("https://document-get-selection.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const topWindowSelection = window.getSelection();
              const topDocumentSelection = document.getSelection();
              const internalSlotName = "__moliWindowSelection";
              const topWindowInternalBefore = Object.getOwnPropertyNames(window)
                .includes(internalSlotName);
              window[internalSlotName] = "top-spoof";

              const htmlDocument = document.implementation.createHTMLDocument("");
              const xmlDocument = document.implementation.createDocument(null, "", null);

              const iframe = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(iframe);
              const childWindowSelection = iframe.contentWindow.getSelection();
              const childDocumentSelection = iframe.contentDocument.getSelection();
              const childWindowInternalBefore = Object.getOwnPropertyNames(iframe.contentWindow)
                .includes(internalSlotName);
              iframe.contentWindow[internalSlotName] = "child-spoof";

              return [
                topDocumentSelection === topWindowSelection,
                topWindowSelection === window.getSelection(),
                window[internalSlotName] === "top-spoof",
                topWindowInternalBefore,
                topDocumentSelection instanceof Selection,
                Object.prototype.toString.call(topDocumentSelection),
                Object.keys(topDocumentSelection).join(","),
                Object.getOwnPropertyNames(topDocumentSelection)
                  .filter((name) => name.startsWith("__moli")).length,
                htmlDocument.defaultView === null,
                htmlDocument.getSelection() === null,
                "getSelection" in xmlDocument,
                xmlDocument.defaultView === null,
                xmlDocument.getSelection() === null,
                childWindowSelection === iframe.contentWindow.getSelection(),
                childDocumentSelection === childWindowSelection,
                iframe.contentWindow[internalSlotName] === "child-spoof",
                childWindowInternalBefore,
                childWindowSelection !== topWindowSelection,
                childWindowSelection instanceof iframe.contentWindow.Selection,
                Object.getOwnPropertyNames(childWindowSelection)
                  .filter((name) => name.startsWith("__moli")).length
              ].join("|");
            })()
            "#,
        )
        .expect("Document.getSelection checks should evaluate");

    assert_eq!(
        result,
        "true|true|true|false|true|[object Selection]||0|true|true|true|true|true|true|true|true|false|true|true|0"
    );
    vm.close().unwrap();
}

#[test]
fn range_clone_contents_returns_fragment_for_ancestor_to_descendant_boundary() {
    let mut vm = new_storage_test_vm("https://range-clone-ancestor-boundary.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const line = document.createElement("div");
              line.className = "ace-line";
              line.innerHTML = '<span data-marker="1">Alpha</span><span data-hit="1">Beta</span>';
              (document.body || document.documentElement || document).append(line);

              const range = document.createRange();
              range.setStart(line, 0);
              range.setEnd(line.querySelector("[data-hit]").firstChild, 2);
              const fragment = range.cloneContents();

              return JSON.stringify({
                tag: Object.prototype.toString.call(fragment),
                instance: fragment instanceof DocumentFragment,
                hasQuerySelectorAll: typeof fragment.querySelectorAll === "function",
                text: fragment.textContent,
                hitCount: fragment.querySelectorAll("[data-hit]").length,
                hitText: fragment.querySelector("[data-hit]").textContent,
                originalText: line.textContent
              });
            })()
            "#,
        )
        .expect("ancestor-to-descendant Range.cloneContents probe should evaluate");

    assert_eq!(
        result,
        r#"{"tag":"[object DocumentFragment]","instance":true,"hasQuerySelectorAll":true,"text":"AlphaBe","hitCount":1,"hitText":"Be","originalText":"AlphaBeta"}"#
    );
    vm.close().unwrap();
}

#[test]
fn range_clone_contents_preserves_partial_boundary_structure() {
    let mut vm = new_storage_test_vm("https://range-clone-partial-boundaries.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              let parent = document.body || document.documentElement;
              if (!parent) {
                parent = document.createElement("main");
                document.appendChild(parent);
              }

              const ancestorEnd = document.createElement("div");
              ancestorEnd.innerHTML =
                '<span data-left="1">Alpha</span><span data-mid="1">Beta</span><span data-right="1">Gamma</span>';
              parent.append(ancestorEnd);
              const ancestorRange = document.createRange();
              ancestorRange.setStart(ancestorEnd.querySelector("[data-left]").firstChild, 2);
              ancestorRange.setEnd(ancestorEnd, 2);
              const ancestorFragment = ancestorRange.cloneContents();

              const cross = document.createElement("div");
              cross.innerHTML =
                '<section data-left-branch="1"><b>Alpha</b><i>Aft</i></section>' +
                '<p data-middle="1">Middle</p>' +
                '<section data-right-branch="1"><b>Omega</b><i>Tail</i></section>';
              parent.append(cross);
              const crossRange = document.createRange();
              crossRange.setStart(cross.querySelector("[data-left-branch] b").firstChild, 2);
              crossRange.setEnd(cross.querySelector("[data-right-branch] b").firstChild, 2);
              const crossFragment = crossRange.cloneContents();

              const childOffset = document.createElement("div");
              childOffset.innerHTML = '<a>One</a><b>Two</b><c>Three</c>';
              parent.append(childOffset);
              const childOffsetRange = document.createRange();
              childOffsetRange.setStart(childOffset, 1);
              childOffsetRange.setEnd(childOffset, 2);
              const childOffsetFragment = childOffsetRange.cloneContents();

              return JSON.stringify({
                ancestorText: ancestorFragment.textContent,
                ancestorLeftText: ancestorFragment.querySelector("[data-left]").textContent,
                ancestorMidCount: ancestorFragment.querySelectorAll("[data-mid]").length,
                ancestorRightCount: ancestorFragment.querySelectorAll("[data-right]").length,
                ancestorOriginal: ancestorEnd.textContent,
                crossText: crossFragment.textContent,
                crossLeftText: crossFragment.querySelector("[data-left-branch]").textContent,
                crossMiddleCount: crossFragment.querySelectorAll("[data-middle]").length,
                crossRightText: crossFragment.querySelector("[data-right-branch]").textContent,
                crossOriginal: cross.textContent,
                childOffsetText: childOffsetFragment.textContent,
                childOffsetChildNames: Array.from(childOffsetFragment.childNodes)
                  .map((node) => node.localName)
                  .join(",")
              });
            })()
            "#,
        )
        .expect("partial-boundary Range.cloneContents probes should evaluate");

    assert_eq!(
        result,
        r#"{"ancestorText":"phaBeta","ancestorLeftText":"pha","ancestorMidCount":1,"ancestorRightCount":0,"ancestorOriginal":"AlphaBetaGamma","crossText":"phaAftMiddleOm","crossLeftText":"phaAft","crossMiddleCount":1,"crossRightText":"Om","crossOriginal":"AlphaAftMiddleOmegaTail","childOffsetText":"Two","childOffsetChildNames":"b"}"#
    );
    vm.close().unwrap();
}

#[test]
fn range_extract_delete_contents_preserve_partial_boundary_structure() {
    let mut vm = new_storage_test_vm("https://range-extract-delete-partial-boundaries.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              let parent = document.body || document.documentElement;
              if (!parent) {
                parent = document.createElement("main");
                document.appendChild(parent);
              }

              const ancestorEnd = document.createElement("div");
              ancestorEnd.innerHTML =
                '<span data-left="1">Alpha</span><span data-mid="1">Beta</span><span data-right="1">Gamma</span>';
              parent.append(ancestorEnd);
              const ancestorRange = document.createRange();
              ancestorRange.setStart(ancestorEnd.querySelector("[data-left]").firstChild, 2);
              ancestorRange.setEnd(ancestorEnd, 2);
              const ancestorFragment = ancestorRange.extractContents();

              const cross = document.createElement("div");
              cross.innerHTML =
                '<section data-left-branch="1"><b>Alpha</b><i>Aft</i></section>' +
                '<p data-middle="1">Middle</p>' +
                '<section data-right-branch="1"><b>Omega</b><i>Tail</i></section>';
              parent.append(cross);
              const crossRange = document.createRange();
              crossRange.setStart(cross.querySelector("[data-left-branch] b").firstChild, 2);
              crossRange.setEnd(cross.querySelector("[data-right-branch] b").firstChild, 2);
              const crossFragment = crossRange.extractContents();

              const childOffset = document.createElement("div");
              childOffset.innerHTML = '<a>One</a><b>Two</b><c>Three</c>';
              parent.append(childOffset);
              const childOffsetRange = document.createRange();
              childOffsetRange.setStart(childOffset, 1);
              childOffsetRange.setEnd(childOffset, 2);
              const childOffsetFragment = childOffsetRange.extractContents();

              const deletion = document.createElement("div");
              deletion.innerHTML = '<span data-left="1">Alpha</span><span data-hit="1">Beta</span>';
              parent.append(deletion);
              const deleteRange = document.createRange();
              deleteRange.setStart(deletion, 0);
              deleteRange.setEnd(deletion.querySelector("[data-hit]").firstChild, 2);
              const deleteReturn = deleteRange.deleteContents();

              return JSON.stringify({
                ancestorFragmentText: ancestorFragment.textContent,
                ancestorFragmentLeftText: ancestorFragment.querySelector("[data-left]").textContent,
                ancestorFragmentMidCount: ancestorFragment.querySelectorAll("[data-mid]").length,
                ancestorOriginal: ancestorEnd.textContent,
                ancestorCollapsed: [
                  ancestorRange.collapsed,
                  ancestorRange.startContainer === ancestorEnd,
                  ancestorRange.startOffset
                ].join(":"),
                crossFragmentText: crossFragment.textContent,
                crossLeftText: crossFragment.querySelector("[data-left-branch]").textContent,
                crossMiddleCount: crossFragment.querySelectorAll("[data-middle]").length,
                crossRightText: crossFragment.querySelector("[data-right-branch]").textContent,
                crossOriginal: cross.textContent,
                crossCollapsed: [
                  crossRange.collapsed,
                  crossRange.startContainer === cross,
                  crossRange.startOffset
                ].join(":"),
                childOffsetFragmentText: childOffsetFragment.textContent,
                childOffsetOriginal: childOffset.textContent,
                childOffsetCollapsed: [
                  childOffsetRange.collapsed,
                  childOffsetRange.startContainer === childOffset,
                  childOffsetRange.startOffset
                ].join(":"),
                deleteReturn: String(deleteReturn),
                deleteOriginal: deletion.textContent,
                deleteHitText: deletion.querySelector("[data-hit]").textContent,
                deleteCollapsed: [
                  deleteRange.collapsed,
                  deleteRange.startContainer === deletion,
                  deleteRange.startOffset
                ].join(":")
              });
            })()
            "#,
        )
        .expect("partial-boundary Range.extractContents/deleteContents probes should evaluate");

    assert_eq!(
        result,
        r#"{"ancestorFragmentText":"phaBeta","ancestorFragmentLeftText":"pha","ancestorFragmentMidCount":1,"ancestorOriginal":"AlGamma","ancestorCollapsed":"true:true:1","crossFragmentText":"phaAftMiddleOm","crossLeftText":"phaAft","crossMiddleCount":1,"crossRightText":"Om","crossOriginal":"AlegaTail","crossCollapsed":"true:true:1","childOffsetFragmentText":"Two","childOffsetOriginal":"OneThree","childOffsetCollapsed":"true:true:1","deleteReturn":"undefined","deleteOriginal":"ta","deleteHitText":"ta","deleteCollapsed":"true:true:0"}"#
    );
    vm.close().unwrap();
}

#[test]
fn range_contents_handles_cdata_pi_foreign_text_and_doctype_edges() {
    let mut vm = new_storage_test_vm("https://range-contents-character-data-edges.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const thrownName = (callback) => {
                try {
                  callback();
                  return "no-throw";
                } catch (error) {
                  return `${error && error.name}:${error && error.code}`;
                }
              };

              const xmlDoc = document.implementation.createDocument(null, "root");
              const cdataForClone = xmlDoc.createCDATASection("1234");
              xmlDoc.documentElement.appendChild(cdataForClone);
              const cdataCloneRange = xmlDoc.createRange();
              cdataCloneRange.setStart(cdataForClone, 1);
              cdataCloneRange.setEnd(cdataForClone, 3);
              const cdataClone = cdataCloneRange.cloneContents().firstChild;

              const cdataForDelete = xmlDoc.createCDATASection("5678");
              xmlDoc.documentElement.appendChild(cdataForDelete);
              const cdataDeleteRange = xmlDoc.createRange();
              cdataDeleteRange.setStart(cdataForDelete, 1);
              cdataDeleteRange.setEnd(cdataForDelete, 3);
              cdataDeleteRange.deleteContents();

              const piForClone = xmlDoc.createProcessingInstruction("somePI", "abcdef");
              xmlDoc.documentElement.appendChild(piForClone);
              const piCloneRange = xmlDoc.createRange();
              piCloneRange.setStart(piForClone, 1);
              piCloneRange.setEnd(piForClone, 4);
              const piClone = piCloneRange.cloneContents().firstChild;

              const piForExtract = xmlDoc.createProcessingInstruction("otherPI", "uvwxyz");
              xmlDoc.documentElement.appendChild(piForExtract);
              const piExtractRange = xmlDoc.createRange();
              piExtractRange.setStart(piForExtract, 2);
              piExtractRange.setEnd(piForExtract, 5);
              const piExtract = piExtractRange.extractContents().firstChild;

              const foreignDoc = document.implementation.createHTMLDocument("");
              const foreignText = foreignDoc.createTextNode("Efghijkl");
              foreignDoc.body.appendChild(foreignText);
              const foreignRange = foreignDoc.createRange();
              foreignRange.setStart(foreignText, 2);
              foreignRange.setEnd(foreignText, 8);
              const foreignFragment = foreignRange.extractContents();

              const doctypeDoc = document.implementation.createHTMLDocument("");
              if (!doctypeDoc.doctype) {
                doctypeDoc.insertBefore(
                  document.implementation.createDocumentType("html", "", ""),
                  doctypeDoc.firstChild
                );
              }
              const doctypeCloneRange = doctypeDoc.createRange();
              doctypeCloneRange.setStart(doctypeDoc, 0);
              doctypeCloneRange.setEnd(doctypeDoc, 1);
              const doctypeExtractRange = doctypeDoc.createRange();
              doctypeExtractRange.setStart(doctypeDoc, 0);
              doctypeExtractRange.setEnd(doctypeDoc, 1);

              return JSON.stringify({
                cdataClone: [
                  cdataClone.nodeType,
                  cdataClone.nodeName,
                  cdataClone.data,
                  cdataForClone.data
                ],
                cdataDelete: [
                  cdataForDelete.data,
                  cdataDeleteRange.collapsed,
                  cdataDeleteRange.startContainer === cdataForDelete,
                  cdataDeleteRange.startOffset
                ],
                piClone: [
                  piClone.nodeType,
                  piClone.target,
                  piClone.data,
                  piForClone.data
                ],
                piExtract: [
                  piExtract.nodeType,
                  piExtract.target,
                  piExtract.data,
                  piForExtract.data,
                  piExtractRange.collapsed,
                  piExtractRange.startContainer === piForExtract,
                  piExtractRange.startOffset
                ],
                foreignText: [
                  foreignFragment.firstChild.data,
                  foreignText.data,
                  foreignRange.collapsed,
                  foreignRange.startContainer === foreignText,
                  foreignRange.startOffset
                ],
                doctype: [
                  thrownName(() => doctypeCloneRange.cloneContents()),
                  thrownName(() => doctypeExtractRange.extractContents()),
                  doctypeDoc.doctype.parentNode === doctypeDoc
                ]
              });
            })()
            "#,
        )
        .expect("Range contents character data edge probe should evaluate");

    assert_eq!(
        result,
        r##"{"cdataClone":[4,"#cdata-section","23","1234"],"cdataDelete":["58",true,true,1],"piClone":[7,"somePI","bcd","abcdef"],"piExtract":[7,"otherPI","wxy","uvz",true,true,2],"foreignText":["ghijkl","Ef",true,true,2],"doctype":["HierarchyRequestError:3","HierarchyRequestError:3",true]}"##
    );
    vm.close().unwrap();
}

#[test]
fn selection_delete_from_document_uses_utf16_range_offsets() {
    let mut vm = new_storage_test_vm("https://selection-delete-utf16.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("a\uD83D\uDE00b");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);

              const range = document.createRange();
              range.setStart(text, 1);
              range.setEnd(text, 3);
              const selection = getSelection();
              selection.removeAllRanges();
              selection.addRange(range);
              selection.deleteFromDocument();

              const selectedRange = selection.getRangeAt(0);
              return [
                text.data,
                text.data.length,
                selection.anchorNode === text,
                selection.anchorOffset,
                selection.focusNode === text,
                selection.focusOffset,
                selectedRange.startContainer === text,
                selectedRange.startOffset,
                selectedRange.collapsed
              ].join("|");
            })()
            "#,
        )
        .expect("Selection.deleteFromDocument should use UTF-16 offsets");

    assert_eq!(result, "ab|2|true|1|true|1|true|1|true");
    vm.close().unwrap();
}

#[test]
fn child_window_range_constructors_match_child_document_ranges() {
    let mut vm = new_storage_test_vm("https://child-window-range-constructors.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const iframe = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(iframe);
              const childWindow = iframe.contentWindow;
              const childDocument = iframe.contentDocument;

              const range = childDocument.createRange();
              range.selectNodeContents(childDocument.body);
              const constructedRange = new childWindow.Range();
              const staticRange = new childWindow.StaticRange({
                startContainer: childDocument,
                startOffset: 0,
                endContainer: childDocument,
                endOffset: childDocument.childNodes.length
              });

              return [
                typeof childWindow.AbstractRange,
                typeof childWindow.Range,
                typeof childWindow.StaticRange,
                childWindow.Range.length,
                childWindow.StaticRange.length,
                range instanceof childWindow.Range,
                range instanceof childWindow.AbstractRange,
                constructedRange.startContainer === childDocument,
                constructedRange.endContainer === childDocument,
                constructedRange.collapsed,
                staticRange instanceof childWindow.StaticRange,
                staticRange instanceof childWindow.AbstractRange,
                staticRange.startContainer === childDocument,
                staticRange.endOffset === childDocument.childNodes.length
              ].join("|");
            })()
            "#,
        )
        .expect("child window Range constructors should evaluate");

    assert_eq!(
        result,
        "function|function|function|0|1|true|true|true|true|true|true|true|true|true"
    );
    vm.close().unwrap();
}

#[test]
fn detached_document_remove_child_updates_live_range_boundaries() {
    let mut vm = new_storage_test_vm("https://detached-document-range-remove.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const doc = document.implementation.createHTMLDocument("");
              const documentRange = doc.createRange();
              documentRange.setStart(doc, 0);
              documentRange.setEnd(doc, doc.childNodes.length);
              doc.removeChild(doc.documentElement);
              const expectedDocumentEnd = doc.childNodes.length;

              const descendantDoc = document.implementation.createHTMLDocument("");
              const child = descendantDoc.createElement("span");
              const text = descendantDoc.createTextNode("x");
              child.appendChild(text);
              descendantDoc.body.appendChild(child);
              const descendantRange = descendantDoc.createRange();
              descendantRange.setStart(text, 0);
              descendantRange.setEnd(child, 1);
              descendantDoc.body.removeChild(child);

              return [
                documentRange.startContainer === doc,
                documentRange.startOffset,
                documentRange.endContainer === doc,
                documentRange.endOffset,
                expectedDocumentEnd,
                descendantRange.startContainer === descendantDoc.body,
                descendantRange.startOffset,
                descendantRange.endContainer === descendantDoc.body,
                descendantRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("detached document removeChild should update live ranges");

    assert_eq!(result, "true|0|true|1|1|true|0|true|0");
    vm.close().unwrap();
}

#[test]
fn detached_document_adopted_live_container_keeps_range_mutation_updates() {
    let mut vm = new_storage_test_vm("https://range-adopt-live-container.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              function createRangeWithUnparentedContainerOfSingleElement() {
                const range = document.createRange();
                const container = document.createElement("container");
                const element = document.createElement("element");
                container.appendChild(element);
                range.selectNode(element);
                return range;
              }
              function nestRangeInOuterContainer(range) {
                range.startContainer.ownerDocument.createElement("outer").appendChild(range.startContainer);
              }
              function moveNodeToNewlyCreatedDocumentWithAppendChild(node) {
                document.implementation.createDocument(null, null).appendChild(node);
              }

              const direct = createRangeWithUnparentedContainerOfSingleElement();
              let directError = "";
              try { direct.startContainer.removeChild(direct.startContainer.firstChild); } catch (error) { directError = error.name; }

              const parentedMoved = createRangeWithUnparentedContainerOfSingleElement();
              nestRangeInOuterContainer(parentedMoved);
              let parentedMovedError = "";
              try { moveNodeToNewlyCreatedDocumentWithAppendChild(parentedMoved.startContainer); } catch (error) { parentedMovedError = error.name; }

              const parentlessMoved = createRangeWithUnparentedContainerOfSingleElement();
              let parentlessMovedError = "";
              let parentlessRemoveError = "";
              try { moveNodeToNewlyCreatedDocumentWithAppendChild(parentlessMoved.startContainer); } catch (error) { parentlessMovedError = error.name; }
              try { parentlessMoved.startContainer.removeChild(parentlessMoved.startContainer.firstChild); } catch (error) { parentlessRemoveError = error.name; }

              const outerMoved = createRangeWithUnparentedContainerOfSingleElement();
              nestRangeInOuterContainer(outerMoved);
              let outerMovedError = "";
              let outerRemoveError = "";
              try { moveNodeToNewlyCreatedDocumentWithAppendChild(outerMoved.startContainer.parentNode); } catch (error) { outerMovedError = error.name; }
              try { outerMoved.startContainer.removeChild(outerMoved.startContainer.firstChild); } catch (error) { outerRemoveError = error.name; }

              const errors = [
                directError,
                parentedMovedError,
                parentlessMovedError,
                parentlessRemoveError,
                outerMovedError,
                outerRemoveError
              ].filter(Boolean).join(",");

              return [
                errors,
                direct.endOffset,
                parentedMoved.endOffset,
                parentlessMoved.endOffset,
                outerMoved.endOffset,
                parentlessMoved.endContainer === parentlessMoved.startContainer,
                outerMoved.endContainer === outerMoved.startContainer
              ].join("|");
            })()
            "#,
        )
        .expect("adopted live container range mutation checks should evaluate");

    assert_eq!(result, "|0|0|0|0|true|true");
    vm.close().unwrap();
}

#[test]
fn removing_shadow_host_keeps_shadow_range_boundaries() {
    let mut vm = new_storage_test_vm("https://range-shadow-host-remove.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const root = host.attachShadow({ mode: "open" });
              root.innerHTML = '<div id="in-shadow">ABC</div>';
              const shadowChild = root.firstChild;
              (document.body || document.documentElement || document).appendChild(host);
              const hostRange = document.createRange();
              hostRange.setStart(shadowChild, 1);
              host.remove();

              const wrapper = document.createElement("div");
              const nestedHost = document.createElement("div");
              const nestedRoot = nestedHost.attachShadow({ mode: "open" });
              nestedRoot.innerHTML = '<div id="in-shadow">ABC</div>';
              const nestedShadowChild = nestedRoot.firstChild;
              wrapper.appendChild(nestedHost);
              (document.body || document.documentElement || document).appendChild(wrapper);
              const wrapperRange = document.createRange();
              wrapperRange.setStart(nestedShadowChild, 1);
              wrapper.remove();

              return [
                hostRange.startContainer === shadowChild,
                hostRange.startOffset,
                wrapperRange.startContainer === nestedShadowChild,
                wrapperRange.startOffset
              ].join("|");
            })()
            "#,
        )
        .expect("shadow host removal range checks should evaluate");

    assert_eq!(result, "true|1|true|1");
    vm.close().unwrap();
}

#[test]
fn pre_insert_updates_live_ranges_for_moved_nodes() {
    let mut vm = new_storage_test_vm("https://range-pre-insert-move.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const first = document.createElement("a");
              const moved = document.createElement("b");
              const last = document.createElement("c");
              host.append(first, moved, last);
              (document.body || document.documentElement || document).appendChild(host);

              const movedRange = document.createRange();
              movedRange.setStart(moved, 0);
              movedRange.setEnd(host, host.childNodes.length);
              host.appendChild(moved);

              const detachedDoc = document.implementation.createHTMLDocument("");
              const parent = detachedDoc.createElement("div");
              const left = detachedDoc.createElement("l");
              const right = detachedDoc.createElement("r");
              parent.append(left, right);
              detachedDoc.body.appendChild(parent);
              const detachedRange = detachedDoc.createRange();
              detachedRange.setStart(parent, 1);
              detachedRange.setEnd(parent, 2);
              parent.insertBefore(detachedDoc.createElement("x"), left);

              return [
                Array.from(host.childNodes).map(node => node.localName).join(","),
                movedRange.startContainer === host,
                movedRange.startOffset,
                movedRange.endContainer === host,
                movedRange.endOffset,
                Array.from(parent.childNodes).map(node => node.localName).join(","),
                detachedRange.startContainer === parent,
                detachedRange.startOffset,
                detachedRange.endContainer === parent,
                detachedRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("pre-insert live range checks should evaluate");

    assert_eq!(result, "a,c,b|true|1|true|2|x,l,r|true|2|true|3");
    vm.close().unwrap();
}

#[test]
fn detached_document_accepts_live_node_insert_and_updates_range() {
    let mut vm = new_storage_test_vm("https://range-pre-insert-live-to-detached.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const detachedDoc = document.implementation.createHTMLDocument("");
              const detachedRange = detachedDoc.createRange();
              detachedRange.setStart(detachedDoc, 0);
              detachedRange.setEnd(detachedDoc, detachedDoc.childNodes.length);
              const liveComment = document.createComment("live");
              let detachedInsert = "no-throw";
              try {
                detachedDoc.insertBefore(liveComment, detachedDoc.documentElement);
              } catch (error) {
                detachedInsert = `${error.name}:${error.code}`;
              }

              return [
                detachedInsert,
                detachedDoc.childNodes[1] === liveComment,
                liveComment.parentNode === detachedDoc,
                liveComment.ownerDocument === detachedDoc,
                detachedRange.startContainer === detachedDoc,
                detachedRange.startOffset,
                detachedRange.endContainer === detachedDoc,
                detachedRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("live node to detached document insert should evaluate");

    assert_eq!(result, "no-throw|true|true|true|true|0|true|3");
    vm.close().unwrap();
}

#[test]
fn live_document_adopts_detached_node_insert_and_updates_range() {
    let mut vm = new_storage_test_vm("https://range-pre-insert-detached-to-live.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const first = document.createTextNode("first");
              host.appendChild(first);
              (document.body || document.documentElement || document).appendChild(host);

              const xmlDoc = document.implementation.createDocument(null, null, null);
              const xmlElement = xmlDoc.createElement("x");
              const xmlText = xmlDoc.createTextNode("foreign");
              xmlElement.appendChild(xmlText);
              xmlDoc.appendChild(xmlElement);

              const range = document.createRange();
              range.setStart(host, 0);
              range.setEnd(host, 1);
              let thrown = "no-throw";
              try {
                host.insertBefore(xmlText, first);
              } catch (error) {
                thrown = `${error.name}:${error.code}`;
              }

              return [
                thrown,
                xmlText.parentNode === xmlElement,
                host.firstChild === first,
                range.startContainer === host,
                range.startOffset,
                range.endContainer === host,
                range.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("detached node to live document insert should evaluate");

    assert_eq!(result, "no-throw|false|false|true|0|true|2");
    vm.close().unwrap();
}

#[test]
fn replace_child_updates_live_ranges_in_remove_then_insert_order() {
    let mut vm = new_storage_test_vm("https://range-replace-child-order.test/");

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const first = document.createElement("a");
              const second = document.createElement("b");
              const oldText = document.createTextNode("old");
              first.appendChild(oldText);
              host.append(first, second);
              (document.body || document.documentElement || document).appendChild(host);

              const sameRange = document.createRange();
              sameRange.setStart(first, 0);
              sameRange.setEnd(first, 1);
              host.replaceChild(first, first);

              const movingHost = document.createElement("div");
              const movingOld = document.createTextNode("old");
              const movingNew = document.createElement("n");
              const spare = document.createElement("s");
              movingHost.append(movingOld, spare);
              const staging = document.createElement("div");
              staging.appendChild(movingNew);
              (document.body || document.documentElement || document).appendChild(staging);
              (document.body || document.documentElement || document).appendChild(movingHost);
              const movingRange = document.createRange();
              movingRange.setStart(movingHost, 0);
              movingRange.setEnd(movingHost, 1);
              movingHost.replaceChild(movingNew, movingOld);

              const xmlDoc = document.implementation.createDocument(null, null, null);
              const xmlElement = xmlDoc.createElement("root");
              const xmlText = xmlDoc.createTextNode("xml");
              xmlElement.appendChild(xmlText);
              xmlDoc.appendChild(xmlElement);
              const foreignTextHost = document.createElement("p");
              foreignTextHost.appendChild(document.createTextNode("old"));
              (document.body || document.documentElement || document).appendChild(foreignTextHost);
              const foreignTextRange = document.createRange();
              foreignTextRange.setStart(foreignTextHost, 0);
              foreignTextRange.setEnd(foreignTextHost, 1);
              foreignTextHost.replaceChild(xmlText, foreignTextHost.firstChild);

              const foreignDoc = document.implementation.createHTMLDocument("");
              const invalidHost = document.createElement("p");
              invalidHost.appendChild(document.createTextNode("old"));
              (document.body || document.documentElement || document).appendChild(invalidHost);
              const invalidRange = document.createRange();
              invalidRange.setStart(invalidHost, 0);
              invalidRange.setEnd(invalidHost, 1);
              let invalidThrown = "no-throw";
              try {
                invalidHost.replaceChild(foreignDoc, invalidHost.firstChild);
              } catch (error) {
                invalidThrown = error.name;
              }

              return [
                sameRange.startContainer === host,
                sameRange.startOffset,
                sameRange.endContainer === host,
                sameRange.endOffset,
                movingHost.firstChild === movingNew,
                movingOld.parentNode === null,
                movingNew.parentNode === movingHost,
                movingRange.startContainer === movingHost,
                movingRange.startOffset,
                movingRange.endContainer === movingHost,
                movingRange.endOffset,
                foreignTextHost.firstChild.data,
                foreignTextHost.childNodes.length,
                foreignTextRange.startContainer === foreignTextHost,
                foreignTextRange.startOffset,
                foreignTextRange.endContainer === foreignTextHost,
                foreignTextRange.endOffset,
                invalidThrown,
                invalidHost.firstChild.nodeValue,
                invalidRange.startContainer === invalidHost,
                invalidRange.startOffset,
                invalidRange.endContainer === invalidHost,
                invalidRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("replaceChild live range order should evaluate");

    assert_eq!(
        result,
        "true|0|true|0|true|true|true|true|0|true|0|xml|1|true|0|true|0|HierarchyRequestError|old|true|0|true|1"
    );
    vm.close().unwrap();
}

#[test]
fn element_append_child_rejects_document_type_without_mutating_selection_range() {
    let mut vm = new_parsed_test_vm(
        "https://range-pre-insert-doctype.test/",
        "<!doctype html><html><body></body></html>",
    );

    let result = vm
        .eval_json(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("abc");
              host.appendChild(text);
              document.body.appendChild(host);
              const doctype = document.doctype;
              const range = document.createRange();
              range.setStart(host, 0);
              range.setEnd(host, 1);
              getSelection().removeAllRanges();
              getSelection().addRange(range);
              const selectedRange = getSelection().getRangeAt(0);
              let thrown = "no";
              try {
                host.appendChild(doctype);
              } catch (error) {
                thrown = `${error.name}:${error.code}`;
              }
              return [
                thrown,
                document.doctype === doctype,
                doctype.parentNode === document,
                selectedRange.startContainer === host,
                selectedRange.startOffset,
                selectedRange.endContainer === host,
                selectedRange.endOffset
              ].join("|");
            })()
            "#,
        )
        .expect("doctype insertion rejection should evaluate");

    assert_eq!(result, "HierarchyRequestError:3|true|true|true|0|true|1");
    vm.close().unwrap();
}

#[test]
fn lightweight_blank_popup_document_domain_uses_its_inherited_origin() {
    let mut vm = new_storage_test_vm("https://sub.example.test/creator");
    assert_eq!(
        vm.eval_json(
            r#"(()=>{
        const popup=open('about:blank','child');const doc=popup.document;
        const initial=doc.domain;doc.domain='sub.example.test';
        return JSON.stringify([initial,doc.domain]);
    })()"#
        )
        .unwrap(),
        r#"["sub.example.test","sub.example.test"]"#
    );
    vm.close().unwrap();
}

#[test]
fn opaque_top_document_domain_cannot_use_the_document_urls_host() {
    let mut vm = new_storage_test_vm("data:text/html,opaque");
    assert_eq!(
        vm.eval_json(
            r#"(()=>{
        const initial=document.domain;let result;
        try{document.domain='example.test';result='accepted'}catch(e){result=e.name}
        return JSON.stringify([initial,result]);
    })()"#
        )
        .unwrap(),
        r#"["","SecurityError"]"#
    );
    vm.close().unwrap();
}

#[test]
fn document_domain_setter_records_explicit_parent_domain() {
    let mut vm = new_storage_test_vm("https://www.example.com/path");

    let result = vm
        .eval_json(
            r#"
(() => {
  const initial = document.domain;
  document.domain = "example.com";
  const relaxed = document.domain;
  let invalid;
  try {
    document.domain = "other.example";
    invalid = "no-throw";
  } catch (error) {
    invalid = `${error.name}:${error instanceof DOMException}:${error.code}`;
  }
  return `${initial}|${relaxed}|${invalid}`;
})()
"#,
        )
        .expect("document.domain setter probe should evaluate");

    assert_eq!(result, "www.example.com|example.com|SecurityError:true:18");
    vm.close().unwrap();
}

#[test]
fn iframe_sandbox_allow_same_origin_disallows_document_domain_after_document_open() {
    let mut vm = new_storage_test_vm("https://www.example.com/path");

    let result = vm
        .eval_json(
            r#"
(() => {
  const frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts allow-same-origin");
  (document.body || document.documentElement || document).appendChild(frame);
  frame.contentDocument.open();
  frame.contentDocument.write("<!doctype html><title>child</title>");
  frame.contentDocument.close();
  const ChildDOMException = frame.contentWindow.DOMException;
  try {
    const initial = frame.contentDocument.domain;
    frame.contentDocument.domain = frame.contentDocument.domain;
    return `${initial}|${frame.contentDocument.domain}`;
  } catch (error) {
    return `${error.name}:${error instanceof DOMException}:${error instanceof ChildDOMException}:${error.code}`;
  }
})()
"#,
        )
        .expect("sandbox allow-same-origin document.domain probe should evaluate");

    assert_eq!(result, "SecurityError:false:true:18");
    vm.close().unwrap();
}
