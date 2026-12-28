//! Settings of the Android project that protect the portfolio.

const MANIFEST: &str = include_str!("../../gen/android/app/src/main/AndroidManifest.xml");
const EXTRACTION_RULES: &str =
    include_str!("../../gen/android/app/src/main/res/xml/data_extraction_rules.xml");

const BUILD: &str = include_str!("../../gen/android/app/build.gradle.kts");

/// The synchronisation needs no other permission as long as the application targets Android 16.
#[test]
fn android_asks_the_user_for_no_permission() {
    let permissions: Vec<_> = MANIFEST.matches("<uses-permission").collect();
    assert_eq!(permissions.len(), 1);
    assert!(MANIFEST.contains(r#"android:name="android.permission.INTERNET""#));
    assert!(BUILD.contains("targetSdk = 36\n"));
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
