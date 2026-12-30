#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Materialize tests/grammar/cases/ from the tracked Stage 0 corpora.

Sources (read-only, never modified):
  experiments/grammar-v1/tasks/full/T*.json   golden.C2, existing_source.C2
  experiments/grammar-v1/tools/samples.json   C2 positive samples
  experiments/grammar-v1/tools/rejects.json   C2 rejection samples

Every positive/negative corpus fixture is a byte-for-byte copy (or the
documented 5-character truncation for the malformed mutation) of the source
text. The naming fixtures (GX-CON-ID-01) and the five invalid escape shapes
(GX-CON-STR-01) are small witnesses of the rules in spec/grammar, defined
below and marked as derived.
"""
from __future__ import annotations

import json
import re
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
EXP = ROOT / "experiments" / "grammar-v1"
CASES = HERE / "cases"

CANONICAL_NAMES = [
    "booking_fee", "total_2", "row", "x", "capability_io", "sum_all",
]
NONCANONICAL_NAMES = [
    "BookingFee", "bookingFee2", "BOOKING_FEE", "booking__fee", "booking_",
    "Booking2", "Totals",
]
INVALID_ESCAPES = ['u{0041}', 'u{', 'u{G}', 'u{FFFFFFFF}', 'u{}']

NAMING_MODULE = (
    'module naming_fixture id "naming.fixture" generation 1 aliasing '
    'tree_borrows do\n'
    '  fn use_name ({name}: Int) -> Int effects none do\n'
    '    let seen = {name}\n'
    '    ret seen\n'
    '  end\n'
    'end\n'
)


def write(path: Path, text: str) -> None:
    if not text.isascii():
        raise SystemExit("non-ASCII fixture text: %s" % path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="ascii")


def main() -> None:
    if CASES.exists():
        shutil.rmtree(CASES)

    tasks = sorted((EXP / "tasks" / "full").glob("T*.json"))
    assert len(tasks) == 96, len(tasks)
    modules = 0
    for task_path in tasks:
        task = json.loads(task_path.read_text())
        tid = task["task_id"]
        c2 = task["golden"]["C2"]
        files = c2["files"] if isinstance(c2, dict) else {"main": c2}
        for name, source in sorted(files.items()):
            write(CASES / "positive" / "tasks" / tid / (name + ".themis"), source)
            modules += 1
        # Malformed mutation: drop the last 5 characters of the main module
        # (same rule as experiments/grammar-v1/runs/main/aggregates/
        # run_local_conformance.py).
        mutated = c2["files"]["main"][:-5] if isinstance(c2, dict) else c2[:-5]
        assert mutated != (c2["files"]["main"] if isinstance(c2, dict) else c2)
        write(CASES / "negative" / "malformed" / (tid + ".themis"), mutated)

        if task["class"] == "diagnostic_repair":
            source = task["existing_source"]["C2"]
            if isinstance(source, dict):
                # T4 diagnostic-repair tasks seed the defect in lib; main is the
                # valid baseline (see seed_defect.description in the task JSON).
                write(CASES / "negative" / "seeded" / (tid + ".themis"),
                      source["files"]["lib"])
                write(CASES / "negative" / "seeded_baseline" / (tid + ".main.themis"),
                      source["files"]["main"])
            else:
                write(CASES / "negative" / "seeded" / (tid + ".themis"), source)
    assert modules == 120, modules

    samples = json.loads((EXP / "tools" / "samples.json").read_text())["C2"]
    assert len(samples) == 4
    for index, source in enumerate(samples):
        write(CASES / "positive" / "samples" / ("C2-%d.themis" % index), source)

    rejects = json.loads((EXP / "tools" / "rejects.json").read_text())["C2"]
    assert len(rejects) == 7
    for index, source in enumerate(rejects):
        write(CASES / "negative" / "rejects" / ("reject_%d.themis" % index), source)

    for name in CANONICAL_NAMES:
        write(CASES / "positive" / "naming" / ("canonical_%s.themis" % name),
              NAMING_MODULE.format(name=name))
    for name in NONCANONICAL_NAMES:
        write(CASES / "negative" / "naming" / ("noncanonical_%s.themis" % name),
              NAMING_MODULE.format(name=name))
        assert not re.fullmatch(r"[a-z][a-z0-9]*(_[a-z0-9]+)*", name)

    for index, escape in enumerate(INVALID_ESCAPES):
        write(
            CASES / "negative" / "escapes" / ("escape_%d.themis" % index),
            'module esc id "escape.fixture" generation 1 aliasing tree_borrows do\n'
            '  fn f () -> Text effects none do\n'
            '    ret "%s"\n'
            '  end\n'
            'end\n' % escape,
        )

    probes = {
        "probe_store.themis": (
            'module probe id "probe.store" generation 1 aliasing tree_borrows do\n'
            '  fn f (h: Int) -> Int effects none do\n'
            '    store seq h 1 add 2\n'
            '  end\n'
            'end\n'
        ),
        "probe_cas.themis": (
            'module probe id "probe.cas" generation 1 aliasing tree_borrows do\n'
            '  fn f (h: Int) -> Int effects none do\n'
            '    cas seq h 0 1 add 2\n'
            '  end\n'
            'end\n'
        ),
    }
    for name, source in probes.items():
        write(CASES / "ambiguity" / name, source)

    print("cases written: %s" % CASES)


if __name__ == "__main__":
    main()
