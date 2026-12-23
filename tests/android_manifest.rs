const MANIFEST: &str = include_str!("../packaging/android/AndroidManifest.xml");

const CONFIG_CHANGES: [&str; 19] = [
    "assetsPaths",
    "colorMode",
    "density",
    "fontScale",
    "fontWeightAdjustment",
    "grammaticalGender",
    "keyboard",
    "keyboardHidden",
    "layoutDirection",
    "locale",
    "mcc",
    "mnc",
    "navigation",
    "orientation",
    "screenLayout",
    "screenSize",
    "smallestScreenSize",
    "touchscreen",
    "uiMode",
];

#[test]
fn the_window_shrinks_for_the_soft_keyboard() {
    assert!(native_activity().contains("android:windowSoftInputMode=\"adjustResize\""));
}

fn native_activity() -> &'static str {
    let start = MANIFEST
        .find("android:name=\"android.app.NativeActivity\"")
        .expect("NativeActivity");
    &MANIFEST[start..start + MANIFEST[start..].find('>').expect("tag end")]
}

fn attr(name: &str) -> &'static str {
    let tag = native_activity();
    let key = format!("{name}=\"");
    let from = tag
        .find(&key)
        .unwrap_or_else(|| panic!("{name} is missing"))
        + key.len();
    &tag[from..from + tag[from..].find('"').expect("closing quote")]
}

#[test]
fn a_config_change_never_recreates_the_window() {
    let handled: Vec<&str> = attr("android:configChanges").split('|').collect();
    for change in CONFIG_CHANGES {
        assert!(
            handled.contains(&change),
            "${change} recreates the activity"
        );
    }
}

#[test]
fn the_window_has_no_action_bar() {
    assert!(attr("android:theme").ends_with(".NoActionBar"));
}
