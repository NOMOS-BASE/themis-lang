/* SPDX-License-Identifier: Apache-2.0
 *
 * C ABI benchmark linked directly against libthemis_host_runtime.a.
 * The Rust `runtime_bench` fixture measures the release rlib; this binary
 * measures the embedded/static archive itself, so opt-level/codegen-unit
 * changes to the production archive are visible in the runtime-perf before/
 * after baseline. It uses only public ABI 0.6.0 C symbols and metadata
 * entry_grants (no Rust ABI dependency).
 *
 * Subcommands: scheduler, alloc, fs, tls, tcp. Prints one compact JSON line.
 */
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef long i64;

extern i64 themis_rt_init(i64 meta_ptr, i64 meta_len);
extern i64 themis_rt_fini(i64 status);
extern i64 themis_rt_capability_grant(i64 sym_ptr, i64 sym_len, i64 boundary_ptr, i64 boundary_len);
extern i64 themis_rt_task_spawn(i64 scope, i64 fn_ptr, i64 env_ptr);
extern i64 themis_rt_task_join(i64 handle);
extern i64 themis_rt_alloc_checked(i64 allocator, i64 size, i64 align);
extern void themis_rt_free(i64 allocator, i64 ptr, i64 size, i64 align);
extern i64 themis_rt_fs_open(i64 cap, i64 path_ptr, i64 path_len, i64 flags);
extern i64 themis_rt_fs_seek(i64 cap, i64 handle, i64 offset, i64 whence);
extern i64 themis_rt_fs_read(i64 cap, i64 handle, i64 buf_ptr, i64 buf_len);
extern i64 themis_rt_fs_read_bytes(i64 cap, i64 handle, i64 heap, i64 max_len);
extern i64 themis_rt_fs_close(i64 cap, i64 handle);
extern i64 themis_rt_buf_len(i64 handle);
extern i64 themis_rt_buf_release(i64 handle);
extern i64 themis_rt_net_bind(i64 cap, i64 host_ptr, i64 host_len, i64 port, i64 transport);
extern i64 themis_rt_net_listen(i64 cap, i64 handle, i64 backlog, i64 timeout_ms, i64 cancel_scope);
extern i64 themis_rt_net_accept(i64 cap, i64 listener, i64 timeout_ms, i64 cancel_scope);
extern i64 themis_rt_net_connect(i64 cap, i64 host_ptr, i64 host_len, i64 port, i64 timeout_ms, i64 cancel_scope);
extern i64 themis_rt_net_send(i64 cap, i64 handle, i64 data_ptr, i64 data_len, i64 timeout_ms, i64 cancel_scope);
extern i64 themis_rt_net_recv_into(i64 cap, i64 handle, i64 buf_ptr, i64 buf_len, i64 timeout_ms, i64 cancel_scope);
extern i64 themis_rt_net_close(i64 cap, i64 handle);
extern i64 themis_rt_tls_loopback(i64 cap, i64 cert_ptr, i64 cert_len, i64 key_ptr, i64 key_len,
                                i64 name_ptr, i64 name_len, i64 anchors_ptr, i64 anchors_len,
                                i64 verify_mode, i64 opt_in, i64 entropy_source,
                                i64 timeout_ms, i64 cancel_scope);

static const char *META =
    "{\"entry_grants\":["
    "{\"capability_symbol_id\":\"fs\",\"boundary\":\"main\",\"class\":\"filesystem\",\"audit\":false},"
    "{\"capability_symbol_id\":\"net\",\"boundary\":\"main\",\"class\":\"network\",\"audit\":false}"
    "]}";

static i64 ptr_of(const void *p) { return (i64)(uintptr_t)p; }
static i64 grant(const char *symbol) {
    const char *boundary = "main";
    return themis_rt_capability_grant(ptr_of(symbol), (i64)strlen(symbol), ptr_of(boundary), 4);
}

static long child_body(long env) {
    volatile long value = env + 1;
    (void)value;
    return 0;
}

static int cmd_scheduler(int argc, char **argv) {
    long tasks = argc > 2 ? atol(argv[2]) : 262144;
    long batch = 64;
    if (tasks % batch != 0) { fprintf(stderr, "tasks must be multiple of batch\n"); return 2; }
    long joined = 0, refused = 0, bad = 0;
    long batches = tasks / batch;
    for (long bi = 0; bi < batches; bi++) {
        long handles[64];
        long scope = 10000 + bi;
        for (long i = 0; i < batch; i++) {
            long h = themis_rt_task_spawn(scope, ptr_of((void *)&child_body), i);
            if (h > 0) handles[i] = h; else { refused++; handles[i] = 0; }
        }
        for (long i = 0; i < batch; i++) {
            if (handles[i] > 0) {
                if (themis_rt_task_join(handles[i]) == 0) joined++; else bad++;
            }
        }
    }
    printf("{\"workload\":\"archive_scheduler\",\"tasks\":%ld,\"joined\":%ld,\"refused\":%ld,\"bad_join\":%ld}\n",
           tasks, joined, refused, bad);
    return (joined == tasks && refused == 0 && bad == 0) ? 0 : 1;
}

static int cmd_alloc(int argc, char **argv) {
    const long block = 4 * 1024 * 1024;
    const int iterations = argc > 2 ? atoi(argv[2]) : 512;
    long total = 0;
    for (int i = 0; i < iterations; i++) {
        long p = themis_rt_alloc_checked(0, block, 8);
        if (p <= 0) { fprintf(stderr, "alloc_checked failed at %d: %ld\n", i, p); return 1; }
        themis_rt_free(0, p, block, 8);
        total += block;
    }
    printf("{\"workload\":\"archive_alloc\",\"ops\":%d,\"bytes\":%ld}\n", iterations * 2, total);
    return 0;
}

static int cmd_fs(int argc, char **argv) {
    if (argc < 6) { fprintf(stderr, "usage: archive_bench fs FILE ITERATIONS CHUNK MODE\n"); return 2; }
    const char *path = argv[2];
    int iterations = atoi(argv[3]);
    long chunk = atol(argv[4]);
    const char *mode = argv[5];
    i64 cap = grant("fs");
    if (cap <= 0) { fprintf(stderr, "fs grant failed\n"); return 1; }
    i64 handle = themis_rt_fs_open(cap, ptr_of(path), (i64)strlen(path), 1);
    if (handle <= 0) { fprintf(stderr, "fs_open failed: %ld\n", handle); return 1; }
    unsigned char *buf = (unsigned char *)malloc((size_t)chunk);
    long long bytes_read = 0;
    long eof_reads = 0;
    for (int it = 0; it < iterations; it++) {
        if (themis_rt_fs_seek(cap, handle, 0, 0) != 0) { fprintf(stderr, "seek failed\n"); return 1; }
        if (strcmp(mode, "direct") == 0) {
            for (;;) {
                i64 n = themis_rt_fs_read(cap, handle, ptr_of(buf), chunk);
                if (n < 0) { fprintf(stderr, "fs_read failed: %ld\n", n); return 1; }
                if (n == 0) { eof_reads++; break; }
                bytes_read += n;
            }
        } else if (strcmp(mode, "fallback") == 0) {
            for (;;) {
                i64 hb = themis_rt_fs_read_bytes(cap, handle, 0, chunk);
                if (hb <= 0) { fprintf(stderr, "fs_read_bytes failed: %ld\n", hb); return 1; }
                i64 len = themis_rt_buf_len(hb);
                if (themis_rt_buf_release(hb) != 0) { fprintf(stderr, "buf_release failed\n"); return 1; }
                if (len < 0) { fprintf(stderr, "buf_len failed\n"); return 1; }
                if (len == 0) { eof_reads++; break; }
                bytes_read += len;
            }
        } else { fprintf(stderr, "bad mode\n"); return 2; }
    }
    free(buf);
    i64 closed = themis_rt_fs_close(cap, handle);
    printf("{\"workload\":\"archive_fs_%s\",\"iterations\":%d,\"chunk_size\":%ld,\"bytes_read\":%lld,\"eof_reads\":%ld,\"closed\":%ld}\n",
           mode, iterations, chunk, bytes_read, eof_reads, closed);
    return closed == 0 ? 0 : 1;
}

static unsigned char *read_file(const char *path, long *len) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long size = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *buf = (unsigned char *)malloc((size_t)size);
    if (!buf) { fclose(f); return NULL; }
    if (fread(buf, 1, (size_t)size, f) != (size_t)size) { free(buf); fclose(f); return NULL; }
    fclose(f);
    *len = size;
    return buf;
}

static int cmd_tls(int argc, char **argv) {
    if (argc < 5) { fprintf(stderr, "usage: archive_bench tls CERT KEY CA ITERATIONS\n"); return 2; }
    long cert_len = 0, key_len = 0, ca_len = 0;
    unsigned char *cert = read_file(argv[2], &cert_len);
    unsigned char *key = read_file(argv[3], &key_len);
    unsigned char *ca = read_file(argv[4], &ca_len);
    int iterations = argc > 5 ? atoi(argv[5]) : 512;
    if (!cert || !key || !ca) { fprintf(stderr, "cannot read certs\n"); return 1; }
    i64 cap = grant("net");
    if (cap <= 0) { fprintf(stderr, "net grant failed\n"); return 1; }
    long handshakes = 0;
    for (int i = 0; i < iterations; i++) {
        i64 packed = themis_rt_tls_loopback(cap, ptr_of(cert), cert_len, ptr_of(key), key_len,
                                            ptr_of("localhost"), 9, ptr_of(ca), ca_len,
                                            1, 0, 0, 4000, 0);
        if (packed <= 0) { fprintf(stderr, "tls_loopback failed: %ld\n", packed); return 1; }
        i64 server = packed >> 32;
        i64 client = packed & 0xffffffffLL;
        if (themis_rt_net_close(cap, server) != 0 || themis_rt_net_close(cap, client) != 0) {
            fprintf(stderr, "tls close failed\n"); return 1;
        }
        handshakes++;
    }
    free(cert); free(key); free(ca);
    printf("{\"workload\":\"archive_tls\",\"handshakes\":%ld}\n", handshakes);
    return handshakes == iterations ? 0 : 1;
}

struct tcp_receiver {
    i64 cap;
    i64 server;
    long total;
    long chunk;
    long received;
    int failed;
};

static void *tcp_recv(void *arg) {
    struct tcp_receiver *r = (struct tcp_receiver *)arg;
    unsigned char *buf = (unsigned char *)malloc((size_t)r->chunk);
    if (!buf) { r->failed = 1; return NULL; }
    while (r->received < r->total) {
        long want = r->chunk;
        if (want > r->total - r->received) want = r->total - r->received;
        i64 n = themis_rt_net_recv_into(r->cap, r->server, ptr_of(buf), want, 5000, 0);
        if (n <= 0) { r->failed = 1; break; }
        r->received += n;
    }
    free(buf);
    return NULL;
}

static int cmd_tcp(int argc, char **argv) {
    long total = argc > 2 ? atol(argv[2]) : 1024L * 1024L * 1024L;
    long chunk = argc > 3 ? atol(argv[3]) : 65536;
    i64 cap = grant("net");
    if (cap <= 0) { fprintf(stderr, "net grant failed\n"); return 1; }
    const char *host = "127.0.0.1";
    i64 bind = themis_rt_net_bind(cap, ptr_of(host), 9, 0, 1);
    if (bind <= 0) { fprintf(stderr, "net_bind failed: %ld\n", bind); return 1; }
    long port = bind >> 32;
    i64 listener = bind & 0xffffffffLL;
    if (themis_rt_net_listen(cap, listener, 8, 2000, 0) != 0) { fprintf(stderr, "listen failed\n"); return 1; }
    i64 client = themis_rt_net_connect(cap, ptr_of(host), 9, port, 2000, 0);
    if (client <= 0) { fprintf(stderr, "connect failed: %ld\n", client); return 1; }
    i64 server = themis_rt_net_accept(cap, listener, 2000, 0);
    if (server <= 0) { fprintf(stderr, "accept failed: %ld\n", server); return 1; }
    struct tcp_receiver recv = {cap, server, total, chunk, 0, 0};
    pthread_t thread;
    if (pthread_create(&thread, NULL, tcp_recv, &recv) != 0) { fprintf(stderr, "pthread failed\n"); return 1; }
    unsigned char *payload = (unsigned char *)malloc((size_t)chunk);
    memset(payload, 'p', (size_t)chunk);
    long sent = 0;
    while (sent < total) {
        long want = chunk;
        if (want > total - sent) want = total - sent;
        i64 n = themis_rt_net_send(cap, client, ptr_of(payload), want, 5000, 0);
        if (n <= 0) { fprintf(stderr, "net_send failed: %ld\n", n); free(payload); return 1; }
        sent += n;
    }
    pthread_join(thread, NULL);
    free(payload);
    int close_ok = 1;
    if (themis_rt_net_close(cap, server) != 0) close_ok = 0;
    if (themis_rt_net_close(cap, client) != 0) close_ok = 0;
    if (themis_rt_net_close(cap, listener) != 0) close_ok = 0;
    printf("{\"workload\":\"archive_tcp\",\"bytes_sent\":%ld,\"bytes_received\":%ld,\"chunk_size\":%ld,\"closed\":%d}\n",
           sent, recv.received, chunk, close_ok);
    return (sent == total && recv.received == total && !recv.failed && close_ok) ? 0 : 1;
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: archive_bench <scheduler|alloc|fs|tls|tcp> ...\n"); return 2; }
    if (themis_rt_init(ptr_of(META), (i64)strlen(META)) != 0) { fprintf(stderr, "themis_rt_init failed\n"); return 1; }
    int status = 2;
    if (strcmp(argv[1], "scheduler") == 0) status = cmd_scheduler(argc, argv);
    else if (strcmp(argv[1], "alloc") == 0) status = cmd_alloc(argc, argv);
    else if (strcmp(argv[1], "fs") == 0) status = cmd_fs(argc, argv);
    else if (strcmp(argv[1], "tls") == 0) status = cmd_tls(argc, argv);
    else if (strcmp(argv[1], "tcp") == 0) status = cmd_tcp(argc, argv);
    else fprintf(stderr, "unknown subcommand\n");
    themis_rt_fini(0);
    return status;
}
