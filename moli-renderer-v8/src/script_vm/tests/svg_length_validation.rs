use super::*;

#[test]
fn svg_length_absolute_unit_roundtrips_preserve_float_precision() {
    let mut vm = new_parsed_test_vm(
        "https://svg-length-absolute-roundtrip.test/",
        "<!doctype html><body><iframe></iframe>",
    );
    // The probe also runs unchanged in Chromium. String formatting and its
    // large-length clamp are recorded separately from float rounding.
    let probe = include_str!("../../../tests/fixtures/svg-length-absolute-roundtrip.js");
    let validate = r#"(rows => {
      const check = (ok, label) => { if (!ok) throw Error(label); };
      const bits = new Int32Array(1);
      const floats = new Float32Array(bits.buffer);
      const ordered = value => {
        floats[0] = value;
        const word = bits[0];
        return word < 0 ? -2147483648 - word : word;
      };
      const near = (actual, expected, label) => {
        check(Number.isFinite(actual) && actual === Math.fround(actual), label + ' finite float');
        check(Math.abs(ordered(actual) - ordered(expected)) <= 1,
          label + ': ' + actual + ' versus ' + expected);
      };
      for (const row of rows) {
        const label = [row.realm, row.kind, row.unit, row.input, row.field].join(':');
        const factor = {cm: 96 / 2.54, in: 96, px: 1}[row.unit];
        const unit = {cm: 6, in: 8, px: 5}[row.unit];
        const input = Math.fround(row.input);
        const specified = row.field === 'value' ? Math.fround(input / factor) : input;
        const user = row.field === 'value' ? input : Math.fround(input * factor);
        check(row.first.unit === unit, label + ' preserved unit');
        check(row.first.specified === specified, label + ' float specified units');
        near(row.first.value, user, label + ' user-unit readback');
        if (row.kind !== 'standalone') {
          check(row.serialized === row.first.text, label + ' reflected text');
        }
        check(row.reparsed.unit === unit, label + ' reparsed unit');
        check(row.reparsed.specified === row.first.specified, label + ' reparsed specified units');
        near(row.reparsed.value, row.first.value, label + ' reparsed user units');
        check(row.pixels.unit === 5, label + ' converted px unit');
        check(row.pixels.value === row.first.value, label + ' converted user units');
        check(row.pixels.specified === row.pixels.value, label + ' converted specified units');
        check(row.roundtrip.unit === unit, label + ' roundtrip unit');
        near(row.roundtrip.value, row.first.value, label + ' roundtrip user units');
        near(row.roundtrip.specified, row.first.specified, label + ' roundtrip specified units');
      }
      return rows.length;
    })"#;
    assert_eq!(
        vm.eval(&format!("{validate}({probe})")).expect(
            "absolute-unit setters, serialization and conversions should retain float precision"
        ),
        "324"
    );
}
