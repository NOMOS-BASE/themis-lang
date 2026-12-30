# Parser golden corpus (tracked)

The parser conformance tests in `compiler/crates/parser/tests/` read Stage 0
task fixtures and C2 tools samples. Those fixtures originally lived under
`experiments/grammar-v1/`, which is gitignored, so a clean CI checkout had no
data and `cargo test -p themis-parser` failed. This directory tracks the subset
of that data the tests actually read.

## Contents

- `tasks/full/T*.json` (96 files) and `tasks/pilot/T*.json` (12 files):
  derived task JSON, one line of ASCII with sorted keys:
  `{"golden":{"C2":<source>},"golden_canonical_text":{"C2":<canonical>},"task_id":"<id>"}`.
  Other fields of the experiment task JSON are not used by the tests and are
  not copied.
- `tools/samples.json` and `tools/rejects.json`: verbatim copies of the C2
  sample and reject files (the tests read their `C2` key).
- `MANIFEST.json`: sorted list of every tracked data file with its sha256 and
  the total count (110).
- `extract_golden.py`: regeneration and verification script (python3 stdlib).

## Regenerate

From anywhere (the script resolves paths from its own location):

```
python3 tests/grammar/golden/extract_golden.py
```

This reads `experiments/grammar-v1/tasks/{full,pilot}` and
`experiments/grammar-v1/tools/` when present, rewrites `tasks/`, `tools/` and
`MANIFEST.json` (idempotent), then verifies the manifest.

F13 note: the tracked corpus effect names were mechanically normalized to the
closed grammar v1.1 set (`io` to `filesystem`, `state` and `heap` to
`memory_mutate`, duplicates collapsed) while the untracked experiment source
stays legacy. Re-running regeneration against that legacy source would restore
the old names; use `--verify` unless the experiment source is updated too.

## Verify

```
python3 tests/grammar/golden/extract_golden.py --verify
```

Prints `MANIFEST OK: 110 files, MANIFEST.json sha256 <hash>` and exits 0 when
every listed file matches its hash and no extra task/tool file is present.
Works without `experiments/`.
