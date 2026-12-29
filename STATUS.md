# STATUS — SigmaOS-SigmaOS-ionice

## Maturity

Beta — implemented, tested, oracle-verified.

## What works

- `ioprio_set(2)`/`ioprio_get(2)` via raw syscalls over the kernel
  `IOPRIO_CLASS_*`/`IOPRIO_PRIO_*` encoding.
- Classes `none`/`idle`/`best-effort`/`realtime` by case-insensitive
  name or number; `-n` classdata with idle-class warning.
- Targets: `-p` pid, `-P` pgid, `-u` uid — repeatable, mutually
  exclusive, resolved by the kernel (`IOPRIO_WHO_*`) so group/user
  targets yield one line per id like the reference.
- Query output `none: prio 0` / `best-effort: prio N` /
  `realtime: prio N` / `idle`; set failures report bare strerror.
- Exec mode: set self ioprio then `execvp`; `-t` ignores set failures;
  exec ENOENT→127, `ioprio_set` failure→1.
- util-linux-faithful diagnostics including the getopt-vs-semantic
  `Try 'ionice --help'` split and ordered per-id error continuation.

## Verification

- 6 lib + 12 CLI tests green; clippy `-D warnings` + fmt clean.
- Differential vs `/usr/bin/ionice` (util-linux 2.41.3): identical
  stdout/stderr/rc on 30 invocations — self/child query, all class
  sets, bad class names/numbers, invalid pids/uids, mixed modes,
  getopt errors, pgid/uid targets, exec success/failure and `-t`.

## Known limits

- `-V` prints the util-linux version line verbatim (no SigmaOS
  suffix), matching the reference byte-for-byte.
- Realtime-class sets require privileges; unprivileged attempts fail
  with `Operation not permitted`, same as the reference.
