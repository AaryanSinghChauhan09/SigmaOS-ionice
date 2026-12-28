// SPDX-License-Identifier: GPL-3.0-or-later
//! ionice — get or set the I/O scheduling class and priority of a
//! process (or its children before exec).
//!
//! Faithful port of util-linux `ionice(1)` semantics over the Linux
//! `ioprio_set(2)`/`ioprio_get(2)` syscalls:
//!
//! - classes: none(0), realtime(1), best-effort(2), idle(3)
//! - `-c`/`-n` set class + classdata; `-p`/`-P`/`-u` target existing
//!   processes by pid / process group / uid (mutually exclusive)
//! - no target flags → apply to self, then exec the command
//! - no arguments at all → query self
//! - `-t` ignores `ioprio_set` failures only

#![warn(missing_docs)]

use std::ffi::CString;
use std::io;

/// ioprio class values (kernel `IOPRIO_CLASS_*`).
pub mod class {
    /// No class.
    pub const NONE: i32 = 0;
    /// Realtime.
    pub const REALTIME: i32 = 1;
    /// Best-effort.
    pub const BEST_EFFORT: i32 = 2;
    /// Idle.
    pub const IDLE: i32 = 3;
}

/// `ioprio_set(which, who, ioprio)` — Err is errno.
pub fn ioprio_set(which: i32, who: i32, ioprio: i32) -> Result<(), i32> {
    let rc = unsafe { libc::syscall(libc::SYS_ioprio_set, which, who, ioprio) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(-1))
    }
}

/// `ioprio_get(which, who)` — Ok(ioprio) or Err(errno).
pub fn ioprio_get(which: i32, who: i32) -> Result<i32, i32> {
    let rc = unsafe { libc::syscall(libc::SYS_ioprio_get, which, who) };
    if rc >= 0 {
        Ok(rc as i32)
    } else {
        Err(io::Error::last_os_error().raw_os_error().unwrap_or(-1))
    }
}

/// `which` selectors.
pub mod who {
    /// Single process.
    pub const PROCESS: i32 = 1;
    /// Process group.
    pub const PGRP: i32 = 2;
    /// User id.
    pub const USER: i32 = 3;
}

/// Encode class+data into the kernel ioprio value. `data` is OR-ed
/// unmasked so out-of-range values reach the kernel and fail there,
/// exactly like the reference.
pub fn encode(class: i32, data: i32) -> i32 {
    (class << 13) | data
}

/// Decode an ioprio value into (class, data).
pub fn decode(ioprio: i32) -> (i32, i32) {
    ((ioprio >> 13) & 0x7, ioprio & 0x1fff)
}

/// Class display name.
pub fn class_name(class: i32) -> &'static str {
    match class {
        class::NONE => "none",
        class::REALTIME => "realtime",
        class::BEST_EFFORT => "best-effort",
        class::IDLE => "idle",
        _ => "unknown",
    }
}

/// Parse a `-c` argument: case-insensitive names or a number.
/// Returns Ok(class) for valid, Err(ParseClass) otherwise.
#[derive(Debug, PartialEq)]
pub enum ParseClass {
    /// Valid class value.
    Ok(i32),
    /// Non-numeric unknown name → hard error.
    BadName(String),
    /// Numeric but out of range → warning + still used.
    BadNumber(i64),
}

/// Parse `-c` spec exactly like util-linux: names are matched
/// case-insensitively; a bare number outside 0..=3 yields BadNumber.
pub fn parse_class(spec: &str) -> ParseClass {
    let lower = spec.to_ascii_lowercase();
    match lower.as_str() {
        "none" => return ParseClass::Ok(class::NONE),
        "realtime" => return ParseClass::Ok(class::REALTIME),
        "best-effort" => return ParseClass::Ok(class::BEST_EFFORT),
        "idle" => return ParseClass::Ok(class::IDLE),
        _ => {}
    }
    // Only unsigned-digit strings are numeric; "-1" is a name error,
    // matching util-linux.
    if spec.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        match spec.parse::<i64>() {
            Ok(n) if (0..=3).contains(&n) => return ParseClass::Ok(n as i32),
            Ok(n) => return ParseClass::BadNumber(n),
            Err(_) => {}
        }
    }
    ParseClass::BadName(spec.to_string())
}

/// Format one ioprio_get result like the reference:
/// `none: prio 0`, `realtime: prio N`, `best-effort: prio N`, `idle`.
pub fn format_ioprio(ioprio: i32) -> String {
    let (class, data) = decode(ioprio);
    match class {
        class::NONE => "none: prio 0".to_string(),
        class::IDLE => "idle".to_string(),
        class::REALTIME => format!("realtime: prio {data}"),
        class::BEST_EFFORT => format!("best-effort: prio {data}"),
        _ => format!("{}: prio {data}", class_name(class)),
    }
}

/// Current process id (safe wrapper for libc::getpid).
pub fn self_pid() -> i32 {
    unsafe { libc::getpid() }
}

/// Bare strerror without Rust's "(os error N)" suffix.
pub fn errno_str(e: i32) -> String {
    let s = io::Error::from_raw_os_error(e).to_string();
    s.find(" (os error ")
        .map(|p| s[..p].to_string())
        .unwrap_or(s)
}

/// Numeric id parse: digits only.
pub fn parse_id(s: &str) -> Option<i32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

/// Set the caller's own ioprio (when `ioprio` is `Some`) then
/// `execvp` the command. Returns the process exit code on failure
/// to exec (127) or on a non-ignored `ioprio_set` failure (1).
pub fn exec_command(ioprio: Option<i32>, ignore: bool, args: &[String]) -> i32 {
    if let Some(io) = ioprio {
        if let Err(e) = ioprio_set(who::PROCESS, unsafe { libc::getpid() }, io) {
            if !ignore {
                eprintln!("ionice: ioprio_set failed: {}", errno_str(e));
                return 1;
            }
        }
    }
    let prog = match CString::new(args[0].as_str()) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("ionice: failed to execute {}: Invalid argument", args[0]);
            return 127;
        }
    };
    let mut cargs: Vec<CString> = Vec::with_capacity(args.len());
    for a in args {
        match CString::new(a.as_str()) {
            Ok(c) => cargs.push(c),
            Err(_) => {
                eprintln!("ionice: failed to execute {}: Invalid argument", args[0]);
                return 127;
            }
        }
    }
    let mut argv: Vec<*const libc::c_char> = cargs.iter().map(|c| c.as_ptr()).collect();
    argv.push(std::ptr::null());
    unsafe {
        libc::execvp(prog.as_ptr(), argv.as_ptr());
    }
    let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
    eprintln!("ionice: failed to execute {}: {}", args[0], errno_str(e));
    127
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        for (class, data) in [(0, 0), (1, 4), (2, 7), (3, 0), (2, 9)] {
            let io = encode(class, data);
            let (c, d) = decode(io);
            assert_eq!((c, d), (class, data));
        }
    }

    #[test]
    fn negative_data_reaches_kernel_encoding() {
        // Unmasked OR: -1 data yields a value the kernel rejects.
        assert_eq!(encode(2, -1), -1);
    }

    #[test]
    fn parse_class_names_and_numbers() {
        assert_eq!(parse_class("none"), ParseClass::Ok(class::NONE));
        assert_eq!(parse_class("REALTIME"), ParseClass::Ok(class::REALTIME));
        assert_eq!(
            parse_class("best-effort"),
            ParseClass::Ok(class::BEST_EFFORT)
        );
        assert_eq!(parse_class("Idle"), ParseClass::Ok(class::IDLE));
        assert_eq!(parse_class("0"), ParseClass::Ok(class::NONE));
        assert_eq!(parse_class("3"), ParseClass::Ok(class::IDLE));
        assert!(matches!(parse_class("4"), ParseClass::BadNumber(4)));
        assert!(matches!(
            parse_class("foo"),
            ParseClass::BadName(ref s) if s == "foo"
        ));
        assert!(matches!(parse_class("-1"), ParseClass::BadName(_)));
        assert!(matches!(parse_class("+1"), ParseClass::BadName(_)));
    }

    #[test]
    fn format_ioprio_labels() {
        assert_eq!(format_ioprio(encode(0, 0)), "none: prio 0");
        assert_eq!(format_ioprio(encode(2, 5)), "best-effort: prio 5");
        assert_eq!(format_ioprio(encode(3, 0)), "idle");
        assert_eq!(format_ioprio(encode(1, 2)), "realtime: prio 2");
    }

    #[test]
    fn parse_id_digits_only() {
        assert_eq!(parse_id("123"), Some(123));
        assert_eq!(parse_id("0"), Some(0));
        assert_eq!(parse_id(""), None);
        assert_eq!(parse_id("-1"), None);
        assert_eq!(parse_id("12a"), None);
        assert_eq!(parse_id("99999999999999999999"), None);
    }

    #[test]
    fn errno_str_has_no_os_error_suffix() {
        let s = errno_str(2);
        assert!(!s.contains("os error"));
        assert!(s.contains("No such file"));
    }
}
