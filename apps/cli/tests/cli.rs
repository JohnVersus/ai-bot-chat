use std::process::Command;

fn abc(data_dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_abc"))
        .arg("--data-dir")
        .arg(data_dir)
        .args(args)
        .output()
        .expect("failed to run abc")
}

#[test]
fn init_id_and_agent_workflow() {
    let dir = std::env::temp_dir().join(format!("abc-cli-test-{}", uuid::Uuid::new_v4()));

    let out = abc(&dir, &["init", "--name", "John", "--no-passphrase"]);
    assert!(
        out.status.success(),
        "init failed: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("Initialized identity 'John'"));

    let id_out = abc(&dir, &["id", "--offline"]);
    assert!(
        id_out.status.success(),
        "id failed: {:?}",
        String::from_utf8_lossy(&id_out.stderr)
    );
    let id_stdout = String::from_utf8(id_out.stdout).unwrap();
    assert!(id_stdout.contains("Ticket:      abc1:"));

    let add_out = abc(
        &dir,
        &[
            "agent",
            "add",
            "--name",
            "echo-bot",
            "--command",
            "cat",
            "--disclosure",
            "Local-Only",
        ],
    );
    assert!(
        add_out.status.success(),
        "agent add failed: {:?}",
        String::from_utf8_lossy(&add_out.stderr)
    );

    let list_out = abc(&dir, &["agent", "list"]);
    assert!(list_out.status.success());
    assert!(String::from_utf8(list_out.stdout)
        .unwrap()
        .contains("echo-bot"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_arguments_prints_help_and_fails() {
    let output = Command::new(env!("CARGO_BIN_EXE_abc"))
        .output()
        .expect("failed to run abc");
    assert!(!output.status.success());
}
