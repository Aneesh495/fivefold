use std::path::PathBuf;
use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fivefold-cli"))
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fivefold-replay-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn missing_replay_directory_is_an_error() {
    let missing = temp("missing");
    let out = temp("missing-out");
    let result = cli()
        .args(["replay", "--dir"])
        .arg(&missing)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("run replay");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success(), "missing replay directory exited 0");
    assert!(stderr.contains("replay directory not found"), "{stderr}");
    assert!(!out.join("replay_report.json").exists() || !result.status.success());
}

#[test]
fn default_replay_directory_still_replays_fixtures() {
    let out = temp("default-out");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = cli()
        .current_dir(&root)
        .args(["replay", "--out"])
        .arg(&out)
        .output()
        .expect("run replay");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert!(stdout.contains("fixture-small5-vertical-win"), "{stdout}");
}
