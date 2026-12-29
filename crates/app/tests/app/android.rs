//! Settings of the Android project that protect the portfolio.

const MANIFEST: &str = include_str!("../../gen/android/app/src/main/AndroidManifest.xml");
const EXTRACTION_RULES: &str =
    include_str!("../../gen/android/app/src/main/res/xml/data_extraction_rules.xml");

const BUILD: &str = include_str!("../../gen/android/app/build.gradle.kts");

/// The user is only asked for the camera and the notifications. The job that checks the alerts needs
/// two more. The synchronisation needs none as long as the application targets Android 16.
#[test]
fn android_has_no_permission_without_a_reason() {
    let names = |element: &str| -> Vec<&str> {
        let found = MANIFEST.split(element).skip(1);
        found.filter_map(|rest| rest.split('"').nth(1)).collect()
    };
    let permissions = [
        "INTERNET",
        "CAMERA",
        "POST_NOTIFICATIONS",
        "ACCESS_NETWORK_STATE",
        "RECEIVE_BOOT_COMPLETED",
    ];
    let permissions = permissions.map(|name| format!("android.permission.{name}"));
    assert_eq!(names("<uses-permission"), permissions);
    assert!(BUILD.contains("targetSdk = 36\n"));
    // The permission alone would keep phones without a camera away.
    let features = names("<uses-feature");
    assert_eq!(features.len(), 3);
    for feature in features {
        let optional = format!(r#""{feature}" android:required="false""#);
        assert!(MANIFEST.contains(&optional), "{feature}");
    }
}

#[test]
fn android_neither_backs_up_nor_transfers_the_portfolio() {
    assert!(MANIFEST.contains(r#"android:allowBackup="false""#));
    assert!(MANIFEST.contains(r#"android:dataExtractionRules="@xml/data_extraction_rules""#));
    assert!(!EXTRACTION_RULES.contains("<include"));
    for domain in ["root", "file", "database", "sharedpref", "external"] {
        // Once for the backup and once for the transfer.
        let rule = format!(r#"<exclude domain="{domain}" path="." />"#);
        assert_eq!(EXTRACTION_RULES.matches(&rule).count(), 2, "{domain}");
    }
}

/// Other applications can open the window, and nothing else.
#[test]
fn only_the_system_starts_the_job_that_checks_the_alerts() {
    assert_eq!(MANIFEST.matches(r#"android:exported="true""#).count(), 1);
    let service = MANIFEST.split("<service").nth(1).unwrap();
    let service = service.split("/>").next().unwrap();
    assert!(service.contains(r#"android:name=".AlertJob""#));
    assert!(service.contains(r#"android:exported="false""#));
    let permission = r#"android:permission="android.permission.BIND_JOB_SERVICE""#;
    assert!(service.contains(permission));
}

/// The page cannot choose the address, and both systems open the same one.
#[test]
fn the_link_of_the_mood_opens_one_page() {
    const ACTIVITY: &str = include_str!(
        "../../gen/android/app/src/main/java/io/github/robinkd/portfolio/MainActivity.kt"
    );
    const LINKS: &str = include_str!("../../src/links.rs");
    let page = "FEAR_AND_GREED";
    let address = r#""https://edition.cnn.com/markets/fear-and-greed""#;
    assert!(ACTIVITY.contains(&format!("{page} = {address}")));
    assert!(LINKS.contains(&format!("{page}: &str = {address}")));
    assert!(ACTIVITY.contains("fun open(): Boolean {"));
    assert_eq!(ACTIVITY.matches("Uri.parse(").count(), 1);
    assert!(ACTIVITY.contains(&format!("Uri.parse({page})")));
}

/// The code Android starts and the one it calls find each other by their names only.
#[test]
fn the_job_calls_methods_that_exist() {
    const JOB: &str =
        include_str!("../../gen/android/app/src/main/java/io/github/robinkd/portfolio/AlertJob.kt");
    const RUST: &str = include_str!("../../src/android.rs");
    const RULES: &str = include_str!("../../gen/android/app/proguard-rules.pro");
    assert!(JOB.contains("object AlertCheck {"));
    assert!(RULES.contains("-keep class io.github.robinkd.portfolio.AlertCheck {"));
    assert_eq!(RUST.matches("AlertCheck,").count(), 2);
    for method in ["check", "stop"] {
        assert!(JOB.contains(&format!("external fun {method}(")));
        assert!(RUST.contains(&format!("fn {method}(")));
    }
}
