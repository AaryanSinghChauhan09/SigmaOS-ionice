// SPDX-License-Identifier: GPL-3.0-or-later
//! ionice — get or set the I/O scheduling class and priority of a
//! process. Port of util-linux `ionice(1)`.

#![forbid(unsafe_code)]

use sigmaos_ionice::{
    class, encode, errno_str, exec_command, format_ioprio, ioprio_get, ioprio_set, parse_class,
    parse_id, self_pid, who, ParseClass,
};
use std::process::ExitCode;

const USAGE: &str = "Usage:
 ionice [options] -p <pid>...
 ionice [options] -P <pgid>...
 ionice [options] -u <uid>...
 ionice [options] <command>

Show or change the I/O-scheduling class and priority of a process.

Options:
 -c, --class <class>    name or number of scheduling class,
                          0: none, 1: realtime, 2: best-effort, 3: idle
 -n, --classdata <num>  priority (0..7) in the specified scheduling class,
                          only for the realtime and best-effort classes
 -p, --pid <pid>...     act on these already running processes
 -P, --pgid <pgrp>...   act on already running processes in these groups
 -t, --ignore           ignore failures
 -u, --uid <uid>...     act on already running processes owned by these users

 -h, --help             display this help
 -V, --version          display version

For more details see ionice(1).
";

#[derive(Default)]
struct Cli {
    class: Option<i32>,
    class_given: bool,
    classdata: Option<i32>,
    classdata_given: bool,
    /// Which target mode: 0 none, else who::PROCESS/PGRP/USER.
    mode: i32,
    /// First id consumed by the -p/-P/-u option argument.
    first_id: Option<String>,
    /// Non-option operands (extra ids or command+args).
    operands: Vec<String>,
    ignore: bool,
    err: Option<String>,
    /// Whether the error is getopt-style (prints Try-help).
    err_getopt: bool,
    help: bool,
    version: bool,
}

fn try_help() -> ExitCode {
    eprintln!("Try 'ionice --help' for more information.");
    ExitCode::from(1)
}

fn parse(argv: &[String]) -> Cli {
    let mut c = Cli::default();
    let mut i = 0;
    let mut end_opts = false;
    while i < argv.len() {
        let a = &argv[i];
        if end_opts {
            c.operands.push(a.clone());
            i += 1;
            continue;
        }
        if a == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if !a.starts_with('-') || a == "-" {
            // getopt permutes: stash operand, keep scanning.
            c.operands.push(a.clone());
            i += 1;
            continue;
        }
        // Long option.
        if let Some(long) = a.strip_prefix("--") {
            let (name, val) = match long.find('=') {
                Some(p) => (&long[..p], Some(long[p + 1..].to_string())),
                None => (long, None),
            };
            let need = |c: &mut Cli, i: &mut usize, name: &str| -> Option<String> {
                if let Some(v) = val.clone() {
                    return Some(v);
                }
                *i += 1;
                match argv.get(*i) {
                    Some(s) => Some(s.clone()),
                    None => {
                        c.err = Some(format!("option '--{name}' requires an argument"));
                        c.err_getopt = true;
                        None
                    }
                }
            };
            match name {
                "class" => match need(&mut c, &mut i, "class") {
                    Some(v) => match parse_class(&v) {
                        ParseClass::Ok(n) => {
                            c.class = Some(n);
                            c.class_given = true;
                        }
                        ParseClass::BadName(s) => {
                            c.err = Some(format!("unknown scheduling class: '{s}'"));
                            return c;
                        }
                        ParseClass::BadNumber(n) => {
                            eprintln!("ionice: unknown prio class {n}");
                            c.class = Some(n as i32);
                            c.class_given = true;
                        }
                    },
                    None => return c,
                },
                "classdata" => match need(&mut c, &mut i, "classdata") {
                    Some(v) => match v.parse::<i32>() {
                        Ok(n) => {
                            c.classdata = Some(n);
                            c.classdata_given = true;
                        }
                        Err(_) => {
                            c.err = Some(format!("invalid class data argument: '{v}'"));
                            return c;
                        }
                    },
                    None => return c,
                },
                "pid" | "pgid" | "uid" => {
                    let m = match name {
                        "pid" => who::PROCESS,
                        "pgid" => who::PGRP,
                        _ => who::USER,
                    };
                    if c.mode != 0 {
                        c.err = Some("can handle only one of pid, pgid or uid at once".to_string());
                        return c;
                    }
                    match need(&mut c, &mut i, name) {
                        Some(v) => {
                            c.mode = m;
                            c.first_id = Some(v);
                        }
                        None => return c,
                    }
                }
                "ignore" => c.ignore = true,
                "help" => c.help = true,
                "version" => c.version = true,
                _ => {
                    c.err = Some(format!("unrecognized option '--{name}'"));
                    c.err_getopt = true;
                    return c;
                }
            }
        } else {
            // Short cluster; -c -n -p -P -u take required args.
            let chars: Vec<char> = a[1..].chars().collect();
            let mut j = 0;
            while j < chars.len() {
                let rest: String = chars[j + 1..].iter().collect();
                let ch = chars[j];
                if matches!(ch, 'c' | 'n' | 'p' | 'P' | 'u') {
                    let attached = if rest.is_empty() {
                        None
                    } else {
                        Some(rest.clone())
                    };
                    let v = if let Some(v) = attached {
                        v
                    } else {
                        i += 1;
                        match argv.get(i) {
                            Some(s) => s.clone(),
                            None => {
                                c.err = Some(format!("option requires an argument -- '{ch}'"));
                                c.err_getopt = true;
                                return c;
                            }
                        }
                    };
                    match ch {
                        'c' => match parse_class(&v) {
                            ParseClass::Ok(n) => {
                                c.class = Some(n);
                                c.class_given = true;
                            }
                            ParseClass::BadName(s) => {
                                c.err = Some(format!("unknown scheduling class: '{s}'"));
                                return c;
                            }
                            ParseClass::BadNumber(n) => {
                                eprintln!("ionice: unknown prio class {n}");
                                c.class = Some(n as i32);
                                c.class_given = true;
                            }
                        },
                        'n' => match v.parse::<i32>() {
                            Ok(n) => {
                                c.classdata = Some(n);
                                c.classdata_given = true;
                            }
                            Err(_) => {
                                c.err = Some(format!("invalid class data argument: '{v}'"));
                                return c;
                            }
                        },
                        'p' | 'P' | 'u' => {
                            let m = match ch {
                                'p' => who::PROCESS,
                                'P' => who::PGRP,
                                _ => who::USER,
                            };
                            if c.mode != 0 {
                                c.err = Some(
                                    "can handle only one of pid, pgid or uid at once".to_string(),
                                );
                                return c;
                            }
                            c.mode = m;
                            c.first_id = Some(v);
                        }
                        _ => unreachable!(),
                    }
                    j = chars.len();
                } else {
                    match ch {
                        't' => c.ignore = true,
                        'h' => c.help = true,
                        'V' => c.version = true,
                        _ => {
                            c.err = Some(format!("invalid option -- '{ch}'"));
                            c.err_getopt = true;
                            return c;
                        }
                    }
                    j += 1;
                }
            }
        }
        i += 1;
    }
    c
}

fn bad_usage() -> ExitCode {
    eprintln!("ionice: bad usage");
    try_help()
}

/// Apply get (query) or set to one id under `which`. Returns 0/1.
fn act(which: i32, id: i32, set: Option<i32>, ignore: bool) -> i32 {
    match set {
        None => match ioprio_get(which, id) {
            Ok(v) => {
                println!("{}", format_ioprio(v));
                0
            }
            Err(e) => {
                eprintln!("ionice: ioprio_get failed: {}", errno_str(e));
                1
            }
        },
        Some(ioprio) => match ioprio_set(which, id, ioprio) {
            Ok(()) => 0,
            Err(e) => {
                if !ignore {
                    eprintln!("ionice: ioprio_set failed: {}", errno_str(e));
                    return 1;
                }
                0
            }
        },
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let c = parse(&argv);

    if let Some(e) = &c.err {
        eprintln!("ionice: {e}");
        if c.err_getopt {
            return try_help();
        }
        return ExitCode::from(1);
    }
    if c.help {
        print!("{USAGE}");
        return ExitCode::from(0);
    }
    if c.version {
        println!("ionice from util-linux 2.41.3");
        return ExitCode::from(0);
    }

    let set_mode = c.class_given || c.classdata_given;
    // ioprio value for set mode: class (default none) + classdata
    // (default 4 for best-effort, else 0).
    let ioprio = if set_mode {
        let class = c.class.unwrap_or(class::NONE);
        let data = c
            .classdata
            .unwrap_or(if class == class::BEST_EFFORT { 4 } else { 0 });
        if class == class::IDLE && c.classdata_given {
            eprintln!("ionice: ignoring given class data for idle class");
        }
        // idle ignores classdata (reference warns); none forces 0.
        let data = match class {
            class::IDLE => 0,
            class::NONE => 0,
            _ => data,
        };
        Some(encode(class, data))
    } else {
        None
    };

    // Target mode: -p/-P/-u arg + extra operands are all ids.
    if c.mode != 0 {
        let mut ids: Vec<String> = Vec::new();
        if let Some(f) = &c.first_id {
            ids.push(f.clone());
        }
        ids.extend(c.operands.iter().cloned());
        // util-linux processes each id in order; a bad id reports
        // and continues (exit status stays 1).
        let kind = match c.mode {
            who::PGRP => "PGID",
            who::USER => "UID",
            _ => "PID",
        };
        let mut rc = 0;
        let mut bad = false;
        for s in &ids {
            match parse_id(s) {
                Some(v) => {
                    if act(c.mode, v, ioprio, c.ignore) != 0 {
                        rc = 1;
                    }
                }
                None => {
                    eprintln!("ionice: invalid {kind} argument: '{s}'");
                    bad = true;
                }
            }
        }
        if bad {
            rc = 1;
        }
        return ExitCode::from(rc as u8);
    }

    if !c.operands.is_empty() {
        // Command mode.
        return ExitCode::from(exec_command(ioprio, c.ignore, &c.operands) as u8);
    }

    if set_mode {
        return bad_usage();
    }

    // No arguments: query self.
    let pid = self_pid();
    match ioprio_get(who::PROCESS, pid) {
        Ok(v) => {
            println!("{}", format_ioprio(v));
            ExitCode::from(0)
        }
        Err(e) => {
            eprintln!("ionice: ioprio_get failed: {}", errno_str(e));
            ExitCode::from(1)
        }
    }
}
