# Renderer test compiler memory

Use `scripts/measure-renderer-rustc.py` to account for every `rustc` started by
one exact Cargo command. The measurement is a qualification gate, not a way to
raise the renderer build limit: every renderer-related compiler must remain at
or below 8 GiB RSS.

## Prerequisites

Run on Linux with cgroup v2 and `/proc` available. Create a new run-owned
cgroup for each measurement and require all of the following before launch:

- the run's CPU quota plus other participating same-user runs remains at or
  below half of the workstation's effective CPU;
- `MemoryMax` is explicit and admitted only when current host headroom also
  preserves the host reserve;
- `MemorySwapMax=0`;
- `CARGO_BUILD_JOBS=1`;
- the workspace filesystem has at least 2% free space before and after the
  command; and
- the exact Rust toolchain, `Cargo.lock`, source revision, V8 archive, Clang
  include paths, and Cargo cache used by the candidate have been verified.

The wrapper fails closed when these conditions drift. Do not retry a failed
qualification automatically and do not increase the 8 GiB compiler ceiling.

## Bounded command

The following example measures the explicit facade target. Replace only the
Cargo command after `--` and the receipt name when measuring another reviewed
target. Keep the cgroup and compiler limits unchanged.

```bash
systemd-run --user --wait --collect --pipe \
  -p MemoryMax=12G \
  -p MemorySwapMax=0 \
  -p CPUQuota=50% \
  --working-directory="$MOLI_WORKTREE" \
  --setenv="PATH=$NEXTEXT_DIR:$CARGO_BIN:/usr/local/bin:/usr/bin:/bin" \
  --setenv="CARGO_HOME=$MOLI_CARGO_HOME" \
  --setenv="CARGO_TARGET_DIR=$MOLI_TARGET_DIR" \
  --setenv=CARGO_BUILD_JOBS=1 \
  --setenv="LIBCLANG_PATH=$LLVM_LIB_DIR" \
  --setenv="BINDGEN_EXTRA_CLANG_ARGS=$BINDGEN_INCLUDE_ARGS" \
  --setenv="RUSTY_V8_ARCHIVE=$VERIFIED_V8_ARCHIVE" \
  /usr/bin/python3 scripts/measure-renderer-rustc.py \
  --max-rss-bytes 8589934592 \
  --receipt /tmp/renderer-rustc-facade.json -- \
  cargo check --locked -p moli-renderer-v8-tests --test facade-contract
```

Resolve every shell variable to a reviewed absolute path before execution.
Never put secrets in these variables; the wrapper deliberately records no
environment values. Touching a target source file before a focused smoke is
permitted when needed to prove the wrapper observes a fresh compiler, but does
not substitute for a clean exact-head qualification.

## Receipt contract

The JSON receipt contains only sanitized evidence:

- source revision, `rustc -Vv`, Cargo version, and `Cargo.lock` SHA-256;
- a digest of the redacted Cargo command and its feature selection;
- cgroup identity, CPU/memory/swap limits, `memory.events` before and after,
  and aggregate `memory.peak`;
- job count, filesystem totals and free space before and after;
- Cargo exit status and whether renderer artifacts changed; and
- one complete compiler record with PID/start ticks, target, renderer flag,
  redacted command digest, timestamps, exit status, and peak RSS.

A passing receipt requires Cargo success, complete unique records from the
same cgroup, no OOM increment, no failed renderer compiler, no unaccounted
changed renderer artifact, and no renderer compiler above 8 GiB. Non-renderer
compiler records remain in the audit but do not count against the renderer RSS
ceiling.

## Failure handling

Keep the original receipt and command output for every failed run. Treat a
missing receipt, incomplete temporary record, wrapper bypass, provenance or
cgroup drift, swap allowance, disk-floor violation, Cargo failure, OOM event,
or terminated guard as a failed qualification. Diagnose the exact cause before
another reviewed run; do not rewrite failed evidence, retry automatically, or
claim partial compiler records as a pass.
