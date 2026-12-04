use steam_update_all::payload::*;

#[test]
fn fnv1a64_matches_reference_values() {
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn version_is_16_hex_digits_and_tracks_the_code() {
    let v = version_of("abc");
    assert_eq!(v.len(), 16);
    assert!(v.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(v, version_of("abc"));
    assert_ne!(v, version_of("abd"));
    assert_eq!(version_of(""), "cbf29ce484222325");
}

#[test]
fn expression_wraps_the_script_and_installs_it() {
    // Must match the wrapper used by tests/js/injection.test.js.
    assert_eq!(
        expression_for("JS", "v1"),
        "(() => {\nJS\n;return HKUpdateAll.install(window, \"v1\");\n})()"
    );
    assert_eq!(
        expression_for("", "a\"b"),
        "(() => {\n\n;return HKUpdateAll.install(window, \"a\\\"b\");\n})()"
    );
}

#[test]
fn built_in_expression_uses_the_button_and_its_version() {
    let e = expression();
    assert!(e.contains(BUTTON_JS));
    assert!(e.contains(&version_of(BUTTON_JS)));
    assert!(BUTTON_JS.contains("const HKUpdateAll"));
}

#[test]
fn remove_expression_cleans_up_both_buttons() {
    assert!(REMOVE_EXPRESSION.contains("cleanup()"));
    assert!(REMOVE_EXPRESSION.contains("'__hkUpdateAll'"));
    assert!(REMOVE_EXPRESSION.contains("'__hkUpdateAllNative'"));
    assert!(REMOVE_EXPRESSION.contains("'removed'"));
    assert!(REMOVE_EXPRESSION.contains("'absent'"));
}

#[test]
fn big_picture_expression_installs_the_native_button() {
    assert_eq!(
        install_expression("JS", "G", "v"),
        "(() => {\nJS\n;return G.install(window, \"v\");\n})()"
    );
    let e = native_expression();
    assert!(e.contains(NATIVE_JS));
    assert!(e.contains("return HKNative.install(window, "));
    assert!(e.contains(&version_of(NATIVE_JS)));
    assert!(NATIVE_JS.contains("const HKNative"));
}
