# Zero-copy host-buffer reads for file, socket, TLS and DNS

Status: design approved by the lead (ABI 0.6.0 additive bump with the four
direct-into symbols, the runtime-resource task's additive `_themis_rt_alloc_checked`, and the three now-published output-sink symbols (61 -> 69 published symbols), 1 MiB network/file direct-read cap, DNS/directory any
positive capacity, direct-into caller-buffer convention accepted as
transitional). Implemented across the dependency chain: selfhost-dev's A
change landed as `0af9bf9` (host output sinks, ABI 0.6.0 with 69 published
rows, `HOST_SYMBOLS` 69, `BINDINGS_ABI_ARTIFACT_VERSION`/`std/host-bindings.json`
at 0.6.0 and the harness manifest literal at 0.6.0; harness ABI count
assertion 69 passes 24/24 integration tests); runtime-resource-dev landed as
`410394b` (`_themis_rt_alloc_checked`, its five allocator rebindings and the
resource ledger); scheduler-dev's hook landed as `d30d838`; task-23 then added
the four direct-into read symbols and counters to host-runtime, the nine read
bindings, the direct-into standard-library read paths with `-11` ->
`STD-E-MEM-01` mappings, the large/large/too-small fixtures and the
`tests/zero-copy` evidence runner (12/12 cases complete), and regenerated the
stdlib reloadable export lists and `RESULTS.*` (367/367 fixtures pass). The
specification edits (`spec/abi/themis-abi-arm64.md` 0.6.0,
`spec/stdlib/themis-stdlib.md` 0.0.9) and this design were committed ahead of
the implementation and now describe the landed state.
Date: 1 January 2027.
Scope: `std.fs.file`, `std.fs.dir`, `std.net.socket`, `std.net.tls`,
`std.net.dns`, `std.http.server`, `std.proto.http`, `std.proto.websocket`,
`compiler/crates/host-runtime`, `compiler/crates/llvm/src/host_bindings.rs`,
`std/host-bindings.json`, `spec/abi/themis-abi-arm64.md`,
`spec/stdlib/themis-stdlib.md`, `tests/zero-copy/**`.
Non-goals: the bootstrap-private output sink (`selfhost.compiler`), a general
borrow checker, mutable buffer types, Linux/Windows direct paths, UDP sender
addresses, async I/O.

## 1. Current model: two copies and a host-buffer handle

The ABI 0.5.0 host-buffer convention (THEMIS-ABI-001 section 3.4) produces a
positive **host-buffer handle** from the default or explicit allocator, then
copies the whole value into module memory:

1. The host reads from the OS/provider into a host allocation: for example
   `_themis_rt_fs_read_bytes` allocates `max_len` bytes from `heap` (the
   default heap when 0), reads `n` bytes into it and inserts a
   `HandleEntry::HostBuf(HostBufData { ptr, len: n, cap: max_len, heap })`.
   `_themis_rt_net_recv_bytes`, `_themis_rt_net_udp_recv_bytes`,
   `_themis_rt_fs_dir_name_bytes` and `_themis_rt_net_resolve_addr` follow the
   same shape; the address formatter allocates from the default heap.
2. The module calls `_themis_rt_buf_len(handle)` and allocates its own
   `Text`/`Bytes` buffer of at least that length.
3. The module calls `_themis_rt_buf_copy(handle, buf_ptr, buf_cap)`, which
   performs a whole-value `copy_nonoverlapping` into module memory. No partial
   copy exists; a too-small target receives nothing and returns the full
   length.
4. The module calls `_themis_rt_buf_release(handle)`; a handle still live at
   `_themis_rt_fini` is released by the runtime. A released handle answers
   `-1`, never a fault.

The observable read-back APIs are `std.fs.file/file_read_into`,
`std.fs.dir/dir_entry_name_into`, `std.net.socket/net_recv_bytes`,
`std.net.socket/net_udp_recv_bytes`, `std.net.tls/tls_recv_bytes`,
`std.net.dns/dns_resolve_addr`, and the internal receive helpers of
`std.proto.http`, `std.proto.websocket` and `std.http.server`. All of them
take a caller-supplied `Text` buffer and return the byte count; the bytes are
then read with `text_len`/`text_byte_at`/`text_slice`.

Costs for an `n`-byte read:

- host allocation `n` bytes from `heap` and a free, plus a handle-table
  insert/remove;
- the OS/provider write into the host buffer (unavoidable for `read`/`recv`/
  `SSLRead`/data formatting) and a second full `n`-byte `memcpy` from the host
  buffer into module memory;
- a `max_len` bound of 1..65536 for the network producers and the file-buffer
  producer, so a large read needs several round trips even before the copy.

Unavoidable copies at the bottom of the stack: a kernel `read`/`recv` into
some user buffer, TLS record decryption into the read buffer, and a directory
or DNS string that the host owns before it can hand it out. The copy this
design removes is the **host-buffer to module-buffer** copy and its host
allocation/handle round trip.

## 2. Chosen design: direct host reads into the caller-owned module buffer

The primary zero-copy path is a family of **direct-into** host operations that
borrow the caller's module `Text` buffer for the duration of the call and
write the bytes directly into it. No host buffer, no host-buffer handle, no
`buf_copy`, no `buf_release`, and no host allocation are involved in the read
itself.

This is the "direct host operations" branch of the owner request. A borrowed
view type is evaluated in section 3 and deferred.

### 2.1 New host runtime symbols (ABI 0.6.0)

| Symbol | Signature | Contract |
|---|---|---|
| `_themis_rt_net_recv_into` | `(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64` | Requires the `read` right and a live TCP or TLS connection handle. `buf_len` is closed 1..1048576 and `buf_ptr > 0`; reads up to `buf_len` bytes directly into the caller buffer; returns the byte count `0..=buf_len` (`0` = orderly EOF), or `-1` closed/reset, `-3` timeout, `-4` cancelled, `-10` bad buffer/parameter or refused capability. No host allocation and no host-buffer handle. |
| `_themis_rt_net_udp_recv_into` | same signature | Requires the `read` right on a bound UDP socket handle. Reads one datagram up to `buf_len` directly into the caller buffer; returns the datagram byte count (bounded by `buf_len`, excess datagram bytes are discarded exactly as in the existing bounded `_themis_rt_net_udp_recv`); sender address is still not exposed. Same failures. |
| `_themis_rt_net_resolve_addr_into` | `(cap: i64, name_ptr: i64, name_len: i64, family: i64, index: i64, timeout_ms: i64, cancel_scope: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `call` right. Resolves under the closed family set 0/1/2 exactly like `_themis_rt_net_resolve_addr` and formats the 0-based element `index` directly into the caller buffer. `buf_len` is positive (no upper bound; the formatted IPv4/IPv6 text is at most 45 bytes and only those bytes are written). Returns the formatted length `1..=45` on success. `-10` when the buffer is smaller than the formatted text (nothing is written), family outside 0..2, bad capability or bad parameter; `-5` invalid name or negative index; `-6` index at/above the count or no address; `-3` timeout; `-4` cancelled. No host allocation. |
| `_themis_rt_fs_dir_name_into` | `(cap: i64, token: i64, buf_ptr: i64, buf_len: i64) -> i64` | Requires the `read` right and a live directory-entry token. `buf_len` is positive (no upper bound); copies the entry-name UTF-8 bytes directly into the caller buffer and returns the length, or `-4` when the name does not fit (nothing is written), `-3` refused capability, `-5` unknown token, `-6` non-token handle. No host allocation. The entry name is owned by the host's directory snapshot, so one copy from that snapshot is unavoidable; this path removes the host allocation, handle and `buf_copy` round trip. |

`std.fs.file` does not need a new symbol: `_themis_rt_fs_read` already reads
up to `buf_len` bytes directly into `(buf_ptr, buf_len)` and returns the
byte count. The module gains a second binding to it whose third parameter is
a `text` (see section 4), so `file_read_into` uses the existing direct-into
symbol.

Common direct-into rules (to be added to ABI section 3.4):

- The caller owns the buffer value; the host **borrows** `(buf_ptr, buf_len)`
  only for the duration of the call and never retains the pointer.
- No host-buffer handle is created and no host allocator is called. No
  `_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release` call is
  needed or expected on the direct path.
- On success only bytes `[0, n)` are defined; bytes `[n, buf_len)` are left
  unchanged. On a negative result the buffer contents are unspecified and
  must not be used.
- No partial write for DNS or directory names: a buffer that cannot hold the
  whole value receives `-10`/`-4` and stays untouched. Stream reads
  (TCP/TLS/UDP/file) are bounded reads: they return the bytes delivered up to
  `buf_len` and never write beyond `buf_len`.
- Pointer and length validation follow the existing `_themis_rt_fs_read`
  contract: `buf_ptr > 0` for a positive length and `usize` conversion is
  bounded by the closed length limits; a module that passes a forged pointer
  is outside the ABI caller contract, exactly as for existing host-buffer and
  write calls.
- The platform fallback for a direct-into symbol on a non-macOS target is the
  same refusal ordinal as its host-buffer sibling (`-10` for network/DNS,
  `-4` for file/dir); no data is fabricated.

### 2.2 Public module APIs and compatibility

Public signatures do not change. The host-buffer allocator parameter (`heap`)
stays in the public signatures for source compatibility and is ignored on the
direct path; the old host-buffer producers and accessors stay published for
fallback and for callers that need a length query before allocating.

| Public API (unchanged signature) | Direct path | Buffer capacity accepted | Error mapping |
|---|---|---|---|
| `std.fs.file/file_read_into(handle, heap, buf)` | `_themis_rt_fs_read(cap, handle, ptr, len)` | `text_len(buf)` in 1..1048576; else `STD-E-FS-04` without a host call | negative status through the existing `fs_error_code`; `0` at EOF |
| `std.fs.dir/dir_entry_name_into(token, heap, buf)` | `_themis_rt_fs_dir_name_into(cap, token, ptr, len)` | `text_len(buf) >= 1` (no upper bound; too small returns `STD-E-FS-04` from the host); empty returns `STD-E-FS-04` without a host call | `-4` (too small/I/O) -> `STD-E-FS-04`; `-3` -> `STD-E-FS-03`; `-5`/`-6` unchanged |
| `std.net.socket/net_recv_bytes(handle, heap, timeout_ms, cancel_scope, buf)` | `_themis_rt_net_recv_into(cap, handle, ptr, len, timeout_ms, cancel_scope)` | `text_len(buf)` in 1..1048576; else `STD-E-NET-10` without a host call | existing `net_error_code`; `0` at EOF |
| `std.net.socket/net_udp_recv_bytes(...)` | `_themis_rt_net_udp_recv_into(...)` | `text_len(buf)` in 1..1048576 | existing mapping; bounded datagram read |
| `std.net.tls/tls_recv_bytes(...)` | `_themis_rt_net_recv_into(...)` on the TLS connection handle | `text_len(buf)` in 1..1048576 | existing `tls_error_code`; TLS handles share the net receive dispatch |
| `std.net.dns/dns_resolve_addr(name, family, index, timeout, cancel, buf)` | `_themis_rt_net_resolve_addr_into(...)` | `text_len(buf) >= 1` (no upper bound; a too-small buffer returns `STD-E-NET-10` from the host); empty returns `STD-E-NET-10` without a host call | `-10` (including too-small buffer) -> `STD-E-NET-10`; `-5`/`-6`/`-3`/`-4` unchanged |
| `std.proto.http`, `std.proto.websocket` receive helpers | `_themis_rt_net_recv_into(...)` with the caller buffer | caller-chosen capacity in 1..1048576 | unchanged |
| `std.http.server` head receive | `_themis_rt_net_recv_into(...)` into the fixed head buffer | fixed 1296-byte head buffer | unchanged |

The compatibility host-buffer APIs (`net_recv_bytes`-producing host symbols,
`_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release`, and the
count-only `file_read`/`net_recv`/`net_udp_recv`/`tls_recv`/`dns_resolve`
operations) remain in the ABI and runtime. They are the fallback when a caller
does not know a capacity in advance and wants a length query first, and they
keep the old behavior for existing consumers and tests. The direct path is
selected by the module's own implementation (the `*_into` public APIs and the
protocol receive helpers), not by a runtime mode switch.

### 2.3 Buffer allocation and the initialization convention

The module buffer is a normal `Text` value allocated from the caller's
allocator inside the caller's region using existing primitives. A buffer of
capacity `n` can be built once and reused for repeated reads with the
doubling pattern already used by fixtures:

```
fn fx_grow (n: Int, heap: Allocator, acc: Text) -> Text effects memory_mutate do
  region rb alloc heap do
    ret if text_len(acc) ge n then acc
        else fx_grow(n, heap, text_concat(acc, acc, heap))
  end
end

let buf: Text = fx_grow(1048576, heap, "x")
```

`text_len(buf)` is the capacity. After `buf` is used as the direct-into
buffer, the returned count `n` is the initialized prefix; only bytes
`[0, n)` are meaningful. Building the buffer is a one-time O(n) allocation
and, when reused across reads, contributes no per-read copy. The allocation
goes through the explicit allocator parameter (`heap`); under the existing
LLVM allocator rule an explicit allocator parameter wins over the lexical
region, so the buffer and the intermediate doubling allocations are not freed
by region exit. Callers pass an arena handle or the process-lifetime default
heap (handle 0); tests do the same. A core allocation primitive would avoid
the intermediate doubling allocations (section 9.4).

`Text` is nominally immutable in the source language. The direct-into API
therefore uses the same explicit **initialization convention** as the
existing `file_read_into`/`net_recv_bytes`/`buf_copy` path: the caller passes
a freshly allocated, exclusively owned buffer whose bytes are not observed
through another live alias while the host call runs; the call initializes
`[0, n)`; after the call the value is treated as immutable again. The V1 type
system does not enforce uniqueness of `Text` values, so this is a caller
obligation, not a static guarantee. It is not a new unsoundness relative to
the existing copy path (which also writes into caller `Text` memory through
`_themis_rt_buf_copy`), and the direct path removes the host buffer that the
copy path allocated. A future immutable/borrowed buffer type or a linear
mutable-buffer token would make the obligation static; see section 3.

For very large reads the caller can size `buf` to the ABI bound and loop until
the read returns `0` (EOF) or the wanted total; a short TCP/TLS read is
normal. Adding a `text_alloc(n, allocator)` core primitive would make buffer
allocation O(1) instead of the doubling construction; that is a compiler
change (typeck/TIR/LLVM) owned by the compiler cards and is listed as a
reopening in section 9, not a prerequisite for zero-copy.

## 3. Rejected alternative: borrowed host-buffer view type

A borrowed view would keep the host buffer alive and let module code read it
without copying:

```
record byte_view { owner: Int, start: Int, len: Int }   // or a new TIR view type
```

Accessors such as `_themis_rt_buf_view_byte_at(view, index)` or a host
`compare`/`find` operation would read the host bytes through the view; the
owner handle would remain live until the view dies. This would avoid copying
for consumers that only need length/byte checks or can move their parsing to
the host.

It is not chosen for this task because:

- V1 has no general borrow/reference type or affine record tracking. A view is
  an `Int`-shaped handle; nothing statically prevents a view outliving its
  owner or an owner being released while views exist. Runtime refcounting and
  epoch checks could make it memory-safe (a stale view answers `-1`), but
  leaked views would delay owner release until `_themis_rt_fini` and the
  language would still not be able to pass a view to `text_byte_at`,
  `text_slice`, `text_concat` or any library function that expects `Text`.
- Making a view usable as `Text`/`Bytes` without copying requires a new
  borrowed type in the parser/typeck/TIR/LLVM/VM and a borrow rule for
  `Text` slices. Those crates are outside this task's write scope and owned by
  the compiler cards; a new value representation also needs preservation/TCB
  evidence.
- The useful zero-copy case in the standard library is "read bytes from the
  OS into module memory and inspect them with the existing `Text`/`Bytes`
  primitives". Direct-into delivers that with no new type or compile rule.

Reopening condition: a compiler card adds a `view<bytes>` borrow type with
scope-checked lifetimes and a `text` view that the existing text primitives
accept; then large immutable reads could return a view over a host buffer
without the caller allocation and without the initialization convention.
Until then the direct-into family is the supported zero-copy path, and the
host-buffer handle plus `buf_copy` remains the read-only fallback.

Capability values are not reused as buffer tokens: they are authority grants
with derive/revoke semantics and closed classes; overloading them as memory
leases would couple unrelated ownership rules.

## 4. ABI, TIR, LLVM and runtime changes

### 4.1 THEMIS-ABI-001 0.6.0

- Add the four rows of section 2.1 to section 3.4 and the direct-into common
  rules paragraph. The closed published symbol count goes from 61 to 69: the four direct-into read symbols, the runtime-resource task's additive `_themis_rt_alloc_checked(allocator, size, align) -> i64` symbol (positive pointer on success or negative status -1 invalid arguments, -2 quota/OS exhaustion, -3 unknown/dead allocator; 0 never returned; never terminates; the existing `_themis_rt_alloc` becomes the implicit fail-fast path), and the three output-sink symbols `_themis_rt_output_open_path`, `_themis_rt_output_append` and `_themis_rt_output_close` (formerly bootstrap-private, now published in ABI 0.6.0; selfhost-dev adds their rows and the 69 count to `spec/abi`). The
  revision history records a MINOR additive bump 0.5.0 -> 0.6.0; the ABI
  profile version remains 0.0.1 and no layout, register, tag or entry/exit
  rule changes.
- Keep the 0.5.0 host-buffer rows and accessors unchanged. Do not reuse the
  bootstrap-private `selfhost.compiler` output sink symbols (those are not in
  the published ABI; they belong to the selfhost-dev change and must not be
  mixed with this one).
- Update the affected module rows (`std.fs.file`, `std.fs.dir`,
  `std.net.socket`, `std.net.tls`, `std.net.dns` and the protocol modules'
  receive rows where they reference `_themis_rt_net_recv_bytes`) to name the
  direct-into path as the preferred observable-read path and the host-buffer
  path as the compatibility fallback.

### 4.2 TIR and host bindings

No TIR instruction, predeclared primitive, type or VM change is required. The
existing host argument convention already expands a `text` parameter to
`(ptr, len)` in any parameter position, and a host result stays one `i64`.
The new bindings in `std/host-bindings.json` are:

| Module | Function (exported raw intrinsic; internal binding only) | Host symbol | Binding params |
|---|---|---|---|
| `std.fs.file` | `rt_fs_read_into_raw` | `themis_rt_fs_read` | `["i64", "i64", "text"]` |
| `std.fs.dir` | `rt_fs_dir_name_into_raw` | `themis_rt_fs_dir_name_into` | `["i64", "i64", "text"]` |
| `std.net.socket` | `rt_net_recv_into_raw` | `themis_rt_net_recv_into` | `["i64", "i64", "text", "i64", "i64"]` |
| `std.net.socket` | `rt_net_udp_recv_into_raw` | `themis_rt_net_udp_recv_into` | `["i64", "i64", "text", "i64", "i64"]` |
| `std.net.tls` | `rt_net_recv_into_raw` | `themis_rt_net_recv_into` | `["i64", "i64", "text", "i64", "i64"]` |
| `std.net.dns` | `rt_net_resolve_addr_into_raw` | `themis_rt_net_resolve_addr_into` | `["i64", "text", "i64", "i64", "i64", "i64", "text"]` |
| `std.proto.http`, `std.proto.websocket`, `std.http.server` | receive helper intrinsic | `themis_rt_net_recv_into` | `["i64", "i64", "text", "i64", "i64"]` |

Each new raw intrinsic carries a `grant` capability parameter, so it is
declared `export` like the existing `rt_*_raw` intrinsics (the grant
parameter model admits a grant parameter only on an entry function); it is an
internal host-binding entry point, not a public standard-library operation.
The existing `rt_*_raw`/`rt_*_bytes_raw` intrinsics, host-buffer producers and
count-only operations stay as the compatibility fallback.

`compiler/crates/llvm/src/host_bindings.rs` adds the four symbols to
`HOST_SYMBOLS` (keeping the bootstrap three separate) and updates
`BINDINGS_ABI_ARTIFACT_VERSION` to `0.6.0`. The binder's signature check
already accepts `text` in the listed positions and matches the C argument
order after expansion: `(cap grant, handle, ptr, len, timeout_ms,
cancel_scope)` and `(cap grant, name ptr, name len, family, index, timeout_ms,
cancel_scope, buf ptr, buf len)`.

`std/host-bindings.json` and `llvm/src/host_bindings.rs` are being edited by
selfhost-dev for the bootstrap output sink. This task edits them only after
the lead's GO; the two changes must be merged without dropping the bootstrap
entries.

### 4.3 Host runtime

- `compiler/crates/host-runtime/src/macos.rs`: implement one direct-into
  function per symbol using the existing `conn_read`, UDP receive, address
  formatting and directory-entry snapshot code. For files, reuse the
  existing `fs_read` direct read; clone the file handle and drop the runtime
  table lock before the blocking read (as the host-buffer path already does)
  so a large read does not hold the global runtime lock. For TLS, `SSLRead`
  writes into the caller slice through the existing `TlsSession::read`
  interface; no internal buffer is inserted into the handle table.
- `compiler/crates/host-runtime/src/lib.rs`: public Rust functions and thin
  `#[no_mangle]` C wrappers for the four symbols; shared validation helpers;
  no allocator call, no `insert_host_buf`, no handle-table entry.
- Add public Rust-only counters (not C ABI symbols) for the no-copy proof:
  `HostBufferStats { host_buf_allocations, buf_copy_calls, buf_copy_bytes,
  direct_read_calls, direct_read_bytes }`, a `host_buffer_stats()` getter and
  a reset for tests. The existing host-buffer producers increment
  `host_buf_allocations`; `buf_copy` increments calls/bytes; each direct-into
  function (including the reused direct file read) increments calls/bytes.
  When the environment variable `THEMIS_RT_STATS=1` is set, `finish_runtime`
  writes one `themis-rt-stats: ...` line to stderr before returning; without
  the variable no output changes. The line is test evidence, not part of the
  ABI, and the harness call mode already exposes fixture stderr in its JSON
  report.
- `finish_runtime` behavior for host buffers is unchanged; direct-into
  creates none.
- Resource status: host status `-11` (`HOST-E-RESOURCE`) is the agreed
  resource/quota-failure status of host allocation-backed read paths (the
  host-buffer producers return it when quota or OS allocation fails). The
  direct-into functions do not allocate on their direct path and normally
  return only their row ordinals; a provider or host resource failure may
  still return `-11`. Every read error mapping (`fs_error_code`,
  `net_error_code`, `tls_error_code`, `dns_error_code`, `proto_error_code`
  and the server's `net_error_code`) maps `-11` to `STD-E-MEM-01` in addition
  to its existing ordinals. The `std.mem.allocator`/`std.mem.region`
  `_themis_rt_alloc_checked` status mapping is owned by the runtime-resource
  task (not this design). Lead ruled Option A for the allocator rebinding:
  lang-runtime-dev's first host-runtime slot rebinds all five `rt_alloc_raw`
  entries (`std.mem.allocator`, `std.mem.region`, `std.core.collections`,
  `std.fs.file`, `std.crypto.random`) to `themis_rt_alloc_checked` and changes
  the three non-mem modules' pointer checks to `gt 0` / `le 0` (and their free
  guards to `gt 0`), keeping `STD-E-COR-02` / `STD-E-FS-04` / `STD-E-CRY-03`;
  the zero-copy rebase leaves those five bindings and checks to that slot and
  only adds the read bindings/read path in `std.fs.file` (disjoint lines).
  Confirmed with lang-runtime-dev: `_themis_rt_alloc_checked`
  has the same three-i64 shape as `_themis_rt_alloc` (pointer > 0 on success or
  negative status `-1` invalid arguments, `-2` quota/OS failure, `-3`
  unknown/dead allocator; `0` never returned), so `rt_alloc_raw` intrinsic
  signatures stay unchanged and only the host-symbol binding moves to
  `themis_rt_alloc_checked`; `std.mem.allocator` maps any non-positive result
  to `STD-E-MEM-01`, `std.mem.region` maps `-3` to `STD-E-MEM-03` and other
  non-positive results to `STD-E-MEM-01`. `HOST-E-RESOURCE = -11` does not
  collide with any direct-into ordinal. The split recorded with
  lang-runtime-dev (`docs/design/runtime-resource-manager.md` commit `85fd70b`,
  section 4.4): direct-into reads borrow the caller buffer, allocate nothing
  and consume no runtime resource budget on the direct path (returning `-11`
  only on a provider or host resource failure); the allocation-backed
  host-buffer producers (`fs_read_bytes`, `fs_dir_name_bytes`,
  `net_recv_bytes`, `net_udp_recv_bytes`, `net_resolve_addr`) return `-11` on
  quota or OS allocation failure and keep their existing codes for
  invalid/oversized requests; this workstream owns the `-11 -> STD-E-MEM-01`
  read error mappings and leaves the producer allocation/ledger logic to the
  runtime-resource task.

## 5. Ownership, lifetime and borrow rules

Rules for the direct-into family:

1. **Owner.** The caller owns the `Text` buffer value and its allocation for
   the whole call. The host borrows `(buf_ptr, buf_len)` for the dynamic
   extent of the call only.
2. **No escape.** The host stores no pointer, length pair, or reference to
   the buffer after the call returns. There is no handle, no release call and
   no finalizer work for the buffer.
3. **Write extent.** The host writes only within `[0, buf_len)`; on success
   `[0, n)` is initialized and `[n, buf_len)` is unchanged; on error the
   buffer is unspecified and the caller must not read it as a result.
4. **No partial value.** DNS and directory-name operations write nothing and
   return `-10`/`-4` when the buffer cannot hold the whole value. Stream
   reads return a bounded count and never claim a longer value.
5. **Exclusivity.** While the call runs, no other live alias of the buffer is
   read or written (including by a concurrently running task or shared
   thread). The caller passes a freshly allocated or quiescent buffer; after
   a successful read the initialized prefix is immutable to the module.
   V1 cannot statically prove uniqueness of `Text`; this is a documented
   caller obligation (section 2.3), the same convention the existing copy
   path relies on. A future mutable/linear buffer type would make it static.
6. **Capacity.** `text_len(buf)` is capacity, not the initialized length.
   Callers use the returned count for subsequent `text_slice`/`text_byte_at`
   accesses; bytes past `n` are not part of the result.
7. **Fallback.** A caller that cannot size its buffer up front uses the
   existing host-buffer handle path: `buf_len` to size, `buf_copy` to copy,
   `buf_release` to free. That path keeps its whole-value/no-partial-copy and
   handle-liveness rules; it is not zero-copy and its finalizer releases
   leaked handles.
8. **Capability authority.** Direct-into operations perform the same
   capability checks and right masks as their host-buffer siblings (`read`
   for file, directory name and receive; `call` for DNS resolve). No buffer
   handle grants authority; the capability grant is unchanged.
9. **Cancellation and deadlines.** The same `timeout_ms`/`cancel_scope`
   checkpoint rules apply, with the same negative ordinals. A cancelled or
   timed-out call may leave part of the buffer written; the caller treats
   bytes as unspecified on any negative result.
10. **No root-grant or revoke interaction.** Buffer handles are memory
    resources, not capability values; direct-into does not affect the
    conservative `capability_revoke` policy.

## 6. Safety and fallback

- **Memory safety.** No host allocation, no host pointer retention and no
  handle table entry means no use-after-release, leaked handle, or stale
  handle on the direct path. Lengths are bounded before casting to `usize`;
  buffers with `buf_ptr <= 0` or a zero/large `buf_len` are refused before
  any slice is formed. The caller-supplied pointer is trusted exactly as the
  ABI already trusts `_themis_rt_fs_read`/`_themis_rt_fs_write` and the
  `buf_copy` destination buffer; this task does not add a new pointer-trust
  class.
- **Blocking.** Network/TLS reads continue to clone the connection/session
  and release the runtime table lock before blocking. The direct file read
  clones the file handle so the global lock is not held across disk I/O.
- **Platform fallback.** On non-macOS targets the new C wrappers return the
  same refusal ordinals as the existing host-buffer producers (`-10` for
  network/DNS, `-4` for file/dir); the module maps them through the existing
  error tables. No direct path is claimed on other platforms.
- **Provider fallback.** If a future TLS/transport provider cannot read into
  a caller buffer, that provider keeps the host-buffer producer and the
  module's direct path returns the provider's refusal; the compatibility API
  remains available. The macOS SecureTransport provider takes a caller
  buffer in `SSLRead`, so no fallback is needed there.
- **Compatibility fallback.** Existing `*_bytes` host symbols, `buf_len`/
  `buf_copy`/`buf_release`, count-only reads and public signatures remain.
  No existing stdlib fixture changes its expected result; the only observable
  expansion is that the `*_into` read APIs accept buffer capacities up to
  1048576 (previously 65536), which existing fixtures do not reject.

## 7. Performance expectations

For an `n`-byte read the direct path removes one `n`-byte host-to-module
`memcpy`, one `n`-byte host allocation/free and two handle-table operations.
The remaining work is the unavoidable OS/provider write into the caller
buffer plus the capability check. Expected effects:

- `buf_copy_bytes` for a direct read is **0**, and `host_buf_allocations` is
  **0** (this is the acceptance criterion, not a wall-clock claim).
- Memory peak for the read drops by at least `n` bytes (no second copy).
- Large reads up to 1 MiB need one call instead of ceil(n / 65536) calls;
  latency should improve by roughly one `memcpy` plus allocator overhead.
- TLS receive removes the extra post-decryption copy; the SecureTransport
  decrypt still writes into the caller buffer once.
- DNS address formatting writes directly into the caller buffer (no host
  allocation for a 15-45 byte string); the gain is small in absolute terms
  but removes host allocation/handle churn on every resolution.
- Wall-clock timing is machine-dependent and will be recorded as a separate
  benchmark (old path vs direct path on a 1 MiB file and loopback socket) in
  `tests/zero-copy/RESULTS.*`; no fixed speedup number is promised.

## 8. Test plan proving no copy

The acceptance is layered so that a passing result is not merely "the bytes
look right":

### 8.1 Host-runtime integration tests (`compiler/crates/host-runtime/tests/zero_copy.rs`)

Direct Rust calls against temporary files, loopback sockets and the local TLS
peer, with the new counters:

- `fs_read_into_direct_large`: write a 1 MiB pattern, open/seek, call the
  direct file read into a 1 MiB Rust buffer; assert `n`, content and
  `host_buf_allocations == 0`, `buf_copy_calls == 0`, `buf_copy_bytes == 0`,
  `direct_read_calls >= 1`, `direct_read_bytes >= n`.
- `net_recv_into_loopback_tcp` and `net_recv_into_loopback_tls`: bind/listen/
  connect/accept (TLS via `tls_loopback`), send a large payload, receive with
  the direct symbol into a caller buffer; assert bytes and zero-copy counters.
- `net_udp_recv_into`: one datagram into a caller buffer; same counters.
- `net_resolve_addr_into`: `localhost`/numeric literal into a 46-byte buffer;
  assert formatted text, and a too-small buffer returns `-10` with no write;
  zero host-buffer allocations.
- `fs_dir_name_into`: directory with a known entry; name into caller buffer;
  too-small buffer returns `-4` with no write; zero host-buffer allocations.
- `host_buffer_fallback_counters`: existing `*_bytes` + `buf_copy` path
  increments `host_buf_allocations` and `buf_copy_bytes`; proves the counters
  actually detect a copy.
- Negative checks: empty/zero buffer, invalid handle, refused capability,
  wrong handle kind and (for net) cancelled/timeout; no panic and same
  ordinals as the old path.

Run with `--test-threads=1` because the counters are process-global; each test
snapshots and asserts deltas (or uses the reset helper).

### 8.2 Standard-library fixtures (evidence through the real module path)

Existing 363 fixtures stay green and now exercise the direct path where they
use the `*_into`/`*_bytes` APIs. Add large-read fixtures (total grows from
363):

- `std.fs.file/positive/large_zero_copy_read`: 1 MiB file written and read
  back through `file_read_into` with a 1 MiB buffer (content pattern split
  across writes; `expected_result: 0`).
- `std.net.socket/positive/large_zero_copy_recv`: loopback TCP send of
  262144 bytes in 32 KiB chunks (each chunk sent before its receive loop, so
  the single-threaded loopback does not block on the socket buffer); loop
  `net_recv_bytes` into a 1 MiB buffer; assert total and sampled content.
- `std.net.tls/positive/large_zero_copy_recv`: same 262144-byte/32 KiB-chunk
  pattern over the TLS loopback (`tls_loopback` with the checked-in test
  certificate/anchors), verifying `tls_recv_bytes` on TLS handles.
- `std.net.dns/negative/resolve_addr_buffer_too_small`: `dns_resolve_addr`
  into a too-small buffer returns `STD-E-NET-10` and leaves the buffer
  untouched (direct path, no host buffer).
- Existing `std.fs.dir/positive/dir_lifecycle` (entry name direct),
  `std.net.dns/positive/address_formatting` (direct address format),
  `std.net.socket/positive/recv_bytes_loopback` (direct TCP/UDP),
  `std.net.tls/positive/verify_by_default_handshake` and
  `std.proto.{http,websocket}/positive/*` / `std.http.server/positive/*`
  receive fixtures are re-run as direct-path evidence.

### 8.3 Zero-copy runner (`tests/zero-copy/run_zero_copy_suite.py`)

1. Builds `themis-build` release if needed and runs the host-runtime zero-copy
   tests.
2. Builds the stdlib harness and runs the selected large/zero-copy fixtures
   with `THEMIS_RT_STATS=1`, reusing the stdlib runner's spec-index and
   descriptor machinery (or invoking it as a subprocess for the selected
   fixture paths). For each fixture it parses the harness JSON `stderr` for
   the `themis-rt-stats:` line and asserts `host_buf_allocations == 0`,
   `buf_copy_calls == 0`, `buf_copy_bytes == 0`, `direct_read_calls >= 1`
   and `direct_read_bytes >= expected_payload_bytes`, in addition to the
   fixture's pass result.
3. Provides a fallback check: a fixture that uses the old `*_bytes` path (or
   a direct host-runtime call) shows nonzero `host_buf_allocations` and
   `buf_copy_bytes`, proving the instrumentation discriminates.
4. Optionally inspects the generated `.s` sidecar for the fixture to confirm
   the direct symbol is called; the runtime stats are the primary proof.
5. Writes deterministic `tests/zero-copy/RESULTS.json` and `RESULTS.md`
   (revision, environment, per-case counters, pass/fail; no timestamps).

### 8.4 Regression gates

- `python3 tests/stdlib/run_stdlib_suite.py` must remain `complete` with all
  existing fixtures passing (363 before the new large-read fixtures; the
  final count is reported after implementation).
- `cargo test -p themis-host-runtime`, `cargo test -p themis-llvm`
  (host-bindings tests) and `cargo test -p themis-llvm --test ...` host-binding
  validation tests must pass.
- The stdlib runner's ABI parsing, FEATURE-MAP check and `RESULTS` must be
  regenerated when the ABI symbol set changes; `tests/post-v1` pins that
  count and the artifact version (see section 9).

## 9. Open decisions and risks

1. **ABI bump 0.6.0 and pin updates (AUTHORIZED by lead).** Adding the four
   published symbols plus the runtime-resource task's `_themis_rt_alloc_checked`
   changes the ABI section 3.4 row count from 61 to 69 and
   `BINDINGS_ABI_ARTIFACT_VERSION` to 0.6.0. The lead authorized the additive
   bump and will update the release-doc, post-v1 and ABI-count pins at
   freeze. Exact pins known at design time:
   - `compiler/crates/llvm/src/host_bindings.rs`: **landed in `0af9bf9`** —
     `BINDINGS_ABI_ARTIFACT_VERSION` is `0.6.0` and `HOST_SYMBOLS` has 69
     published entries (the three output-sink, `_themis_rt_alloc_checked` and
     four direct-into names are all present in the whitelist). The zero-copy
     rebase adds only read bindings and does not edit `HOST_SYMBOLS`.
   - `std/host-bindings.json`: header already `0.6.0` (landed in `0af9bf9`);
     runtime-resource-dev adds the five `rt_alloc_raw` -> `themis_rt_alloc_checked`
     rebindings; this workstream adds the nine read binding entries.
   - `tests/stdlib/harness/tests/harness_integration.rs`: **landed in
     `0af9bf9`** — ABI count assertion 69 and the synthetic host-bindings
     manifest literal `0.6.0` both pass (24/24 integration tests).
   - `tests/post-v1/run_post_v1_suite.py`: `EXPECTED_ABI_SYMBOLS = 61` and the
     `**Version:** 0.5.0` / `abi_artifact_version == "0.5.0"` checks; owned by
     the lead at freeze.
   - `tests/post-v1/RESULTS.json`, `tests/post-v1/RESULTS.md`: recorded ABI
     0.5.0 / 61-symbol evidence; re-recorded by the lead at freeze.
   - `tests/stdlib/RESULTS.json`, `tests/stdlib/RESULTS.md`: parsed ABI symbol
     count and stdlib artifact version (0.0.9 after the implementation suite
     run); regenerated by the stdlib suite.
   - `spec/abi/themis-abi-arm64.md` (0.6.0, 69 published rows; selfhost-dev owns the output-sink rows/count), `spec/stdlib/themis-stdlib.md`
     (0.0.9) and documentation-index/release docs that cite these versions;
     the release-doc pins are owned by the lead at freeze.
   The additive count is 61 + 4 direct-into + 1 `_themis_rt_alloc_checked` +
   3 output-sink = 69, all published; there are no private host symbols in the
   closed set. `spec/abi/themis-abi-arm64.md` 0.6.0 now carries the `_themis_rt_alloc_checked`
   row and the `-11` (`HOST-E-RESOURCE`) convention; the runtime-resource owner
   should confirm the row text when their implementation lands.
2. **File-only scope alternative.** Reusing `_themis_rt_fs_read` gives file
   zero-copy with no new symbol and no ABI bump. It does not cover socket,
   TLS or DNS; the design includes them as the owner requested.
3. **Capacity bound.** This design uses 1 MiB (1048576) for network/file
   direct reads; DNS and directory names accept any positive capacity (the
   formatted address is at most 45 bytes and a too-small buffer is refused
   without a partial write). The owner may want a larger network/file bound;
   it is a module precheck and ABI row constant, not a layout change.
4. **`text_alloc` primitive.** The doubling construction is sufficient for
   tests and small programs but allocates O(n) intermediate text. A core
   `text_alloc(n, allocator)` primitive would make buffer setup O(1); it
   touches typeck/TIR/tir-lower/LLVM/VM (owned by the compiler cards) and is
   deferred as a reopening. No zero-copy claim depends on it.
5. **Text immutability/aliasing.** Direct-into initializes caller `Text`
   memory; V1 cannot statically require a fresh/unaliased buffer. The design
   states the caller obligation and keeps the old copy path as fallback; a
   mutable/linear buffer type is deferred. Reviewer sign-off is requested on
   this boundary.
6. **Write-scope coordination.** `llvm/src/host_bindings.rs` and
   `std/host-bindings.json` are in flight for selfhost-dev's output sink;
   implementation waits for its commit and GO. The four published symbols
   must be added to `HOST_SYMBOLS` without disturbing the three
   bootstrap-private symbols.
7. **Existing stdlib TIR documents and LOAD-01.** The eight modified modules
   (`std.fs.file`, `std.fs.dir`, `std.net.socket`, `std.net.tls`, `std.net.dns`,
   `std.proto.http`, `std.proto.websocket`, `std.http.server`) gain one or two
   exported `rt_*_into_raw` host-binding intrinsics in their export tables;
   their `reloadable/load_01/expected.json` export lists are regenerated from
   the built object metadata (precedent: WP-29 regenerated LOAD-01 lists when
   adding exported raw intrinsics). No existing public operation is renamed or
   removed, and no existing fixture expectation changes beyond the regenerated
   LOAD-01 export lists. The tracked LOAD-05 TIR pairs are independent
   verifier fixtures over frozen documents; they are not regenerated by this
   change (the verifier change-class check does not read the live module), and
   the fixture IDs/results stay unchanged.
8. **Host stats line.** `THEMIS_RT_STATS=1` adds a stderr line only when set;
   it is not part of the ABI and existing stderr checks ignore non
   `themis-runtime-check:` lines. If a reviewer objects to any
   environment-triggered output in the host runtime, the counters can remain
   Rust-only and the fixture proof can use a small in-process Rust driver
   instead.
9. **Non-macOS** direct paths return the existing refusal ordinals; zero-copy
   is claimed only for the V1 macOS arm64 profile.

## 10. Implementation sequence after GO

1. Host runtime: add direct-into C wrappers and macOS implementations, the
   counters and the optional stats line; add `tests/zero_copy.rs`.
2. Host bindings: add the four symbols and binding entries after the
   selfhost-dev commit; update `themis-llvm` binding tests.
3. Stdlib: add private intrinsic bindings and rewrite the eight receive/read
   helpers; keep public signatures and fallback symbols/comments accurate.
4. ABI/stdlib spec: add rows and common rules, update section 8/11/12/13
   read-back text and section 15 limits; record the artifact version change.
5. Fixtures and runner: add the large-read fixtures, `tests/zero-copy/README.md`,
   `run_zero_copy_suite.py`, and `RESULTS.*`; rerun the full stdlib suite and
   host-runtime tests.
6. Report the final fixture count, zero-copy counters, ABI count and any
   pin updates to the lead.
