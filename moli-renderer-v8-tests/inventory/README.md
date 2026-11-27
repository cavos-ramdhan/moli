# Renderer test inventory

This directory binds renderer test ownership before decomposition. The baseline
is immutable for upstream source
`a468eea29bf1db21261d9a2975b4f2c5f4075b2c` and Rust 1.100.0
(`0ef1bc386059596dada8fb65b50425aab2ea637a`, host
`x86_64-unknown-linux-gnu`).

## Baseline

- Reachable logical tests: 10,960
- Reachable Rust source files containing tests: 1,233
- Tests with a non-structural feature or platform condition: 622
- Distinct directly included fixture paths: 343
- `Cargo.lock` SHA-256:
  `860c29147c7766a83eaa7fedd6b6a4f26a5ef0df1fe4ec254dcfc13563cb79c8`
- `baseline.json` SHA-256:
  `73c173740ec81b29179a0d4f1769d39c6cc1a09c9605c06ad91161ef1dd5b582`
- Empty `migrations.json` SHA-256:
  `ca3d163bab055381827226140568f3bef7eaac187cebd76878e0b63e9e442356`

The source tree contains two additional `#[test]` functions in
`src/script_vm/tests/audio_event_interfaces.rs`, but that file is not reachable
from the crate's Rust module graph and therefore is not a compiled baseline
test owner. The source-graph capture fails on unresolved or ambiguous modules,
malformed Rust lexical boundaries, duplicate module visits, and malformed
metadata instead of guessing.

## Why baseline capture is source-graph based

`cargo nextest list` builds the test binary before listing it. The exact
baseline monolith already has retained OOM failures at 8, 9, and 12 GiB, so
rebuilding it only to enumerate tests would repeat a known failed run and
violate the no-automatic-replay boundary. `capture-source` walks the reachable
Rust module graph without compiling it. The same tool retains strict Nextest
JSON capture for the decomposed candidate; final qualification must compare
that compiled candidate inventory against this baseline and fail on every
missing, duplicate, feature/fixture drift, unlisted, or skipped identity.

Generate the baseline with the pinned Rust toolchain:

```sh
python3 scripts/renderer-test-inventory.py capture-source \
  --repo-root . \
  --package moli-renderer-v8 \
  --binary lib \
  --source-revision a468eea29bf1db21261d9a2975b4f2c5f4075b2c \
  --output moli-renderer-v8-tests/inventory/baseline.json
```

Check exact self-parity:

```sh
python3 scripts/renderer-test-inventory.py check \
  --baseline moli-renderer-v8-tests/inventory/baseline.json \
  --candidate moli-renderer-v8-tests/inventory/baseline.json \
  --migrations moli-renderer-v8-tests/inventory/migrations.json
```

The expected result accounts for all 10,960 identities with empty `missing`,
`duplicates`, `feature_drift`, `unlisted_new`, and `skipped` arrays.
