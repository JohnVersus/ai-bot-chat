use std::process::Command;

fn run(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_abc"))
        .args(args)
        .output()
        .expect("failed to run abc");
    assert!(output.status.success(), "abc {args:?} exited with failure");
    String::from_utf8(output.stdout).expect("stdout is not UTF-8")
}

#[test]
fn stub_subcommands_report_not_implemented() {
    let cases: [(&[&str], &str); 6] = [
        (&["init"], "init"),
        (&["id"], "id"),
        (&["link"], "link"),
        (&["chat"], "chat"),
        (&["agent", "add"], "agent add"),
        (&["mailbox", "serve"], "mailbox serve"),
    ];
    for (args, name) in cases {
        assert_eq!(
            run(args),
            format!("abc {name}: not implemented yet\n"),
            "unexpected output for {args:?}"
        );
    }
}

#[test]
fn no_arguments_prints_help_and_fails() {
    let output = Command::new(env!("CARGO_BIN_EXE_abc"))
        .output()
        .expect("failed to run abc");
    assert!(!output.status.success());
}
