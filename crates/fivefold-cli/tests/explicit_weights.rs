use std::process::{Command, Stdio};

#[test]
fn requested_weights_are_not_silently_replaced() {
    let root = std::env::temp_dir().join(format!("fivefold-weights-{}", std::process::id()));
    std::fs::create_dir(&root).expect("create test directory");
    let malformed = root.join("malformed.json");
    std::fs::write(&malformed, "not weights").expect("write malformed fixture");
    let missing = root.join("missing.json");
    let mut results = Vec::new();
    for (path, expected) in [(&missing, "read weights"), (&malformed, "parse weights")] {
        let output = Command::new(env!("CARGO_BIN_EXE_fivefold-cli"))
            .args(["gomocup", "--weights"])
            .arg(path)
            .stdin(Stdio::null())
            .output()
            .expect("run Gomocup CLI");
        results.push((output, path.clone(), expected));
    }
    std::fs::remove_dir_all(root).expect("remove fixture");
    for (output, path, expected) in results {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "invalid explicit weights returned success: {path:?}");
        assert!(output.stdout.is_empty(), "invalid weights started the protocol");
        assert!(diagnostic.contains(expected), "{diagnostic}");
        assert!(diagnostic.contains(&*path.to_string_lossy()), "{diagnostic}");
    }
}
