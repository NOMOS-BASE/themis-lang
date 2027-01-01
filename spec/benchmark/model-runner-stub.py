#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Deterministic external model-runner stub for the THEMIS-BENCH-001
themis-bench-runner-v1 protocol.

This is the CI stub for the external runner path: it is a separate process
that speaks the same line-delimited JSON protocol as a real model runner, but
it has no model call, no network access and no randomness. It answers each
request with the recipe expansion of the seeded task sources (the same
strategy as the cold-start arm's clean template expansion), so a stub report
exercises the protocol, the report schema 2.0 model shape and the threshold
evaluation without claiming a language-model baseline.

Protocol (one request line on stdin -> one response line on stdout):

  request:  {"protocol": "themis-bench-runner-v1", "kind": "generate",
             "task_id": ..., "attempt": N, "max_repair_iterations": N,
             "prompt": ..., "seed_program": ..., "seed_files": [...],
             "context": ..., "diagnostic_codes": [...],
             "previous_candidate": null | {"entry": ..., "files": [...]}}
  response: {"protocol": "themis-bench-runner-v1",
             "model_identity": {"model_id": ..., "model_version": ...,
                                "provider": ...},
             "candidate": {"entry": ..., "files": [{"path": ..., "source": ...}]},
             "transcript": ["..."]}

Usage:  themis-bench run --model-runner "python3 spec/benchmark/fixtures/model_runner_stub.py"

The process exits 0 after stdin reaches EOF.
"""

import json
import sys

PROTOCOL = "themis-bench-runner-v1"
MODEL_IDENTITY = {
    "model_id": "themis-bench-stub",
    "model_version": "1.0.0",
    "provider": "themis-bench",
}


def parse_recipe(prompt):
    marker = "Recipe: "
    start = prompt.rfind(marker)
    if start < 0:
        return {}
    tail = prompt[start + len(marker):]
    line = tail.split("\n", 1)[0]
    recipe = {}
    for raw_item in line.split(" | "):
        item = raw_item.strip()
        if not item.startswith("fn "):
            continue
        rest = item[3:]
        body_pos = rest.find(" body ")
        if body_pos < 0:
            continue
        head = rest[:body_pos].strip()
        body = rest[body_pos + len(" body "):].strip()
        fn_name = head.replace("(", " ").split()[0] if head else ""
        if fn_name:
            recipe[fn_name] = body
    return recipe


def fn_name_of_line(line):
    trimmed = line.strip()
    if not trimmed.startswith("fn "):
        return None
    rest = trimmed[3:]
    name = rest.replace("(", " ").split()[0] if rest.split() else ""
    return name or None


def apply_recipe(source, recipe):
    lines = source.split("\n")
    out = []
    index = 0
    while index < len(lines):
        line = lines[index]
        trimmed = line.strip()
        if trimmed.startswith("fn ") and trimmed.endswith("do"):
            name = fn_name_of_line(line)
            end = index + 1
            while end < len(lines) and lines[end].strip() != "end":
                end += 1
            if name is not None and end < len(lines):
                out.append(line)
                if name in recipe:
                    out.append("    " + recipe[name])
                else:
                    out.extend(lines[index + 1:end])
                out.append(lines[end])
                index = end + 1
                continue
        out.append(line)
        index += 1
    return "\n".join(out)


def respond(request):
    prompt = request.get("prompt", "")
    seed_program = request.get("seed_program", "")
    recipe = parse_recipe(prompt)
    entry = apply_recipe(seed_program, recipe)
    files = []
    for seed_file in request.get("seed_files", []):
        files.append(
            {
                "path": seed_file["path"],
                "source": apply_recipe(seed_file["source"], recipe),
            }
        )
    task_id = request.get("task_id", "?")
    attempt = request.get("attempt", 0)
    return {
        "protocol": PROTOCOL,
        "model_identity": dict(MODEL_IDENTITY),
        "candidate": {"entry": entry, "files": files},
        "transcript": [
            "stub deterministic candidate task=%s attempt=%s" % (task_id, attempt)
        ],
    }


def main():
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        request = json.loads(line)
        response = respond(request)
        sys.stdout.write(json.dumps(response, sort_keys=True, separators=(",", ":")))
        sys.stdout.write("\n")
        sys.stdout.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
