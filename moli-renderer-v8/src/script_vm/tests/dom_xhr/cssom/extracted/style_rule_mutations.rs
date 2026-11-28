use super::*;

#[test]
fn css_style_rule_css_text_invalid_multi_rule_reset_restores_native_rule() {
    let mut vm =
        new_storage_test_vm("https://css-style-rule-css-text-invalid-reset-rollback.test/");

    let initial_length = vm
        .eval(
            r#"
(() => {
  const sheet = new CSSStyleSheet();
  const children = Array.from(
    { length: 1000 },
    (_, index) => `& .child-${index} { opacity: .5; }`
  ).join('\n');
  sheet.replaceSync(`.host { color: red; ${children} } .after { color: black; }`);
  const rule = sheet.cssRules[0];
  const style = rule.style;
  const rules = rule.cssRules;
  const child = rules[0];
  const after = sheet.cssRules[1];
  const before = rule.cssText;

  globalThis.__invalidResetSheet = sheet;
  globalThis.__invalidResetRule = rule;
  globalThis.__invalidResetStyle = style;
  globalThis.__invalidResetRules = rules;
  globalThis.__invalidResetChild = child;
  globalThis.__invalidResetAfter = after;
  globalThis.__invalidResetBefore = before;
  return rules.length;
})()
"#,
        )
        .expect("invalid CSSStyleRule rollback fixture should initialize");
    assert_eq!(initial_length, "1000");

    crate::context_bootstrap::css_stylesheet_runtime::reset_css_rule_wrapper_construction_count_for_test();
    let result = vm
        .eval(
            r#"
(() => {
  const sheet = globalThis.__invalidResetSheet;
  const rule = globalThis.__invalidResetRule;
  const style = globalThis.__invalidResetStyle;
  const rules = globalThis.__invalidResetRules;
  const child = globalThis.__invalidResetChild;
  const after = globalThis.__invalidResetAfter;
  const before = globalThis.__invalidResetBefore;

  rule.cssText = '.host { color: green; } .extra { color: purple; }';
  sheet.insertRule('.temp { color: green; }', 2);
  sheet.deleteRule(2);

  return [
    sheet.cssRules.length,
    sheet.cssRules[0] === rule,
    rule.style === style,
    rule.cssRules === rules,
    rules[0] === child,
    rules.length,
    rule.style.color,
    child.selectorText,
    child.style.opacity,
    rule.cssText === before,
    !rule.cssText.includes('.extra'),
    sheet.cssRules[0].cssText === rule.cssText,
    after.cssText,
  ].join('|');
})()
"#,
        )
        .expect("invalid CSSStyleRule cssText reset should restore attached native state");

    assert_eq!(
        result,
        "2|true|true|true|true|1000|red|& .child-0|0.5|true|true|true|.after { color: black; }"
    );
    assert_eq!(
        crate::context_bootstrap::css_stylesheet_runtime::css_rule_wrapper_construction_count_for_test(),
        0,
        "failed attached cssText replacement must restore only the root wrapper"
    );
}
