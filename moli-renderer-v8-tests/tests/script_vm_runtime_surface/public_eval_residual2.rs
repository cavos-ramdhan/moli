use super::*;

mod browser_api_date_locale {
    use super::*;

    #[test]
    fn emulation_date_constructor_converts_objects_once_with_default_hint() {
        let mut vm = new_storage_test_vm("https://date-object-conversion.test/");
        for timezone in ["UTC", "Europe/Paris", "America/New_York", "Asia/Shanghai"] {
            vm.set_process_timezone(Some(timezone)).unwrap();
            assert_eq!(vm.eval_json(r#"JSON.stringify((() => {
              const input = '2024-01-01T00:00:00';
              const expected = +new Date(2024, 0, 1);
              const calls = [];
              const objects = [new String(input), [input],
                {[Symbol.toPrimitive](hint) { calls.push(hint); return input; }},
                {valueOf() { calls.push('valueOf'); return {}; },
                 toString() { calls.push('toString'); return input; }}];
              const dates = objects.map(value => +new Date(value) === expected);
              const original = new Date(1234);
              const sentinel = {};
              Object.defineProperty(original, Symbol.toPrimitive, {get() {throw sentinel;}});
              const copied = +new Date(original) === 1234;
              const primitiveValues = [1234, null, true, false, undefined];
              const numeric = primitiveValues.every(value =>
                Object.is(+new Date({[Symbol.toPrimitive]() {return value;}}), +new Date(value)));
              const errors = [
                [{[Symbol.toPrimitive]() {throw sentinel;}}, sentinel],
                [{get [Symbol.toPrimitive]() {throw sentinel;}}, sentinel],
                [{[Symbol.toPrimitive]: 1}, TypeError],
                [{[Symbol.toPrimitive]() {return {};}}, TypeError],
                [{valueOf() {return {};}, toString() {return {};}}, TypeError],
                [{[Symbol.toPrimitive]() {return Symbol();}}, TypeError],
                [{[Symbol.toPrimitive]() {return 1n;}}, TypeError]
              ].every(([value, expected]) => {
                try { new Date(value); return false; }
                catch (error) {return expected === sentinel ? error === sentinel : error instanceof expected;}
              });
              return [dates, calls, copied, numeric, errors];
            })())"#).unwrap(),
            r#"[[true,true,true,true],["default","valueOf","toString"],true,true,true]"#, "{timezone}");
        }

        vm.close().unwrap();
    }

    #[test]
    fn emulation_locale_fallback_covers_empty_and_unmatched_lists() {
        let mut vm = new_storage_test_vm("https://intl-locale-fallback.test/");
        vm.set_process_locale(Some("fr_FR")).unwrap();
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();
        assert_eq!(vm.eval_json(r#"JSON.stringify((() => {
          const constructors = ['Collator', 'DateTimeFormat', 'DisplayNames', 'DurationFormat',
            'ListFormat', 'NumberFormat', 'PluralRules', 'RelativeTimeFormat', 'Segmenter'];
          const date = new Date('2024-01-01T00:00:00Z');
          const cases = [undefined, [], {}, ['zz-ZZ']];
          const resolved = constructors.every(name => {
            const Ctor = Intl[name];
            if (!Ctor) return true;
            return ['lookup', 'best fit'].every(localeMatcher => {
              const options = {localeMatcher, type: name === 'DisplayNames' ? 'language' : undefined};
              const expected = new Ctor(undefined, options).resolvedOptions().locale;
              return cases.every(locales => new Ctor(locales, options).resolvedOptions().locale === expected);
            });
          });
          const numbers = cases.every(locales => new Intl.NumberFormat(locales).format(1234.5) ===
            new Intl.NumberFormat('fr-FR').format(1234.5));
          const dates = ['toLocaleString', 'toLocaleDateString', 'toLocaleTimeString'].every(method =>
            cases.every(locales => date[method](locales) === date[method]('fr-FR')));
          const explicit = [new Intl.Locale('en-US'), ['zz-ZZ', 'en-US'], ['en-US', 'fr-FR']].every(
            locales => new Intl.NumberFormat(locales).format(1234.5) === '1,234.5');
          return [resolved, numbers, dates, explicit];
        })())"#).unwrap(), "[true,true,true,true]");

        vm.close().unwrap();
    }

    #[test]
    fn emulation_locale_fallback_preserves_native_observation_order() {
        let mut vm = new_storage_test_vm("https://intl-locale-coercion.test/");
        let probe = r#"JSON.stringify((() => {
          const date = new Date(0);
          return ['Collator', 'DateTimeFormat', 'NumberFormat', 'PluralRules',
            'toLocaleString', 'toLocaleDateString', 'toLocaleTimeString'].map(name => {
            const trace = [];
            const locales = new Proxy({length: 1, 0: {toString() {trace.push('locale:string'); return 'zz-ZZ';}}}, {
              get(target, key, receiver) {trace.push(`locales:get:${String(key)}`); return Reflect.get(target, key, receiver);},
              has(target, key) {trace.push(`locales:has:${String(key)}`); return Reflect.has(target, key);}
            });
            const options = new Proxy({localeMatcher: {toString() {trace.push('matcher:string'); return 'lookup';}}}, {
              get(target, key, receiver) {trace.push(`options:get:${String(key)}`); return Reflect.get(target, key, receiver);}
            });
            if (name.startsWith('toLocale')) date[name](locales, options);
            else {
              const newTarget = new Proxy(function() {}, {get(target, key, receiver) {
                trace.push(`newTarget:get:${String(key)}`); return Reflect.get(target, key, receiver);
              }});
              Reflect.construct(Intl[name], [locales, options], newTarget);
            }
            return trace;
          });
        })())"#;
        let baseline = vm.eval_json(probe).unwrap();
        vm.set_process_locale(Some("fr_FR")).unwrap();
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();
        assert_eq!(vm.eval_json(probe).unwrap(), baseline);
        assert_eq!(
            vm.eval_json(
                r#"JSON.stringify((() => {
          const sentinel = {};
          const poison = new Proxy({}, {get() {throw sentinel;}});
          const invalidDate = new Date(NaN).toLocaleString(poison, poison) === 'Invalid Date';
          let getterError = false;
          try {new Intl.NumberFormat(poison);} catch (error) {getterError = error === sentinel;}
          const invalidLocales = [null, ['en_US'], [1]].every(locales => {
            try {new Intl.NumberFormat(locales); return false;}
            catch (error) {return error instanceof TypeError || error instanceof RangeError;}
          });
          return [invalidDate, getterError, invalidLocales];
        })())"#
            )
            .unwrap(),
            "[true,true,true]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn process_environment_defaults_do_not_read_array_prototype() {
        let mut vm = new_storage_test_vm("https://intl-array-prototype.test/");
        vm.set_process_locale(Some("fr_FR")).unwrap();
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();
        assert_eq!(
            vm.eval_json(
                r#"(() => {
          const sentinel = {};
          const zero = Object.getOwnPropertyDescriptor(Array.prototype, '0');
          const one = Object.getOwnPropertyDescriptor(Array.prototype, '1');
          try {
            for (const key of ['0', '1']) Object.defineProperty(Array.prototype, key, {
              get() {throw sentinel;}, set() {throw sentinel;}, configurable: true
            });
            return new Intl.NumberFormat().resolvedOptions().locale === 'fr-FR' &&
              new Intl.DateTimeFormat().resolvedOptions().timeZone === 'Europe/Paris' &&
              new Intl.DateTimeFormat(undefined, {}).resolvedOptions().timeZone === 'Europe/Paris';
          } finally {
            if (zero) Object.defineProperty(Array.prototype, '0', zero); else delete Array.prototype[0];
            if (one) Object.defineProperty(Array.prototype, '1', one); else delete Array.prototype[1];
          }
        })()"#
            )
            .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn date_and_intl_native_method_descriptors_are_unchanged() {
        let mut vm = new_storage_test_vm("https://date-intl-declarations.test/");
        let probe = r#"JSON.stringify((() => {
          const constructors = ['Collator', 'DateTimeFormat', 'DisplayNames', 'DurationFormat',
            'ListFormat', 'NumberFormat', 'PluralRules', 'RelativeTimeFormat', 'Segmenter'];
          const methods = [[Date, 'parse', 1], ...constructors
            .filter(name => typeof Intl[name] === 'function')
            .map(name => [Intl[name].prototype, 'resolvedOptions', 0])];
          return methods.map(([owner, name, length]) => {
            const descriptor = Object.getOwnPropertyDescriptor(owner, name);
            const method = descriptor.value;
            let nonConstructible = false;
            // Test [[Construct]] without executing the method with an invalid receiver.
            try { Reflect.construct(function() {}, [], method); }
            catch (error) { nonConstructible = error instanceof TypeError; }
            return [method.name === name, method.length === length,
              !descriptor.enumerable, descriptor.writable, descriptor.configurable,
              !Object.hasOwn(method, 'prototype'), nonConstructible];
          });
        })())"#;
        for timezone in [None, Some("Europe/Paris"), None] {
            vm.set_process_timezone(timezone).unwrap();
            let rows: Vec<Vec<bool>> = serde_json::from_str(&vm.eval_json(probe).unwrap()).unwrap();
            assert!(
                rows.len() >= 9,
                "Date and native Intl methods must be covered"
            );
            for (index, row) in rows.into_iter().enumerate() {
                assert_eq!(row, vec![true; 7], "method {index}, timezone {timezone:?}");
            }
        }

        vm.close().unwrap();
    }

    #[test]
    fn process_environment_preserves_native_date_and_intl_coercion() {
        let mut vm = new_storage_test_vm("https://date-intl-raw-arguments.test/");
        let probe = r#"JSON.stringify((() => {
          const sentinel = {};
          const poison = {[Symbol.toPrimitive]() { throw sentinel; }};
          const ignored = typeof Date(poison) === 'string' &&
            typeof Date.call(poison, poison) === 'string';
          const conversions = [];
          const fields = [2024, 0, 2, 3, 4, 5, 6].map((value, index) => ({
            [Symbol.toPrimitive](hint) { conversions.push(`${index}:${hint}`); return value; }
          }));
          class DerivedDate extends Date {}
          const date = new DerivedDate(...fields, poison);
          const localFields = [date.getFullYear(), date.getMonth(), date.getDate(),
            date.getHours(), date.getMinutes(), date.getSeconds(), date.getMilliseconds()];
          class DerivedFormat extends Intl.DateTimeFormat {}
          const format = new DerivedFormat('en-US', {timeZone: 'UTC'});
          const callable = [Intl.Collator, Intl.DateTimeFormat, Intl.NumberFormat].every(
            Ctor => Ctor('en-US') instanceof Ctor);
          const constructOnly = ['DisplayNames', 'DurationFormat', 'ListFormat',
            'PluralRules', 'RelativeTimeFormat', 'Segmenter'].every(name => {
              const Ctor = Intl[name];
              if (typeof Ctor !== 'function') return true;
              try { Ctor(poison, poison); return false; }
              catch (error) { return error instanceof TypeError; }
            });
          return [ignored, conversions, localFields,
            Object.getPrototypeOf(date) === DerivedDate.prototype,
            Object.getPrototypeOf(format) === DerivedFormat.prototype,
            callable, constructOnly, Number.isNaN(Date.parse()),
            Number.isNaN(+new Date(undefined)), Number.isFinite(+new Date()),
            Date.parse('2024-01-01T00:00:00Z', poison) === 1704067200000];
        })())"#;
        for (locale, timezone) in [
            (None, None),
            (Some("fr_FR"), Some("America/New_York")),
            (Some("zh_Hant_TW"), Some("Asia/Shanghai")),
            (None, None),
        ] {
            vm.set_process_locale(locale).unwrap();
            vm.set_process_timezone(timezone).unwrap();
            assert_eq!(
                vm.eval_json(probe).unwrap(),
                r#"[true,["0:number","1:number","2:number","3:number","4:number","5:number","6:number"],[2024,0,2,3,4,5,6],true,true,true,true,true,true,true,true]"#,
                "locale {locale:?}, timezone {timezone:?}"
            );
        }

        vm.close().unwrap();
    }

    #[test]
    fn process_environment_preserves_native_datetime_options() {
        let mut vm = new_storage_test_vm("https://native-datetime-options.test/");
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();
        let result = vm
            .eval_json(
                r#"JSON.stringify((() => {
          const keys = ['get', 'timeZone'];
          const before = keys.map(key => Object.getOwnPropertyDescriptor(Object.prototype, key));
          const sentinel = {};
          const date = new Date('2024-01-01T00:00:00Z');
          const methods = ['toLocaleString', 'toLocaleDateString', 'toLocaleTimeString'];
          const frozen = Object.freeze({timeZone: undefined});
          const noGetter = Object.defineProperty({}, 'timeZone', {get: undefined});
          const receivers = [];
          const accessor = Object.freeze({get timeZone() {
            receivers.push(this === accessor); return undefined;
          }});
          const cases = [
            ['undefined', undefined], ['empty-object', {}], ['number', 42],
            ['boolean', true], ['string', ''], ['symbol', Symbol()], ['bigint', 1n],
            ['frozen', frozen], ['getterless', noGetter], ['accessor', accessor],
            ['inherited-setter', Object.create({set timeZone(value) { throw sentinel; }})],
            ['explicit', {timeZone: 'UTC'}, 'UTC'],
            ['frozen-explicit', Object.freeze({timeZone: 'UTC'}), 'UTC']
          ];
          try {
            // Native option reads must not introduce writes through inherited setters.
            for (const key of keys) Object.defineProperty(Object.prototype, key, {
              set() { throw sentinel; }, configurable: true
            });
            const rows = cases.map(([name, options, zone = 'Europe/Paris']) => [name, [
              new Intl.DateTimeFormat('en-US', options).resolvedOptions().timeZone === zone,
              ...methods.map(method =>
                date[method]('en-US', options) === date[method]('en-US', {timeZone: zone}))
            ]]);
            let nullRejected = false;
            try {new Intl.DateTimeFormat('en-US', null);}
            catch (error) {nullRejected = error instanceof TypeError;}
            rows.push(['null-rejected', [nullRejected]],
              ['getter-receivers', [receivers.length > 0 && receivers.every(value => value)]],
              ['frozen-unmodified', [frozen.timeZone === undefined]]);
            return rows;
          } finally {
            keys.forEach((key, index) => {
              if (before[index]) Object.defineProperty(Object.prototype, key, before[index]);
              else delete Object.prototype[key];
            });
          }
        })())"#,
            )
            .unwrap();
        let rows: Vec<(String, Vec<bool>)> = serde_json::from_str(&result).unwrap();
        assert_eq!(rows.len(), 16);
        for (name, checks) in rows {
            assert!(
                !checks.is_empty() && checks.iter().all(|passed| *passed),
                "native options case {name}: {checks:?}"
            );
        }

        vm.close().unwrap();
    }

    #[test]
    fn native_icu_locale_ids_drive_default_intl_behavior() {
        let mut vm = new_storage_test_vm("https://icu-locale-defaults.test/");
        vm.set_process_timezone(Some("UTC")).unwrap();
        for (locale, language_tag) in [
            ("en_US", "en-US"),
            ("fr_FR", "fr-FR"),
            ("zh_Hant_TW", "zh-Hant-TW"),
            ("en_US_POSIX", "en-US"),
            ("de_DE@collation=phonebook", "de-DE-u-co-phonebk"),
            ("th_TH@calendar=buddhist", "th-TH-u-ca-buddhist"),
            ("ar_EG@numbers=latn", "ar-EG-u-nu-latn"),
        ] {
            vm.set_process_locale(Some(locale)).unwrap();
            let result = vm.eval_json(&format!(
                r#"(() => {{
                  const tag = {language_tag:?};
                  const date = new Date('2024-01-01T00:00:00Z');
                  return JSON.stringify([
                    new Intl.NumberFormat().format(1234.5) === new Intl.NumberFormat(tag).format(1234.5),
                    new Intl.DateTimeFormat().format(date) === new Intl.DateTimeFormat(tag).format(date),
                    new Intl.Collator().compare('ä', 'ae') === new Intl.Collator(tag).compare('ä', 'ae'),
                    date.toLocaleString() === date.toLocaleString(tag),
                    date.toLocaleDateString() === date.toLocaleDateString(tag),
                    date.toLocaleTimeString() === date.toLocaleTimeString(tag),
                    new Intl.NumberFormat('ja-JP').resolvedOptions().locale === 'ja-JP'
                  ]);
                }})()"#
            ));
            assert_eq!(
                result.unwrap(),
                "[true,true,true,true,true,true,true]",
                "{locale}"
            );
        }

        vm.close().unwrap();
    }

    #[test]
    fn emulation_date_unicode_and_invalid_input_stays_invalid() {
        let mut vm = new_storage_test_vm("https://unicode-date-input.test/");
        let probe = r#"JSON.stringify([
          '你好', '🙂', '+你好啊', '-🙂abc', '2024-你好', '\ud800', '\udfff',
          '2024-13-01', '2024-01-32', '2024-01-01Tgarbage', '-000000-01-01T00:00:00'
        ].map(input => [Number.isNaN(Date.parse(input)), new Date(input).toString()]))"#;
        let expected = serde_json::to_string(&vec![(true, "Invalid Date"); 11]).unwrap();
        assert_eq!(vm.eval_json(probe).unwrap(), expected);
        for timezone in ["UTC", "Europe/Paris", "America/New_York", "Asia/Shanghai"] {
            vm.set_process_timezone(Some(timezone)).unwrap();
            assert_eq!(vm.eval_json(probe).unwrap(), expected, "{timezone}");
        }

        vm.close().unwrap();
    }

    #[test]
    fn emulation_date_local_grammar_and_coercion_preserve_native_contracts() {
        let mut vm = new_storage_test_vm("https://local-date-input.test/");
        for timezone in ["UTC", "Europe/Paris", "America/New_York", "Asia/Shanghai"] {
            vm.set_process_timezone(Some(timezone)).unwrap();
            let result = vm
                .eval_json(
                    r#"(() => {
              const inputs = [
                ['00:00:00 Jan-01-2024', 1], ['00:00:00 01-01-2024', 1],
                ['00:00 Jan-01-2024', 1], ['00:00:00.000 Jan-01-2024', 1],
                ['00:00:00 January-01-2024', 1], ['00:00:00 Jan-01-2024 (PST)', 1],
                ['Tue Jan 02 2024 00:00:00', 2], ['Thu Jan 04 2024 00:00:00', 4],
                ['Sat Jan 06 2024 00:00:00', 6], ['Jan 02 2024 (PST)', 2],
                ['Jan 02 2024 (PST (ignored)', 2], [' 2024-01-02 ', 2],
                ['2024-01-02T00:00:00', 2], ['2024-01-02t00:00:00', 2],
                ['Jan 02 2024\0PST', 2], ['2024-01-02T00:00:00\0Z', 2]
              ];
              const localFields = inputs.every(([input, day]) =>
                Date.parse(input) === +new Date(2024, 0, day) &&
                +new Date(input) === +new Date(2024, 0, day));
              const conversions = [];
              const parsed = Date.parse({[Symbol.toPrimitive](hint) {
                conversions.push(hint); return 'Tue Jan 02 2024 00:00:00';
              }});
              const sentinel = {};
              let exceptionPreserved = false;
              try { Date.parse({toString() { throw sentinel; }}); }
              catch (error) { exceptionPreserved = error === sentinel; }
              let symbolRejected = false;
              try { Date.parse(Symbol()); }
              catch (error) { symbolRejected = error instanceof TypeError; }
              return JSON.stringify([localFields, conversions,
                parsed === +new Date(2024, 0, 2), exceptionPreserved, symbolRejected]);
            })()"#,
                )
                .unwrap();
            assert_eq!(result, r#"[true,["string"],true,true,true]"#, "{timezone}");
        }

        vm.close().unwrap();
    }

    #[test]
    fn emulation_timezone_does_not_change_option_get_order_or_exceptions() {
        let mut vm = new_storage_test_vm("https://intl-option-read-order.test/");
        // Capture native behavior in this same V8, without hard-coding the list of
        // options that a particular V8 release implements or reads more than once.
        let probe = r#"JSON.stringify((() => {
          const date = new Date('2024-01-01T00:00:00Z');
          return ['Intl', 'toLocaleString', 'toLocaleDateString', 'toLocaleTimeString'].map(method => {
            const call = options => method === 'Intl'
              ? new Intl.DateTimeFormat('en-US', options) : date[method]('en-US', options);
            const reads = [];
            const receivers = [];
            const target = Object.freeze({timeZone: undefined,
              get year() { receivers.push(this === options); return 'numeric'; }
            });
            const options = new Proxy(target, {
              get(target, key, receiver) {
                reads.push(String(key)); return Reflect.get(target, key, receiver);
              }
            });
            call(options);
            const sentinel = {};
            let throwsSame = false;
            let count = 0;
            try { call(Object.freeze({get timeZone() { count++; throw sentinel; }})); }
            catch (error) { throwsSame = error === sentinel; }
            return [reads, receivers, throwsSame, count];
          });
        })())"#;
        let baseline = vm.eval_json(probe).unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(&baseline).unwrap();
        assert_eq!(rows.len(), 4);
        for row in rows {
            assert_eq!(row[2], true, "the original thrown value must propagate");
            assert_eq!(row[3], 1, "a throwing timeZone getter is read once");
        }
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();
        assert_eq!(vm.eval_json(probe).unwrap(), baseline);
        vm.set_process_timezone(None).unwrap();
        assert_eq!(vm.eval_json(probe).unwrap(), baseline);

        vm.close().unwrap();
    }

    #[test]
    fn emulation_date_parsing_preserves_native_explicit_legacy_timezones() {
        let mut vm = new_storage_test_vm("https://legacy-date-zones.test/");
        vm.eval_json(
            r#"globalThis.explicitDateInputs = [
          'Mon Jan 01 2024 00:00:00 PST', 'Mon Jan 01 2024 00:00:00 EST',
          'Mon Jan 01 2024 00:00:00 PDT', 'Mon Jan 01 2024 00:00:00 EDT',
          'Mon Jan 01 2024 00:00:00 CST', 'Mon Jan 01 2024 00:00:00 CDT',
          'Mon Jan 01 2024 00:00:00 MST', 'Mon Jan 01 2024 00:00:00 MDT',
          'Mon Jan 01 2024 00:00:00 UT', 'Mon Jan 01 2024 00:00:00 UTC',
          'Mon Jan 01 2024 00:00:00 GMT', 'Mon Jan 01 2024 00:00:00 Z',
          'Mon Jan 01 2024 00:00:00 +0530', 'Mon Jan 01 2024 00:00:00 -04:00',
          '2024-01-01T00:00:00Z', '2024-01-01T00:00:00+02:00',
          '2024', '2024-01', '2024-01-01', '+002024-01-01', '2024-01-01\0PST',
          'Mon Jan 01 2024 00:00:00 PST (Pacific Standard Time)'
        ]; JSON.stringify(explicitDateInputs.map(Date.parse))"#,
        )
        .unwrap();
        let probe = "JSON.stringify(explicitDateInputs.map(input => [Date.parse(input), +new Date(input)]))";
        let baseline = vm.eval_json(probe).unwrap();
        for timezone in ["UTC", "Europe/Paris", "America/New_York", "Asia/Shanghai"] {
            vm.set_process_timezone(Some(timezone)).unwrap();
            assert_eq!(vm.eval_json(probe).unwrap(), baseline, "{timezone}");
        }

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_date_locale {
    use super::*;

    #[test]
    fn date_locale_methods_use_shared_time_formatting_surface() {
        let mut vm = new_storage_test_vm("https://date-locale-formatting.test/");
        vm.set_process_timezone(Some("UTC")).unwrap();

        let us = vm
            .eval_json(
                r#"
    (() => {
      const date = new Date(0);
      const expected = new Intl.DateTimeFormat(undefined, {
        year: "numeric",
        month: "numeric",
        day: "numeric",
        hour: "numeric",
        minute: "numeric",
        second: "numeric"
      }).format(date);
      return JSON.stringify([date.toLocaleString(), expected]);
    })()
    "#,
            )
            .expect("default Date locale formatting should evaluate");
        let values: Vec<String> =
            serde_json::from_str(&us).expect("locale output pair should decode");
        assert_eq!(values[0], values[1]);

        vm.set_process_locale(Some("fr-FR")).unwrap();
        vm.set_process_timezone(Some("Asia/Shanghai")).unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const date = new Date(0);
      const internalNames = () => Object.getOwnPropertyNames(globalThis)
        .filter(name => name === "__moliLocaleOverride" || name === "__moliTimeZoneOverride")
        .sort()
        .join(",");
      const initialSlots = internalNames();
      globalThis.__moliLocaleOverride = "en-US";
      globalThis.__moliTimeZoneOverride = "UTC";
      return JSON.stringify({
        initialSlots,
        spoofedSlots: internalNames(),
        intl: [
          Intl.DateTimeFormat().resolvedOptions().locale,
          Intl.DateTimeFormat().resolvedOptions().timeZone
        ].join("|"),
        formatted: [
          date.toLocaleString(),
          date.toLocaleDateString(),
          date.toLocaleTimeString(),
          new Date(NaN).toLocaleString()
        ].join("|")
      });
    })()
    "#,
            )
            .expect("Date locale methods should evaluate");

        assert_eq!(
            result,
            r#"{"initialSlots":"","spoofedSlots":"__moliLocaleOverride,__moliTimeZoneOverride","intl":"fr-FR|Asia/Shanghai","formatted":"01/01/1970 08:00:00|01/01/1970|08:00:00|Invalid Date"}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn emulation_defaults_drive_real_intl_and_local_date_operations() {
        let mut vm = new_storage_test_vm("https://date-locale-emulation-surface.test/");
        let baseline = vm
            .eval_json(
                r#"
    (() => {
      const date = new Date('2024-01-01T00:00:00Z');
      return JSON.stringify([
        new Intl.NumberFormat().resolvedOptions().locale,
        new Intl.DateTimeFormat().resolvedOptions().timeZone,
        date.getTimezoneOffset(),
        date.getFullYear(),
        date.getMonth(),
        date.getDate(),
        date.getDay(),
        date.getHours(),
        date.getMinutes(),
        date.getSeconds(),
        date.getMilliseconds(),
        date.toString(),
        date.toDateString(),
        date.toTimeString()
      ]);
    })()
    "#,
            )
            .expect("baseline Intl and Date surfaces should evaluate");
        vm.set_process_locale(Some("fr-FR")).unwrap();
        vm.set_process_timezone(Some("Europe/Paris")).unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const winter = new Date('2024-01-01T00:00:00Z');
      const summer = new Date('2024-07-01T00:00:00Z');
      return JSON.stringify({
        locales: [
          new Intl.Collator().resolvedOptions().locale,
          new Intl.DateTimeFormat().resolvedOptions().locale,
          new Intl.NumberFormat().resolvedOptions().locale,
          new Intl.PluralRules().resolvedOptions().locale
        ],
        timezone: new Intl.DateTimeFormat().resolvedOptions().timeZone,
        formattedAsFrench: new Intl.NumberFormat().format(1.5).endsWith(',5'),
        winter: [winter.getTimezoneOffset(), winter.getHours(), winter.getDate()],
        summer: [summer.getTimezoneOffset(), summer.getHours(), summer.getDate()],
        strings: [winter.toString(), winter.toDateString(), winter.toTimeString()],
        explicit: [
          new Intl.NumberFormat('en-US').resolvedOptions().locale,
          new Intl.DateTimeFormat('en-US', { timeZone: 'UTC' }).resolvedOptions().timeZone
        ],
        invalidOptions: (() => {
          try { new Intl.DateTimeFormat(undefined, null); return 'accepted'; }
          catch (error) { return error.name; }
        })(),
        navigatorLanguage: navigator.language
      });
    })()
    "#,
            )
            .expect("Intl and Date emulation surfaces should evaluate");

        assert_eq!(
            result,
            r#"{"locales":["fr-FR","fr-FR","fr-FR","fr-FR"],"timezone":"Europe/Paris","formattedAsFrench":true,"winter":[-60,1,1],"summer":[-120,2,1],"strings":["Mon Jan 01 2024 01:00:00 GMT+0100 (heure normale d’Europe centrale)","Mon Jan 01 2024","01:00:00 GMT+0100 (heure normale d’Europe centrale)"],"explicit":["en-US","UTC"],"invalidOptions":"TypeError","navigatorLanguage":"en-US"}"#
        );

        vm.set_process_locale(None).unwrap();
        vm.set_process_timezone(None).unwrap();
        let restored = vm
            .eval_json(
                r#"
    (() => {
      const date = new Date('2024-01-01T00:00:00Z');
      return JSON.stringify([
        new Intl.NumberFormat().resolvedOptions().locale,
        new Intl.DateTimeFormat().resolvedOptions().timeZone,
        date.getTimezoneOffset(),
        date.getFullYear(),
        date.getMonth(),
        date.getDate(),
        date.getDay(),
        date.getHours(),
        date.getMinutes(),
        date.getSeconds(),
        date.getMilliseconds(),
        date.toString(),
        date.toDateString(),
        date.toTimeString()
      ]);
    })()
    "#,
            )
            .expect("restored Intl and Date surfaces should evaluate");
        assert_eq!(restored, baseline);

        vm.close().unwrap();
    }

    #[test]
    fn emulation_preserves_intl_construction_and_complete_local_date_operations() {
        let mut vm = new_storage_test_vm("https://date-locale-native-semantics.test/");
        vm.set_process_locale(Some("fr-FR")).unwrap();
        vm.set_process_timezone(Some("America/New_York")).unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      let timeZoneReads = 0;
      let getterReceiverPreserved = false;
      const options = {
        get timeZone() {
          timeZoneReads += 1;
          getterReceiverPreserved = this === options;
          return undefined;
        }
      };
      const optionFormat = new Intl.DateTimeFormat(undefined, options);

      class DerivedNumberFormat extends Intl.NumberFormat {}
      const numberFormat = new DerivedNumberFormat();
      class DerivedDate extends Date {}
      const derivedDate = new DerivedDate(2024, 0, 1);

      const setter = new Date('2024-01-01T05:00:00Z');
      const setterResult = setter.setHours(12, 34, 56, 789);
      const gapSetter = new Date('2024-03-10T06:30:00Z');
      gapSetter.setHours(2, 30, 0, 0);
      const revived = new Date(NaN);
      revived.setFullYear(2024, 0, 1);

      const explicitLocaleOptions = {
        timeZone: 'UTC', year: 'numeric', month: '2-digit', day: '2-digit',
        hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'
      };
      const explicitLocaleDate = new Date('2024-01-01T00:00:00Z');

      return JSON.stringify({
        intlSubclass: [
          numberFormat instanceof DerivedNumberFormat,
          numberFormat instanceof Intl.NumberFormat,
          Object.getPrototypeOf(numberFormat) === DerivedNumberFormat.prototype,
          numberFormat.resolvedOptions().locale
        ],
        options: [
          timeZoneReads,
          getterReceiverPreserved,
          optionFormat.resolvedOptions().timeZone
        ],
        dateSubclass: [
          derivedDate instanceof DerivedDate,
          derivedDate instanceof Date,
          Object.getPrototypeOf(derivedDate) === DerivedDate.prototype,
          derivedDate.toISOString()
        ],
        constructors: [
          new Date(2024, 0, 1).toISOString(),
          new Date(2024, 6, 1).toISOString(),
          new Date(2024, 2, 10, 2, 30).toISOString(),
          new Date(2024, 10, 3, 1, 30).toISOString()
        ],
        parsing: [
          new Date('2024-01-01T00:00:00').toISOString(),
          new Date(Date.parse('2024-01-01T00:00:00')).toISOString(),
          new Date('2024-01-01').toISOString(),
          new Date('2024-01-01T00:00:00+02:00').toISOString()
        ],
        setters: [setterResult, setter.toISOString(), gapSetter.toISOString(), revived.toISOString()],
        functionCallUsesOverride: /GMT-0[45]00/.test(Date()),
        explicitLocalePreserved:
          explicitLocaleDate.toLocaleString('en-US', explicitLocaleOptions) ===
          new Intl.DateTimeFormat('en-US', explicitLocaleOptions).format(explicitLocaleDate),
        reflection: [
          Date.name,
          Date.length,
          typeof Date.UTC,
          typeof Date.parse,
          Object.getOwnPropertyDescriptor(Date, 'UTC').enumerable,
          Intl.NumberFormat.name,
          Intl.NumberFormat.length,
          typeof Intl.NumberFormat.supportedLocalesOf
        ]
      });
    })()
    "#,
            )
            .expect("native Intl and complete local Date semantics should evaluate");

        assert_eq!(
            result,
            r#"{"intlSubclass":[true,true,true,"fr-FR"],"options":[1,true,"America/New_York"],"dateSubclass":[true,true,true,"2024-01-01T05:00:00.000Z"],"constructors":["2024-01-01T05:00:00.000Z","2024-07-01T04:00:00.000Z","2024-03-10T07:30:00.000Z","2024-11-03T05:30:00.000Z"],"parsing":["2024-01-01T05:00:00.000Z","2024-01-01T05:00:00.000Z","2024-01-01T00:00:00.000Z","2023-12-31T22:00:00.000Z"],"setters":[1704130496789,"2024-01-01T17:34:56.789Z","2024-03-10T07:30:00.000Z","2024-01-01T05:00:00.000Z"],"functionCallUsesOverride":true,"explicitLocalePreserved":true,"reflection":["Date",7,"function","function",false,"NumberFormat",0,"function"]}"#
        );

        vm.close().unwrap();
    }

    #[test]
    fn date_locale_methods_are_declared_on_date_prototype() {
        let mut vm = new_storage_test_vm("https://date-locale-declared.test/");
        vm.set_process_timezone(Some("UTC")).unwrap();

        let result = vm
            .eval_json(
                r#"
    (() => {
      const summarize = name => {
        const descriptor = Object.getOwnPropertyDescriptor(Date.prototype, name);
        const value = descriptor && descriptor.value;
        return [
          name,
          !!descriptor,
          descriptor && descriptor.enumerable,
          descriptor && descriptor.writable,
          descriptor && descriptor.configurable,
          typeof value,
          value && value.name,
          value && value.length
        ].join(":");
      };
      const date = new Date(0);
      const nativeDefault = new Intl.DateTimeFormat(undefined, {
        year: "numeric",
        month: "numeric",
        day: "numeric",
        hour: "numeric",
        minute: "numeric",
        second: "numeric"
      }).format(date);
      return [
        Object.keys(Date.prototype).includes("toLocaleString"),
        summarize("toLocaleString"),
        summarize("toLocaleDateString"),
        summarize("toLocaleTimeString"),
        Date.prototype.toLocaleString.call(date) === nativeDefault
      ].join("|");
    })()
    "#,
            )
            .expect("Date locale method descriptor probe should evaluate");

        assert_eq!(
            result,
            "false|toLocaleString:true:false:true:true:function:toLocaleString:0|toLocaleDateString:true:false:true:true:function:toLocaleDateString:0|toLocaleTimeString:true:false:true:true:function:toLocaleTimeString:0|true"
        );

        vm.close().unwrap();
    }
}
