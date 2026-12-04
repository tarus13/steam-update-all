//! The JavaScript buttons and the expressions that install them in Steam.

/// The desktop button, compiled into the helper.
pub const BUTTON_JS: &str = include_str!("../button/update-all.js");
/// The Big Picture button (Steam-native, for keyboard and controller), compiled in too.
pub const NATIVE_JS: &str = include_str!("../button/native.js");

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

/// A JavaScript expression that runs `js` and installs its `global` object into the window
/// it runs in.
pub fn install_expression(js: &str, global: &str, version: &str) -> String {
    let version = serde_json::Value::String(version.to_owned());
    format!("(() => {{\n{js}\n;return {global}.install(window, {version});\n}})()")
}

/// A JavaScript expression that installs the desktop button `js` into the window it runs in.
pub fn expression_for(js: &str, version: &str) -> String {
    install_expression(js, "HKUpdateAll", version)
}

/// The expression for the built-in desktop button.
pub fn expression() -> String {
    expression_for(BUTTON_JS, &version_of(BUTTON_JS))
}

/// The expression for the built-in Big Picture button (goes into Steam's background context).
pub fn native_expression() -> String {
    install_expression(NATIVE_JS, "HKNative", &version_of(NATIVE_JS))
}

/// Removes whichever button is installed in a window (used by uninstall).
pub const REMOVE_EXPRESSION: &str = "(() => { let r = 'absent'; \
for (const k of ['__hkUpdateAll', '__hkUpdateAllNative']) { const m = window[k]; \
if (m && typeof m.cleanup === 'function') { m.cleanup(); delete window[k]; r = 'removed'; } } \
return r; })()";
