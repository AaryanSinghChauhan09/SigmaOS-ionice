# SigmaOS-ionice

Get or set the I/O scheduling class and priority of processes: -c class, -n classdata, -p/-P/-u pid/pgid/uid targets, exec mode (util-linux ionice port)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `ionice`, `sigmaos-ionice`, `io-priority`
- **Depends on:** none declared
- **Test evidence:** `18 tests green; differential vs util-linux 2.41.3 ionice byte-identical stdout/stderr/rc across 30 invocations`
- **Next milestone:** none — flag-complete port

## Overview

`ionice` gets or sets the I/O scheduling class and priority of a
process — a faithful port of util-linux `ionice(1)` (2.41 semantics).

## Usage

```sh
sigmaos-ionice                 # query own ioprio
sigmaos-ionice -p $$          # query a pid
sigmaos-ionice -c best-effort -n 4 -p 1234   # set class+data on pid
sigmaos-ionice -c idle make -j8             # run command at idle ioprio
sigmaos-ionice -P 1234                       # query a process group
sigmaos-ionice -u 1000                       # query all of a uid
```

## Options

| Option | Meaning |
|---|---|
| `-c`, `--class` | class: `none`, `idle`, `best-effort`, `realtime` (case-insensitive) or 0–3 |
| `-n`, `--classdata` | priority data 0–7 (ignored for `idle`, warned) |
| `-p`, `--pid` | target pid(s); repeatable, comma-free list via operands |
| `-P`, `--pgid` | target process group(s) |
| `-u`, `--uid` | target uid(s) |
| `-t`, `--ignore` | ignore `ioprio_set` failures |
| `-h`, `--help` | usage |
| `-V`, `--version` | version |

## Behaviour notes

- `-p`/`-P`/`-u` are mutually exclusive ("can handle only one of pid,
  pgid or uid at once"); each takes one argument and may be repeated.
  Trailing operands join the target list.
- For `-P`/`-u` the kernel resolves the group/user directly — one
  `ioprio_get`/`ioprio_set` call per id, one output line per id.
- No target flags + operands → set own ioprio, then `execvp` the
  command; no arguments at all → query self.
- Class names are case-insensitive; out-of-range numbers print
  `unknown prio class N` and are passed through to the kernel;
  non-numeric names are a hard `unknown scheduling class` error.
- Getopt-style errors (bad option, missing argument, unrecognized
  long option) print `Try 'ionice --help'`; semantic errors do not.
- Ids are processed in order; a bad id reports `invalid PID|PGID|UID
  argument` and processing continues (exit stays 1).
- `ioprio` values are OR-ed unmasked so out-of-range classdata reaches
  the kernel and fails there, exactly like the reference.

## Development

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

Differential-tested against util-linux 2.41.3 `ionice`: stdout, stderr
and exit codes match across query/set modes, all classes, error paths,
pgid/uid targets and exec paths.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-ionice)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
