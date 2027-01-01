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


STAGE_B_POSITIVE = {
    "stage_b_lifetime_borrow": 'module m id "themis.gx.stageb.lifetime_borrow" generation 1 aliasing tree_borrows do\n  fn pick [region a] (x: borrow a Int) -> borrow a Int effects none do\n    ret x\n  end\nend\n',
    "stage_b_region_alloc": 'module m id "themis.gx.stageb.region_alloc" generation 1 aliasing tree_borrows do\n  record pt { x: Int }\n  fn f (allocator heap: Allocator) -> Int effects memory_mutate do\n    region rr alloc heap do\n      let p: pt = alloc heap pt\n      ret 1\n    end\n  end\nend\n',
    "stage_b_arena_alloc": 'module m id "themis.gx.stageb.arena_alloc" generation 1 aliasing tree_borrows do\n  record pt { x: Int }\n  fn f (allocator heap: Allocator) -> Int effects memory_mutate do\n    arena ar alloc heap do\n      let p: pt = alloc heap pt\n      ret 1\n    end\n  end\nend\n',
    "stage_b_scope_task": 'module m id "themis.gx.stageb.scope_task" generation 1 aliasing tree_borrows do\n  fn run (cancel tok: CancelToken) -> Unit effects cancel, task_control do\n    scope s fail_fast timeout 100 milliseconds cancel tok do\n      task child do\n        ret unit\n      end\n      join\n    end\n    ret unit\n  end\nend\n',
    "stage_b_capability_attenuate": 'module m id "themis.gx.stageb.capability_attenuate" generation 1 aliasing tree_borrows do\n  capability fs filesystem\n  grant fs at boundary main\n  fn f (move c: capability fs) -> capability fs effects filesystem do\n    let d: capability fs = attenuate c { read }\n    ret d\n  end\nend\n',
    "stage_b_capability_audit_grant": 'module m id "themis.gx.stageb.capability_audit_grant" generation 1 aliasing tree_borrows do\n  capability p process_control\n  grant p at boundary main audit\n  export version 1 fn entry (grant c: capability p) -> capability p effects none do\n    ret c\n  end\nend\n',
    "stage_b_result_option_propagate": 'module m id "themis.gx.stageb.result_option_propagate" generation 1 aliasing tree_borrows do\n  trait Convert [t] do\n    fn convert_err () -> t effects none\n  end\n  fn f (r: Result <Int, Text>) -> Result <Int, Text> effects none do\n    ret ok(r propagate)\n  end\n  fn g (o: Option <Int>) -> Option <Int> effects none do\n    ret some(o propagate)\n  end\n  fn h (msg: Text) -> Result <Int, Int> effects none do\n    ret err(convert_to Int (msg))\n  end\nend\n',
    "stage_b_panic_termination": 'module m id "themis.gx.stageb.panic_termination" generation 1 aliasing tree_borrows termination unwind do\n  fn f (x: Int) -> Int effects none do\n    panic invariant_violation x\n  end\nend\n',
    "stage_b_low_level": 'module m id "themis.gx.stageb.low_level" generation 1 aliasing tree_borrows do\n  low_level do\n    fn raw (x: Int) -> Int effects memory_mutate do\n      ret x\n    end\n  end\nend\n',
    "stage_b_closed_effects": 'module m id "themis.gx.stageb.closed_effects" generation 1 aliasing tree_borrows termination abort do\n  fn io_fn () -> Int effects memory_mutate, filesystem, network, process_control, clock, random, logging, device, environment, task_control, cancel do\n    ret 1\n  end\nend\n',
}

STAGE_B_NEGATIVE = {
    "stage_b_neg_duplicate_effect": 'module m id "themis.gx.stageb.neg_duplicate_effect" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects memory_mutate, memory_mutate do\n    ret 1\n  end\nend\n',
    "stage_b_neg_unknown_effect": 'module m id "themis.gx.stageb.neg_unknown_effect" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects bogus do\n    ret 1\n  end\nend\n',
    "stage_b_neg_missing_policy": 'module m id "themis.gx.stageb.neg_missing_policy" generation 1 aliasing tree_borrows do\n  fn run (cancel tok: CancelToken) -> Unit effects cancel do\n    scope s timeout 1 seconds cancel tok do\n      join\n    end\n    ret unit\n  end\nend\n',
    "stage_b_neg_missing_timeout": 'module m id "themis.gx.stageb.neg_missing_timeout" generation 1 aliasing tree_borrows do\n  fn run (cancel tok: CancelToken) -> Unit effects cancel do\n    scope s fail_fast cancel tok do\n      join\n    end\n    ret unit\n  end\nend\n',
    "stage_b_neg_timeout_invalid": 'module m id "themis.gx.stageb.neg_timeout_invalid" generation 1 aliasing tree_borrows do\n  fn run (cancel tok: CancelToken) -> Unit effects cancel do\n    scope s fail_fast timeout 1 minutes cancel tok do\n      join\n    end\n    ret unit\n  end\nend\n',
    "stage_b_neg_missing_join": 'module m id "themis.gx.stageb.neg_missing_join" generation 1 aliasing tree_borrows do\n  fn run (cancel tok: CancelToken) -> Unit effects cancel do\n    scope s fail_fast timeout 1 seconds cancel tok do\n      ret unit\n    end\n    ret unit\n  end\nend\n',
    "stage_b_neg_task_outside_scope": 'module m id "themis.gx.stageb.neg_task_outside_scope" generation 1 aliasing tree_borrows do\n  fn run () -> Unit effects none do\n    task child do\n      ret unit\n    end\n    ret unit\n  end\nend\n',
    "stage_b_neg_invalid_panic_class": 'module m id "themis.gx.stageb.neg_invalid_panic_class" generation 1 aliasing tree_borrows do\n  fn f (x: Int) -> Int effects none do\n    panic fourth_class x\n  end\nend\n',
    "stage_b_neg_invalid_capability_class": 'module m id "themis.gx.stageb.neg_invalid_capability_class" generation 1 aliasing tree_borrows do\n  capability c bogus\n  fn f () -> Int effects none do\n    ret 1\n  end\nend\n',
    "stage_b_neg_missing_allocator": 'module m id "themis.gx.stageb.neg_missing_allocator" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects memory_mutate do\n    let x: Int = alloc 1\n    ret x\n  end\nend\n',
    "stage_b_neg_missing_audit": 'module m id "themis.gx.stageb.neg_missing_audit" generation 1 aliasing tree_borrows do\n  capability p process_control\n  grant p at boundary main\n  fn f () -> Int effects none do\n    ret 1\n  end\nend\n',
    "stage_b_neg_duplicate_right": 'module m id "themis.gx.stageb.neg_duplicate_right" generation 1 aliasing tree_borrows do\n  capability fs filesystem\n  grant fs at boundary main\n  fn f (move c: capability fs) -> capability fs effects filesystem do\n    let d: capability fs = attenuate c { read, read }\n    ret d\n  end\nend\n',
    "stage_b_neg_invalid_right": 'module m id "themis.gx.stageb.neg_invalid_right" generation 1 aliasing tree_borrows do\n  capability fs filesystem\n  grant fs at boundary main\n  fn f (move c: capability fs) -> capability fs effects filesystem do\n    let d: capability fs = attenuate c { jump }\n    ret d\n  end\nend\n',
    "stage_b_neg_propagate_misplaced": 'module m id "themis.gx.stageb.neg_propagate_misplaced" generation 1 aliasing tree_borrows do\n  fn f (x: Int) -> Int effects none do\n    let y: Int = propagate x\n    ret y\n  end\nend\n',
    "stage_b_neg_cancel_token_undeclared": 'module m id "themis.gx.stageb.neg_cancel_token_undeclared" generation 1 aliasing tree_borrows do\n  fn run () -> Unit effects none do\n    checkpoint ghost\n    ret unit\n  end\nend\n',
    "stage_b_neg_unwind_misplaced": 'module m id "themis.gx.stageb.neg_unwind_misplaced" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    unwind\n    ret 1\n  end\nend\n',
    "stage_b_neg_low_level_misplaced": 'module m id "themis.gx.stageb.neg_low_level_misplaced" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    low_level do\n      ret 1\n    end\n  end\nend\n',
}

POST_V1_POSITIVE = {
    "post_v1_ifc_refinement": 'module m id "themis.gx.postv1.ifc_refinement" generation 1 aliasing tree_borrows do\n  fn classify (x: secret Int, y: refine Int where it ge 0) -> secret Int effects none do\n    let z: secret Int = declassify x\n    ret z\n  end\nend\n',
    "post_v1_indexed_arrays_dependent_fn": 'module m id "themis.gx.postv1.indexed_arrays_dependent_fn" generation 1 aliasing tree_borrows do\n  dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do\n    ret xs\n  end\n  fn apply (f: dependent fn (Int) -> Int) -> Int effects none do\n    ret f(1)\n  end\n  export version 1 dependent fn exported (n: Int, xs: array Int n) -> array Int n effects none do\n    ret xs\n  end\nend\n',
    "post_v1_special_impl": 'module m id "themis.gx.postv1.special_impl" generation 1 aliasing tree_borrows do\n  trait Show [t] do\n    fn show (x: t) -> Int effects none\n  end\n  impl [t] Show for t do\n    fn show (x: t) -> Int effects none do\n      ret 1\n    end\n  end\n  impl special Show for Int do\n    fn show (x: Int) -> Int effects none do\n      ret x\n    end\n  end\nend\n',
    "post_v1_detached_task": 'module m id "themis.gx.postv1.detached_task" generation 1 aliasing tree_borrows do\n  fn run () -> Unit effects none do\n    detached task bg do\n      ret unit\n    end\n    ret unit\n  end\nend\n',
    "post_v1_effect_handler": 'module m id "themis.gx.postv1.effect_handler" generation 1 aliasing tree_borrows do\n  effect state do\n    fn get () -> Int effects none\n    fn put (v: Int) -> Unit effects none\n  end\n  fn run (x: Int) -> Int effects state do\n    let r: Int = handler perform state.get() with { return v -> v, get() -> resume(42) }\n    let s: Int = perform get()\n    ret r\n  end\nend\n',
}

POST_V1_NEGATIVE = {
    "post_v1_neg_missing_where": 'module m id "themis.gx.postv1.neg_missing_where" generation 1 aliasing tree_borrows do\n  fn f (x: refine Int) -> Int effects none do\n    ret x\n  end\nend\n',
    "post_v1_neg_missing_with": 'module m id "themis.gx.postv1.neg_missing_with" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let r: Int = handler 1 { return v -> v }\n    ret r\n  end\nend\n',
    "post_v1_neg_unknown_effect": 'module m id "themis.gx.postv1.neg_unknown_effect" generation 1 aliasing tree_borrows do\n  effect state do\n    fn get () -> Int effects none\n  end\n  fn f () -> Int effects nowhere do\n    ret 1\n  end\nend\n',
    "post_v1_neg_handler_clause_shape": 'module m id "themis.gx.postv1.neg_handler_clause_shape" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let r: Int = handler 1 with { get() 1 }\n    ret r\n  end\nend\n',
    "post_v1_neg_handler_missing_binding": 'module m id "themis.gx.postv1.neg_handler_missing_binding" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let r: Int = handler 1 with { return -> 1 }\n    ret r\n  end\nend\n',
    "post_v1_neg_detached_missing_task": 'module m id "themis.gx.postv1.neg_detached_missing_task" generation 1 aliasing tree_borrows do\n  fn f () -> Unit effects none do\n    detached do\n      ret unit\n    end\n    ret unit\n  end\nend\n',
    "post_v1_neg_dependent_missing_fn": 'module m id "themis.gx.postv1.neg_dependent_missing_fn" generation 1 aliasing tree_borrows do\n  fn f (x: dependent Int) -> Int effects none do\n    ret x\n  end\nend\n',
}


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

    for name, source in STAGE_B_POSITIVE.items():
        write(CASES / "positive" / "samples" / (name + ".themis"), source)
    for name, source in STAGE_B_NEGATIVE.items():
        write(CASES / "negative" / "rejects" / (name + ".themis"), source)
    for name, source in POST_V1_POSITIVE.items():
        write(CASES / "positive" / "samples" / (name + ".themis"), source)
    for name, source in POST_V1_NEGATIVE.items():
        write(CASES / "negative" / "rejects" / (name + ".themis"), source)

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
