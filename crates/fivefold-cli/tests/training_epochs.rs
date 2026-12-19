use std::process::Command;

#[test]
fn zero_epochs_is_rejected_without_a_panic() {
    let out = std::env::temp_dir().join(format!("fivefold-epochs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    assert!(!out.exists());
    let result = Command::new(env!("CARGO_BIN_EXE_fivefold-cli"))
        .args(["train-policy", "--games", "4", "--epochs", "0", "--out"])
        .arg(&out)
        .output()
        .expect("run train-policy");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("--epochs must be at least 1"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(!out.exists(), "rejected run created the output directory");
}
