//! The JavaScript button and the expression that installs it in Steam's window.

/// The button code, compiled into the helper.
pub const BUTTON_JS: &str = include_str!("../button/update-all.js");

/// 64-bit FNV-1a hash: a stable fingerprint of the button code.
pub fn fnv1a64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Version tag of the button code. A changed button gets a new tag, so an already-open
/// Steam window swaps to the new code instead of keeping the old one.
pub fn version_of(js: &str) -> String {
    format!("{:016x}", fnv1a64(js.as_bytes()))
}

/// A JavaScript expression that installs `js` into the window it runs in.
pub fn expression_for(js: &str, version: &str) -> String {
    let version = serde_json::Value::String(version.to_owned());
    format!("(() => {{\n{js}\n;return HKUpdateAll.install(window, {version});\n}})()")
}

/// The expression for the built-in button.
pub fn expression() -> String {
    expression_for(BUTTON_JS, &version_of(BUTTON_JS))
}

/// Removes the button from an open Steam window (used by uninstall).
pub const REMOVE_EXPRESSION: &str = "(() => { const m = window.__hkUpdateAll; \
if (m && typeof m.cleanup === 'function') { m.cleanup(); delete window.__hkUpdateAll; return 'removed'; } \
return 'absent'; })()";
