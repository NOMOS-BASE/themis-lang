# themis-supervisor

External supervisor process for the Themis runtime-evolution profile
(THEMIS-REVEVO-001, DR-ARCH-D13 / D-29 / D-30, Stage F). Rust std-only: no
external crates, no `unsafe`, no libc.

The supervisor is a process **external** to the runtime it supervises and has
a separate failure domain from the worker process. It spawns and supervises a
worker binary, probes health, applies the policy-declared restart policy,
requests generation replacement/rollback over the protocol, retains rollback
artifacts, persists durable metadata and writes a `themis.runtime_evidence.v1`
record.

## Files

- `src/records.rs` — THEMIS-REVEVO-001 record types and closed JSON shapes:
  `themis.generation_archive.v1`, `themis.supervisor_health_request.v1`,
  `themis.supervisor_health_response.v1`, `themis.supervisor_state.v1`,
  `themis.runtime_evidence.v1`, `themis.deployment_record.v1`, plus the
  crate-local `themis.supervisor_control_request.v1` /
  `themis.supervisor_control_response.v1` records.
- `src/policy.rs` — `themis.supervisor_restart_policy.v1` parsing/validation
  and the bounded-backoff restart tracker (`max_restarts` per rolling
  `period_seconds`; `backoff_ms(attempt) = min(cap, base * 2^(attempt-1))`).
- `src/protocol.rs` — message parsing and echo validation
  (`REVO-ERR-HEALTH-ECHO`).
- `src/archive.rs` — retained generation archives under
  `<durable-dir>/archives/<generation>/` with SHA-256 digest verification.
  Archives are carrier-agnostic: `tier`, `carrier`, `bytecode_version` and
  the `artifact_kind` (`bytecode_container`, `native_object`, `module_meta`
  or `tir`) are retained verbatim, so an L2 `aot_native` generation is
  archived and rolled back like an L4 bytecode one.
- `src/state.rs` — atomic durable files (`state.json`, `evidence.json`,
  `replacement_log.json`, `pending.json`, `running.marker`, `state-store/`).
- `src/worker.rs` — process transport (`std::process::Command`, newline-
  delimited JSON on stdin/stdout) and the launcher abstraction.
- `src/supervisor.rs` — the supervisor engine.
- `src/bin/themis-supervisor.rs` — CLI (`run --script`, `serve`).
- `src/bin/themis-supervisor-stub.rs` — stand-in worker binary for tests and
  probes (NOT the runtime).

## Protocol schema

Health channel (published records, THEMIS-REVEVO-001 section 4.2):

- request `themis.supervisor_health_request.v1`:
  `{record_kind, schema_version, supervisor_id, probe_seq, target_process_id,
  target_generation}`
- response `themis.supervisor_health_response.v1`:
  `{record_kind, schema_version, supervisor_id, probe_seq,
  target_process_id, generation, status, last_heartbeat_seq,
  durable_state_checkpoint, observed_replacements, detail}`
- the response MUST echo `supervisor_id`, `probe_seq` and
  `target_process_id`; a mismatch is rejected with `REVO-ERR-HEALTH-ECHO`.
- a probe with no response within `--probe-timeout-ms` is recorded as
  `unreachable` and feeds the restart policy as condition `unreachable`.

Control channel (crate-local extension; the worker is the runtime host):

- request `themis.supervisor_control_request.v1`:
  `{record_kind, schema_version, op, generation, contract}` where `op` is one
  of `replace`, `rollback`, `health`, `shutdown`, `status`, `generation` is the
  target generation, and `contract` is `{migration_id, direction, validated}`
  or null.
- response `themis.supervisor_control_response.v1`:
  `{record_kind, schema_version, op, ok, generation, evidence_snapshot
  {generation, durable_state_checkpoint, observed_replacements},
  rejection_code, detail}`. The worker returns its current generation and an
  evidence snapshot.

Transport: one JSON record per line over the worker's stdin/stdout.

## Runtime host integration (stub adapter)

The worker binary is supplied by the caller (`--worker` + `--worker-args`).
Until the F1 runtime host is integrated, tests and probes use
`themis-supervisor-stub`, a stub adapter speaking the same protocol: it
answers health and control requests, writes `state-store/<checkpoint>`
durable state, and can inject worker faults with `--mode`
(`unhealthy`, `degraded`, `no-response`, `kill-on-replace`,
`kill-on-rollback`, `crash-on-start`), plus `--start-delay-ms` to delay worker
startup. QA integration with the F1 runtime host
replaces the stub binary on the same protocol; no supervisor code needs to
change. Deliberately NOT implemented here: reachability registry, state
migration transforms, quiesce/drain, and runtime-host state migration.

## Durable directory and recovery

- `state.json` — `themis.supervisor_state.v1`; `write_seq` is monotonic and a
  non-increasing write is rejected (`REVO-ERR-STALE`). A replacement writes
  `pending.json` first and then the `state.json` pending flag durably before
  the traffic shift and commits (current/rollback_target update) only after
  the worker confirms. A crash between the two writes leaves `pending.json`
  visible and recovery aborts it; recovery also aborts when state has
  `pending_replacement_id` without `pending.json`. The migration contract
  `direction` is validated against the closed set
  `forward|reverse|irreversible` and `migration_id` must be non-empty
  (`REVO-ERR-MIGRATION`) before any durable write.
- `evidence.json` — latest `themis.runtime_evidence.v1`, written after every
  event so evidence survives SIGKILL.
- `replacement_log.json` — committed replacement migrations (direction) so an
  irreversible migration still blocks rollback after a supervisor restart.
- `running.marker` — present while a supervisor is live. An existing marker on
  startup means the previous supervisor terminated uncleanly; the restarted
  supervisor records `fault_injection`, `recovery` and
  `durable_state_restored` events and continues from `current_generation`.
- `archives/<generation>/` — retained generation archive (`archive.json` +
  copied artifact payloads). `rollback_target.archive_digest` is the SHA-256 of
  the archive record bytes; rollback verifies that digest and every artifact
  payload digest and fails closed with `REVO-ERR-ARCHIVE` on mismatch/missing.
  A pending replacement left in flight by a crashed supervisor is aborted on
  recovery (`abort_keep_old_generation`, old generation kept as current).

## Fault injection and recovery tested

- health timeout / unhealthy worker -> bounded-backoff restart -> recovery;
- slow-start worker readiness (readiness probe bounded by
  `worker_start_timeout_ms`, no spurious restart);
- restart intensity above `max_restarts` in `period_seconds` -> escalation
  event and fail-closed stop (or parent_supervisor escalation);
- worker SIGKILL (`std::process::Child::kill`, SIGKILL on Unix) -> `process_exit`
  -> restart on the generation named by durable metadata -> durable state
  intact, evidence continuity;
- supervisor SIGKILL (`serve` killed, orphaned stub exits on stdin EOF) ->
  restart against the same durable directory -> marker detected, state and
  retained archives intact, generation continues, evidence records the fault
  and recovery;
- worker death during a pending replacement -> abort keep old generation,
  durable pending cleared, old generation restarted;
- supervisor crash with pending replacement on disk -> aborted on recovery
  (both crash-window rows: pending.json without state flag, and state flag
  without pending.json).

## Rollback limitation (THEMIS-REVEVO-001 section 4.7)

Rollback restores the previous **process generation** and the reverse-migrated
durable state only. **Side effects external to the worker process are NOT
rolled back**: an external file/flag, a payment capture, an external message
or an irreversible write to an external system stays in effect after rollback.
The deployment record `themis.deployment_record.v1` must declare the side
effect classes (`external_side_effects[]` with `side_effect_id`, `target`,
`mechanism` in `transaction|idempotency_key|durable_log|outbox|
compensating_action|none`, `compensated`) and document the limitation
(`rollback_limitation_documented` true, non-empty `rollback_limitation`).
Rollback fails closed with `REVO-ERR-DEPLOYMENT` when the limitation is not
documented or when a side effect declares `none` with `compensated` true. The
evidence record keeps the limitation visible in the rollback recovery event
(`... external side effects are NOT rolled back; deployment <id> documents the
limitation ...`). A rollback after a committed `irreversible` migration fails
closed with `failed_not_available` / `irreversible_no_reverse`.

## Evidence record and determinism

`themis.runtime_evidence.v1`: `{record_kind, schema_version,
runtime_evidence_version ("0.0.1"), evidence_class ("test"),
build_artifact_hash, module_generations[], replacement_events[],
rollback_events[], supervisor_events[]}` — the shape is the artifact's
section 5 table.

Deterministic fields vs timestamps: the evidence record, durable state,
archives and supervisor event details contain **no wall-clock timestamps, no
process ids and no filesystem paths**. Event ids are sequential (`sup-0001`,
`repl-0001`, `rb-0001`) and archive digests are content digests, so the same
operation sequence produces byte-identical evidence across runs (tested).
Timing values (probe timeout, backoff bounds) live in the supervisor caller
configuration/CLI flags, not in the evidence record (`probe interval` stays a
serve-loop CLI flag).
Scheduling timestamps are intentionally omitted from the evidence format;
there is no timestamp field in THEMIS-REVEVO-001 0.0.1 evidence records.

## Crates-local error codes

Published codes used: `REVO-ERR-HEALTH-ECHO`, `REVO-ERR-RESTART-POLICY`,
`REVO-ERR-ARCHIVE`, `REVO-ERR-DEPLOYMENT`, `REVO-ERR-STALE`,
`REVO-ERR-MIGRATION-VALIDATION`, `REVO-ERR-MIGRATION`, `BC-GEN-THIRD-LOAD`.
Crate-level extensions (not part of the published table):
`REVO-ERR-DURABLE-STATE` (durable state store missing/unreadable during
recovery), `REVO-ERR-PROTOCOL` (malformed protocol message),
`REVO-ERR-WORKER-SPAWN` (worker process cannot be spawned).

## Usage

```
# scripted sequence, writes evidence JSON to --evidence-out
themis-supervisor run --worker <stub-or-runtime-host> \
  --worker-args "--state-store-dir {durable_dir}/state-store --generation {generation} --checkpoint {checkpoint}" \
  --durable-dir <dir> --evidence-out <file> --module-id fixture.revevo.order \
  --init-spec <g1-spec.json> --retain <g2-spec.json> \
  --deployment <deployment-record.json> --script <script.txt>

# health loop with ready file, recoverable after SIGKILL
themis-supervisor serve --worker <stub> --worker-args "..." \
  --durable-dir <dir> --evidence-out <file> --module-id fixture.revevo.order \
  --init-spec <g1-spec.json> --probes 100000 --probe-interval-ms 50 \
  --ready-file <ready>
```

Script ops: `probe`, `retain <spec.json>`, `replace <generation>
<migration_id> <forward|reverse|irreversible> [valid|invalid]`, `rollback`,
`sigkill-worker`, `sleep <ms>`, `status`.

## Tests

`cargo test -p themis-supervisor`:
- 42 library unit tests (JSON codec, SHA-256 vectors, record fixture shapes,
  policy validation, protocol echo, archive verification, durable state);
- 24 engine tests (`tests/engine_fake.rs`, in-process fake worker);
- 8 process integration tests (`tests/supervisor_integration.rs`, real stub
  and supervisor child processes, SIGKILL injection, deterministic evidence).

## Not in scope (deliberately omitted)

- releasing non-target archives under a retention policy;
- state migration transforms and migration validation engine;
- runtime host integration (F1) — stub adapter used;
- quiesce/drain and reachability registry;
- timestamps in the evidence record (format has none in 0.0.1).
