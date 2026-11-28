#[path = "script_vm_web_api/abort_signal_statics.rs"]
mod abort_signal_statics;
#[path = "script_vm_web_api/adopted_style_sheets.rs"]
mod adopted_style_sheets;
#[path = "script_vm_web_api/attr_node_native_dispatch.rs"]
mod attr_node_native_dispatch;
#[path = "script_vm_web_api/console.rs"]
mod console;
#[path = "script_vm_web_api/document_node_factory_realms.rs"]
mod document_node_factory_realms;
#[path = "script_vm_web_api/event_prototype_attributes.rs"]
mod event_prototype_attributes;
#[path = "script_vm_web_api/fontface_descriptors.rs"]
mod fontface_descriptors;
#[path = "script_vm_web_api/gamepad.rs"]
mod gamepad;
#[path = "script_vm_web_api/ice_candidate.rs"]
mod ice_candidate;
#[path = "script_vm_web_api/ice_error_event.rs"]
mod ice_error_event;
#[path = "script_vm_web_api/input_event_init.rs"]
mod input_event_init;
#[path = "script_vm_web_api/keyboard_event_init.rs"]
mod keyboard_event_init;
#[path = "script_vm_web_api/media_attribute_namespaces.rs"]
mod media_attribute_namespaces;
#[path = "script_vm_web_api/media_devices.rs"]
mod media_devices;
#[path = "script_vm_web_api/page_reveal.rs"]
mod page_reveal;
#[path = "script_vm_web_api/performance_memory.rs"]
mod performance_memory;
#[path = "script_vm_web_api/retained_simple_targets.rs"]
mod retained_simple_targets;
#[path = "script_vm_web_api/rtc_error.rs"]
mod rtc_error;
#[path = "script_vm_web_api/rtc_peer_dictionary.rs"]
mod rtc_peer_dictionary;
#[path = "script_vm_web_api/rtp_capabilities.rs"]
mod rtp_capabilities;
#[path = "script_vm_web_api/session_description.rs"]
mod session_description;
#[path = "script_vm_web_api/shadow_root_init.rs"]
mod shadow_root_init;
#[path = "script_vm_web_api/speech_synthesis.rs"]
mod speech_synthesis;
#[path = "script_vm_web_api/storage_event_init.rs"]
mod storage_event_init;
#[path = "script_vm_web_api/value_events.rs"]
mod value_events;
#[path = "script_vm_web_api/webrtc.rs"]
mod webrtc;
#[path = "script_vm_web_api/window_legacy_objects.rs"]
mod window_legacy_objects;
#[path = "script_vm_web_api/worker_options.rs"]
mod worker_options;

#[path = "script_vm_web_api/basic_event_init.rs"]
mod basic_event_init;
#[path = "script_vm_web_api/crypto_subtle_aes.rs"]
mod crypto_subtle_aes;
#[path = "script_vm_web_api/crypto_subtle_digest.rs"]
mod crypto_subtle_digest;
#[path = "script_vm_web_api/crypto_subtle_hkdf_pbkdf.rs"]
mod crypto_subtle_hkdf_pbkdf;
#[path = "script_vm_web_api/crypto_subtle_hmac.rs"]
mod crypto_subtle_hmac;
#[path = "script_vm_web_api/crypto_subtle_jwk.rs"]
mod crypto_subtle_jwk;
#[path = "script_vm_web_api/crypto_subtle_other.rs"]
mod crypto_subtle_other;
#[path = "script_vm_web_api/crypto_subtle_x25519.rs"]
mod crypto_subtle_x25519;
#[path = "script_vm_web_api/font_face_event_init.rs"]
mod font_face_event_init;
#[path = "script_vm_web_api/navigation_event_init.rs"]
mod navigation_event_init;
#[path = "script_vm_web_api/notification_init.rs"]
mod notification_init;
#[path = "script_vm_web_api/payload_event_init.rs"]
mod payload_event_init;
#[path = "script_vm_web_api/pointing_event_init.rs"]
mod pointing_event_init;
#[path = "script_vm_web_api/rtc_dictionary_init.rs"]
mod rtc_dictionary_init;
#[path = "script_vm_web_api/value_event_init.rs"]
mod value_event_init;
#[path = "script_vm_web_api/view_transition_dictionary.rs"]
mod view_transition_dictionary;

use moli_renderer_v8::test_support::ScriptVmFixture;

fn new_html_fixture() -> ScriptVmFixture {
    ScriptVmFixture::new_html("<!doctype html><html><body></body></html>")
        .expect("ScriptVm fixture should initialize")
}

fn new_storage_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, "<!doctype html><html><body></body></html>")
        .expect("ScriptVm fixture should initialize")
}

fn new_storage_html_test_vm(url: &str) -> ScriptVmFixture {
    new_storage_test_vm(url)
}

fn new_parsed_test_vm(url: &str, markup: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, markup).expect("ScriptVm fixture should initialize")
}
