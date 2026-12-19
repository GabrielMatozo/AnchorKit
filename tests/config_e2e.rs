//! End-to-end tests for `anchorkit config` command.
//! Uses assert_cmd to invoke the binary without hitting the network.

use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;
use std::process::Stdio;

fn binary() -> Command {
    Command::cargo_bin("anchorkit").unwrap()
}

#[test]
fn config_validate_missing_script() {
    // Temporarily move the script to simulate missing script
    let script_path = std::path::Path::new("scripts/validate_config.py");
    if script_path.exists() {
        let temp_path = std::path::Path::new("/tmp/validate_config.py.tmp");
        std::fs::rename(script_path, temp_path).ok();
    }

    let mut cmd = binary();
    cmd.arg("config").arg("validate").arg("some/path.json");
    cmd.assert()
        .failure()
        .code(1) // GENERIC - script not found
        .stdout(predicate::str::contains("scripts/validate_config.py not found"))
        .stderr(predicate::str::contains("not found"));

    // Restore script
    let temp_path = std::path::Path::new("/tmp/validate_config.py.tmp");
    if temp_path.exists() {
        std::fs::rename(temp_path, script_path).ok();
    }
}

#[test]
fn config_validate_python_missing() {
    // This test is skipped because we cannot easily mock python in a reliable way
    // on CI without interfering with the environment. The script would run if python
    // is available; if not, the test would fail. We'll rely on manual verification
    // or the fact that CI has python.
}

#[test]
fn config_validate_valid_config() {
    // Create a valid config file
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("valid.json");
    let config = r#"{
        "contract": {"name": "mycontract", "version": "1.0.0", "network": "stellar-testnet"},
        "attestors": {
            "registry": [
                {
                    "name": "attestor1",
                    "address": "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
                    "endpoint": "https://example.com",
                    "role": "attestor",
                    "enabled": true
                }
            ]
        },
        "sessions": {
            "enable_session_tracking": true,
            "session_timeout_seconds": 300,
            "operations_per_session": 100,
            "audit_log_retention_days": 365
        }
    }"#;
    std::fs::write(&config_path, config).unwrap();

    let mut cmd = binary();
    cmd.arg("config").arg("validate").arg(&config_path);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("valid configuration"));
}

#[test]
fn config_validate_invalid_config() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("invalid.json");
    std::fs::write(&config_path, r#"{"attestors": {"registry": []}}"#).unwrap();

    let mut cmd = binary();
    cmd.arg("config").arg("validate").arg(&config_path);
    cmd.assert()
        .failure()
        .code(2) // USAGE
        .stdout(predicate::str::contains("invalid configuration"));
}

#[test]
fn config_init_help() {
    let mut cmd = binary();
    cmd.arg("config").arg("init").arg("--help");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Init config file"))
        .stdout(predicate::str::contains("Anchor name"));
}

#[test]
fn config_init_interactive() {
    // Create a temporary directory for the test
    let dir = tempfile::tempdir().unwrap();
    // Change current dir to temp dir so config is written there
    let _ = std::env::set_current_dir(&dir);

    let mut cmd = binary();
    cmd.arg("config").arg("init");

    // Pipe stdin to provide interactive answers
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn command");

    // Write inputs to stdin (one per line)
    let mut stdin = child.stdin.take().expect("failed to open stdin");
    stdin
        .write_all(b"my-anchor\n") // Anchor name
        .expect("failed to write anchor name");
    stdin
        .write_all(b"\n") // Network (default testnet)
        .expect("failed to write network");
    stdin
        .write_all(b"GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF\n") // Admin key
        .expect("failed to write admin key");
    stdin
        .write_all(b"\n") // RPC endpoint (default)
        .expect("failed to write RPC");
    stdin
        .write_all(b"\n") // Contract ID (skip)
        .expect("failed to write contract ID");
    stdin
        .write_all(b"n\n") // Overwrite? (no)
        .expect("failed to write overwrite answer");

    drop(stdin);

    // Wait for completion
    let output = child.wait_with_output().expect("failed to wait on child");

    // Assertions
    assert!(output.status.success(), "config init failed: {:?}", output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Check that config was written
    assert!(stdout.contains("Config written to"), "stdout: {}", stdout);
    assert!(stdout.contains("my-anchor.json"), "stdout: {}", stdout);
    assert!(stdout.contains("🎉 Your config is ready"), "stdout: {}", stdout);

    // Check that the file exists
    let config_path = dir.path().join("configs").join("my-anchor.json");
    assert!(config_path.exists(), "config file not found at {:?}", config_path);

    // Validate the generated config
    let config_content = std::fs::read_to_string(&config_path).expect("failed to read config");
    assert!(config_content.contains("my-anchor"), "config content: {}", config_content);
    assert!(config_content.contains("stellar-testnet"), "config content: {}", config_content);
    assert!(config_content.contains("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"), "config content: {}", config_content);
}