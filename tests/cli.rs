// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI integration tests for sigmaos-ionice.

use std::process::Command;

fn ionice(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-ionice"))
        .args(args)
        .output()
        .unwrap()
}

fn self_pid() -> String {
    std::process::id().to_string()
}

#[test]
fn query_self_no_args() {
    let o = ionice(&[]);
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains(": prio") || out.trim() == "idle");
}

#[test]
fn query_self_pid() {
    let pid = self_pid();
    let o = ionice(&["-p", &pid]);
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("prio"));
}

#[test]
fn set_best_effort_on_child() {
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = child.id().to_string();
    let set = ionice(&["-c", "2", "-n", "5", "-p", &pid]);
    assert!(set.status.success());
    let q = ionice(&["-p", &pid]);
    assert!(q.status.success());
    let out = String::from_utf8_lossy(&q.stdout);
    assert!(out.contains("best-effort: prio 5"), "got: {out}");
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn set_idle_class() {
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = child.id().to_string();
    assert!(ionice(&["-c", "idle", "-p", &pid]).status.success());
    let q = ionice(&["-p", &pid]);
    assert!(String::from_utf8_lossy(&q.stdout).trim() == "idle");
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn bad_class_name_errors() {
    let o = ionice(&["-c", "bogus", "-p", &self_pid()]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("unknown scheduling class: 'bogus'"),
        "got: {err}"
    );
    assert!(!err.contains("Try 'ionice"));
}

#[test]
fn bad_pid_argument() {
    let o = ionice(&["-p", "notapid"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid PID argument: 'notapid'"));
}

#[test]
fn bad_usage_class_without_command() {
    let o = ionice(&["-c", "2"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("bad usage"));
}

#[test]
fn exec_missing_command_127() {
    let o = ionice(&["-c", "2", "definitely-not-a-real-cmd-xyz"]);
    assert_eq!(o.status.code(), Some(127));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("failed to execute"));
}

#[test]
fn exec_true_runs() {
    let o = ionice(&["-c", "2", "-n", "3", "true"]);
    assert!(o.status.success());
}

#[test]
fn mixed_modes_rejected() {
    let o = ionice(&["-p", &self_pid(), "-P", "1"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("can handle only one of pid, pgid or uid"));
    assert!(!err.contains("Try 'ionice"));
}

#[test]
fn unknown_option_getopt_style() {
    let o = ionice(&["-z"]);
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid option"));
    assert!(err.contains("Try 'ionice --help'"));
}

#[test]
fn version_string() {
    let o = ionice(&["-V"]);
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout).trim(),
        "ionice from util-linux 2.41.3"
    );
}
