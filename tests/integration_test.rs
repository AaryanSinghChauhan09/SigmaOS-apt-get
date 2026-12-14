//! Integration tests for the `apt-get` CLI parse layer — AAA pattern.
//! Execution paths delegate to the system apt-get and are not exercised here.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos_apt_get"))
}

fn run(args: &[&str]) -> std::process::Output {
    bin().args(args).output().unwrap()
}

fn stdout(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn help_exits_zero_on_stdout() {
    for flag in ["--help", "-h"] {
        let o = run(&[flag]);
        assert_eq!(o.status.code(), Some(0), "{flag}");
        assert!(stdout(&o).contains("usage: apt-get"), "{flag}");
        assert!(o.stderr.is_empty(), "{flag}");
    }
}

#[test]
fn missing_command_exits_two() {
    let o = run(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("usage: apt-get"));
}

#[test]
fn unknown_command_exits_two() {
    let o = run(&["frobnicate"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn package_command_without_packages_exits_two() {
    for cmd in ["install", "remove", "purge", "download", "markauto"] {
        let o = run(&[cmd]);
        assert_eq!(o.status.code(), Some(2), "{cmd}");
    }
}

#[test]
fn unknown_flag_exits_two() {
    let o = run(&["--frobnicate", "update"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn option_missing_value_exits_two() {
    let o = run(&["-t"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn nullary_command_rejects_extra_args() {
    let o = run(&["update", "extra"]);
    assert_eq!(o.status.code(), Some(2));
}
