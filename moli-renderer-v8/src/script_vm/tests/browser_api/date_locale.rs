use super::*;

#[test]
fn process_environment_defaults_reach_existing_and_new_isolates_without_wrapping_builtins() {
    let owner = moli_v8_platform::ProcessEnvironmentOwner::default();
    let mut peer = new_storage_test_vm("https://environment-peer.test/");
    let defaults = r#"JSON.stringify([
        new Intl.NumberFormat().resolvedOptions().locale,
        new Intl.DateTimeFormat().resolvedOptions().timeZone,
        new Date('2024-01-01T00:00:00Z').getTimezoneOffset()
    ])"#;
    let baseline = peer.eval(defaults).unwrap();
    peer.eval(
        r#"globalThis.originalDate = Date;
        globalThis.originalParse = Date.parse;
        globalThis.originalIntl = Intl.DateTimeFormat;
        globalThis.savedFormatter = new Intl.DateTimeFormat();
        globalThis.savedZone = savedFormatter.resolvedOptions().timeZone;
        globalThis.savedDate = new Date('2024-01-01T00:00:00Z');"#,
    )
    .unwrap();
    owner.set_locale(Some("fr_FR")).unwrap();
    owner.set_timezone(Some("Europe/Paris")).unwrap();
    assert_eq!(
        peer.eval(defaults).unwrap(),
        r#"["fr-FR","Europe/Paris",-60]"#
    );
    let mut late = new_storage_test_vm("https://environment-late.test/");
    assert_eq!(late.eval(defaults).unwrap(), peer.eval(defaults).unwrap());
    assert_eq!(
        peer.eval(
            r#"JSON.stringify([
        Date === originalDate, Date.parse === originalParse,
        Intl.DateTimeFormat === originalIntl,
        Function.prototype.toString.call(Date).includes('[native code]'),
        savedFormatter.resolvedOptions().timeZone === savedZone,
        savedDate.getTimezoneOffset() === -60
    ])"#
        )
        .unwrap(),
        "[true,true,true,true,true,true]"
    );
    drop(owner);
    assert_eq!(peer.eval(defaults).unwrap(), baseline);
    assert_eq!(late.eval(defaults).unwrap(), baseline);
}

#[test]
fn process_environment_claim_conflicts_and_failed_updates_leave_the_default_unchanged() {
    let peer_owner = moli_v8_platform::ProcessEnvironmentOwner::default();
    let owner = moli_v8_platform::ProcessEnvironmentOwner::default();
    let mut peer = new_storage_test_vm("https://environment-other.test/");
    let probe = r#"JSON.stringify([
        new Intl.NumberFormat().resolvedOptions().locale,
        new Intl.DateTimeFormat().resolvedOptions().timeZone
    ])"#;
    let baseline = peer.eval(probe).unwrap();
    owner.set_locale(Some("fr_FR")).unwrap();
    owner.set_timezone(Some("Europe/Paris")).unwrap();
    assert!(peer_owner.set_locale(Some("fr_FR")).is_err());
    assert!(peer_owner.set_locale(None).is_err());
    assert!(peer_owner.set_timezone(Some("Asia/Shanghai")).is_err());
    // Success without ownership must neither reset nor resurrect the claim.
    peer_owner.set_timezone(Some("Europe/Paris")).unwrap();
    peer_owner.set_timezone(None).unwrap();
    for invalid in ["_@invalid", "fr_FR\0en_US"] {
        assert!(owner.set_locale(Some(invalid)).is_err());
    }
    for invalid in ["Mars/Olympus", "Etc/Unknown", "UTC\0Europe/Paris"] {
        assert!(owner.set_timezone(Some(invalid)).is_err());
    }
    assert_eq!(peer.eval(probe).unwrap(), r#"["fr-FR","Europe/Paris"]"#);
    drop(owner);
    assert_eq!(peer.eval(probe).unwrap(), baseline);
    peer_owner.set_locale(Some("de_DE")).unwrap();
    peer_owner.set_timezone(Some("Asia/Shanghai")).unwrap();
    assert_eq!(peer.eval(probe).unwrap(), r#"["de-DE","Asia/Shanghai"]"#);
    peer_owner.set_locale(None).unwrap();
    peer_owner.set_timezone(None).unwrap();
    assert_eq!(peer.eval(probe).unwrap(), baseline);
}
