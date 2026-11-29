//! End-to-end tests: run the `indus` binary against a mock Indus API.

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use mockito::{Matcher, Server};
use predicates::prelude::*;
use tempfile::TempDir;

const KEY: &str = "test-key";
const PKG: &str = "com.example.app";

/// An `indus` command with a clean environment, an isolated config file, and the API
/// pointed at `server`.
fn indus(server: &Server, home: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("indus").expect("binary built");
    // Strip only our own variables: a full env_clear() breaks Winsock on Windows,
    // which needs SystemRoot.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("INDUS_") {
            cmd.env_remove(name);
        }
    }
    cmd.env("INDUS_CONFIG", home.path().join("config.toml"))
        .env("INDUS_BASE_URL", server.url());
    cmd
}

fn write_file(dir: &Path, name: &str, contents: &[u8]) -> String {
    let path = dir.join(name);
    fs::write(&path, contents).expect("write fixture");
    path.display().to_string()
}

#[test]
fn apps_details_sends_o_bearer_auth_and_prints_json() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let mock = server
        .mock("GET", "/app/details/com.example.app")
        .match_header("authorization", "O-Bearer test-key")
        .with_header("content-type", "application/json")
        .with_body(r#"{"appName":"Example","packageName":"com.example.app"}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "details", "--package", PKG, "-o", "json"])
        .assert()
        .success()
        .stdout(r#"{"appName":"Example","packageName":"com.example.app"}"#.to_owned() + "\n");
    mock.assert();
}

#[test]
fn apps_versions_renders_markdown_table() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/app-versions/com.example.app")
        .with_body(
            r#"[{"versionName":"1.0","versionCode":1},{"versionName":"1.1","versionCode":2}]"#,
        )
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .env("INDUS_PACKAGE", PKG)
        .args(["apps", "versions", "--output", "markdown"])
        .assert()
        .success()
        .stdout("| versionName | versionCode |\n| --- | --- |\n| 1.0 | 1 |\n| 1.1 | 2 |\n");
}

#[test]
fn unauthorized_exits_with_code_3() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/stats/com.example.app")
        .with_status(401)
        .with_body("invalid token")
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "stats", "-p", PKG])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("401").and(predicate::str::contains("invalid token")));
}

const NOT_PUBLISHED: &str = r#"{"message":"The app is not yet published. Developer tools will be available once the app is active.","data":"devTools","status":false}"#;

#[test]
fn unpublished_app_is_not_an_auth_error() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/stats/com.example.app")
        .with_status(403)
        .with_body(NOT_PUBLISHED)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "stats", "-p", PKG])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("the key is valid"));
}

#[test]
fn other_forbidden_exits_with_code_3() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/stats/com.example.app")
        .with_status(403)
        .with_body(r#"{"message":"Forbidden.","data":"Forbidden.","status":false}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "stats", "-p", PKG])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("no access to this package"));
}

#[test]
fn validate_accepts_key_for_unpublished_app() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/details/com.example.app")
        .with_status(403)
        .with_body(NOT_PUBLISHED)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args([
            "auth",
            "status",
            "--validate",
            "-p",
            PKG,
            "--output",
            "json",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains(r#""valid":true"#)
                .and(predicate::str::contains(r#""app_published":false"#)),
        );
}

#[test]
fn server_error_exits_with_code_4() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    server
        .mock("GET", "/app/stats/com.example.app")
        .with_status(500)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "stats", "-p", PKG])
        .assert()
        .code(4);
}

#[test]
fn missing_credentials_explains_how_to_log_in() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    indus(&server, &home)
        .args(["apps", "details", "-p", PKG])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("indus auth login"));
}

#[test]
fn invalid_package_is_a_usage_error() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "details", "-p", "not-a-package"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid package name"));
}

#[test]
fn login_with_config_storage_then_use_profile_defaults() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let mock = server
        .mock("GET", "/app/details/com.example.app")
        .match_header("authorization", "O-Bearer from-stdin")
        .with_body("{}")
        .create();

    indus(&server, &home)
        .args([
            "auth",
            "login",
            "--name",
            "ci",
            "--bypass-keychain",
            "--default-package",
            PKG,
        ])
        .write_stdin("from-stdin\n")
        .assert()
        .success();

    let config = fs::read_to_string(home.path().join("config.toml")).expect("config written");
    assert!(
        config.contains(r#"default_profile = "ci""#),
        "config:\n{config}"
    );

    // No --package and no INDUS_API_KEY: both come from the profile.
    indus(&server, &home)
        .args(["auth", "status", "--validate", "-o", "json"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains(r#""profile":"ci""#)
                .and(predicate::str::contains(r#""valid":true"#)),
        );
    mock.assert();

    indus(&server, &home)
        .args(["auth", "list", "-o", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            r#""name":"ci","default":true,"storage":"config""#,
        ));

    indus(&server, &home)
        .args(["auth", "logout"])
        .assert()
        .success();
    indus(&server, &home)
        .args(["auth", "status"])
        .assert()
        .failure();
}

#[test]
fn upload_apk_posts_multipart_with_release_notes() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let apk = write_file(home.path(), "app-release.apk", b"APK-BYTES");
    let mock = server
        .mock("POST", "/apk/upgrade/com.example.app")
        .match_header("authorization", "O-Bearer test-key")
        .match_header(
            "content-type",
            Matcher::Regex("^multipart/form-data".to_owned()),
        )
        .match_body(Matcher::AllOf(vec![
            Matcher::Regex(r#"name="file"; filename="app-release.apk""#.to_owned()),
            Matcher::Regex("APK-BYTES".to_owned()),
            Matcher::Regex(r#"name="releaseNotes"\r\n\r\nBug fixes"#.to_owned()),
        ]))
        .with_body(r#"{"status":"SUCCESS"}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apk, "-p", PKG, "-n", "Bug fixes", "-o", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("SUCCESS"));
    mock.assert();
}

#[test]
fn upload_aab_includes_keystore_and_secrets_from_env() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let aab = write_file(home.path(), "app.aab", b"AAB-BYTES");
    let mock = server
        .mock("POST", "/aab/upgrade/com.example.app")
        .match_body(Matcher::AllOf(vec![
            Matcher::Regex("AAB-BYTES".to_owned()),
            // "hello" decoded from INDUS_KEYSTORE_BASE64.
            Matcher::Regex(r#"filename="indus-keystore-[^"]*\.jks"[\s\S]*hello"#.to_owned()),
            Matcher::Regex(r#"name="keystorePassword"\r\n\r\nstorepass"#.to_owned()),
            Matcher::Regex(r#"name="keystoreAlias"\r\n\r\nupload"#.to_owned()),
            Matcher::Regex(r#"name="keyPassword"\r\n\r\nkeypass"#.to_owned()),
        ]))
        .with_body(r#"{"status":"SUCCESS"}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .env("INDUS_KEYSTORE_BASE64", "aGVsbG8=")
        .env("INDUS_KEYSTORE_PASSWORD", "storepass")
        .env("INDUS_KEY_ALIAS", "upload")
        .env("INDUS_KEY_PASSWORD", "keypass")
        .args(["upload", &aab, "-p", PKG])
        .assert()
        .success();
    mock.assert();
}

#[test]
fn upload_dry_run_does_not_call_the_api() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let apks = write_file(home.path(), "app.apks", b"APKS");
    let mock = server.mock("POST", Matcher::Any).expect(0).create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apks, "-p", PKG, "--dry-run", "-o", "json"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains(r#""type":"apks""#)
                .and(predicate::str::contains("/apks/upgrade/com.example.app"))
                .and(predicate::str::contains(r#""size_bytes":4"#)),
        );
    mock.assert();
}

#[test]
fn upload_rejects_mismatched_type() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let apk = write_file(home.path(), "app.apk", b"x");
    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apk, "--type", "aab", "-p", PKG])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("does not match"));
}

#[test]
fn apps_apks_hits_the_apk_management_endpoint() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let mock = server
        .mock("GET", "/app/versions/com.example.app")
        .with_body(r#"{"data":[{"version_code":7,"reviewState":"LIVE"}]}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["apps", "apks", "-p", PKG, "-o", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""version_code":7"#));
    mock.assert();
}

#[test]
fn metadata_update_puts_localized_json() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let desc = write_file(home.path(), "hi.txt", "  हिंदी विवरण\n".as_bytes());
    let mock = server
        .mock("PUT", "/app/metadata/com.example.app")
        .match_header("authorization", "O-Bearer test-key")
        .match_header("content-type", "application/json")
        .match_body(Matcher::Json(serde_json::json!({
            "title": [{ "language": "en", "value": "My App", "country": "IN" }],
            "description": [
                { "language": "en", "value": "Great app", "country": "IN" },
                { "language": "hi", "value": "हिंदी विवरण", "country": "IN" }
            ]
        })))
        .with_body(r#"{"message":"ok","appId":42}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args([
            "metadata",
            "update",
            "-p",
            PKG,
            "--title",
            "en=My App",
            "--description",
            "en=Great app",
            "--description-file",
            &format!("hi={desc}"),
            "-o",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""appId":42"#));
    mock.assert();
}

#[test]
fn metadata_update_requires_some_text() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["metadata", "update", "-p", PKG])
        .assert()
        .code(2);
}

#[test]
fn review_cancel_posts_version_id() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let mock = server
        .mock("POST", "/review/cancel/com.example.app")
        .match_body(Matcher::Json(serde_json::json!({ "id": "V12345678" })))
        .with_body(r#"{"message":"cancelled","appId":42}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args([
            "review",
            "cancel",
            "-p",
            PKG,
            "--id",
            "V12345678",
            "-o",
            "json",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("cancelled"));
    mock.assert();
}

#[test]
fn conflict_explains_how_to_cancel_the_review() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let apk = write_file(home.path(), "app.apk", b"x");
    server
        .mock("POST", "/apk/upgrade/com.example.app")
        .with_status(409)
        .with_body(r#"{"message":"App already in review"}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apk, "-p", PKG])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("indus review cancel"));
}

#[test]
fn stream_upload_sends_raw_body_with_v3_header() {
    let mut server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let apks = write_file(home.path(), "app.apks", b"RAW-APKS-BYTES");
    let mock = server
        .mock("POST", "/apks/upgrade/com.example.app")
        .match_header("accept-version", "3.0.0")
        .match_header("content-type", "application/octet-stream")
        .match_body("RAW-APKS-BYTES")
        .with_body(r#"{"message":"ok"}"#)
        .create();

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apks, "-p", PKG, "--stream"])
        .assert()
        .success();
    mock.assert();
}

#[test]
fn stream_upload_rejects_aab_and_release_notes() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let aab = write_file(home.path(), "app.aab", b"x");
    let apk = write_file(home.path(), "app.apk", b"x");

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &aab, "-p", PKG, "--stream"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("APK and APKS only"));

    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &apk, "-p", PKG, "--stream", "-n", "notes"])
        .assert()
        .code(2);
}

#[test]
fn aab_without_keystore_is_rejected_before_upload() {
    let server = Server::new();
    let home = TempDir::new().expect("temp dir");
    let aab = write_file(home.path(), "app.aab", b"x");
    indus(&server, &home)
        .env("INDUS_API_KEY", KEY)
        .args(["upload", &aab, "-p", PKG])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "AAB uploads need the signing keystore",
        ));
}
