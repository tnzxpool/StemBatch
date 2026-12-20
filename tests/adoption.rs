//! Offline checks of the public interface used in the getting-started guide.
use std::process::Command;

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_stembatch-rs"))
        .args(args)
        .output()
        .expect("launch the StemBatch CLI")
}

#[test]
fn cli_and_library_offer_the_same_guitar_routes() {
    let root = std::env::current_dir().unwrap().canonicalize().unwrap();
    let result = stembatch::studio::select(&root, "other", "guitar").unwrap();
    let out = cli(&["select", ".", "other", "guitar"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    for doc in [&result, &json] {
        assert_eq!(doc["schema"], 1);
        assert_eq!(doc["sourceRole"], "other");
        assert_eq!(doc["targetRole"], "guitar");
        let choices = doc["options"].as_array().unwrap();
        for profile in ["studio-guitar", "cpu6"] {
            let item = choices.iter().find(|c| c["id"] == profile).unwrap();
            assert!(item["ready"].is_boolean());
            assert!(item["model"]["totalBytes"].is_number());
            assert!(item["state"]["engineReady"].is_boolean());
        }
    }
}

#[test]
fn invalid_pair_returns_a_json_error_on_stderr() {
    let out = cli(&["select", ".", "vocals", "kick"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let json: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(json["status"], "error");
    assert!(json["error"].as_str().is_some_and(|s| !s.is_empty()));
}

#[test]
fn every_documented_filter_has_a_catalog_entry() {
    let catalog = stembatch::model_catalog::catalog();
    let profiles = catalog["profiles"].as_array().unwrap();
    for &(source, target, id) in stembatch::studio::FILTERS {
        assert!(
            profiles.iter().any(|row| row["id"] == id),
            "missing {id} for {source} -> {target}"
        );
    }
}
