/*
 * selfhost/launcher.c -- bootstrap I/O shim for the Themis-authored compiler.
 *
 * Themis SB-0.1 programs have no argv or stdout. The self-host compiler is a
 * Themis library module that exports:
 *     compile_program(source: Text, allocator heap: Allocator,
 *                     out_rel: Int, out_decl: Int, out_func: Int,
 *                     out_checks: Int) -> Text
 * Text is the ABI fat value {ptr, len} (ABI profile 0.2.1 section 2.1), passed
 * in two integer registers and returned in two integer registers.
 *
 * The compiler streams canonical-order TIR sections to four file-backed
 * buffered output sinks owned by the host runtime
 * (themis_rt_output_open_path/append/close): head+conversion_relations,
 * declarations+export_table, functions+module fields, and
 * runtime_checks+tail. This launcher only performs file path and error I/O: it
 * opens four temporary section files before the call, passes their opaque
 * handles to the compiler, closes/flushes them afterwards, concatenates the
 * four streams in canonical order into a final temporary file and renames it
 * over the output path on success. On a compiler diagnostic or any I/O failure
 * it discards the temporary files and leaves the previous output untouched. It
 * performs no parsing, lexing, type checking or code generation; the Themis
 * compiler does all of that.
 *
 * Hard guards: memory defaults to 3072 MiB and wall time to 600 seconds.
 * THEMIS_SELFHOST_MEMORY_LIMIT_MB (0 disables) and THEMIS_SELFHOST_TIMEOUT_SEC
 * (0 disables) override them. On platforms where finite RLIMIT_AS is supported
 * (Linux) it is set; on macOS RLIMIT_AS/RLIMIT_RSS return EINVAL, so a
 * watchdog thread samples RUSAGE_SELF peak RSS every 20 ms and exits with a
 * clear diagnostic (status 125) when the limit is exceeded. The wall guard is
 * SIGALRM (status 124). THEMIS_SELFHOST_REPORT=1 prints peak RSS and elapsed
 * seconds to stderr after compilation.
 */
#define _DARWIN_C_SOURCE 1
#define _POSIX_C_SOURCE 200809L

#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>
#include <unistd.h>

struct text { const char *ptr; long len; };

extern struct text themis_selfhost_x2ecompiler__compile_x5fprogram(const char *src, long len, long heap, long out_rel, long out_decl, long out_func, long out_checks);
extern struct text themis_selfhost_x2ecompiler__check_x5fprogram(const char *src, long len, long heap);

/* Host-runtime bootstrap output sink (ABI selfhost.compiler bindings). */
extern long themis_rt_output_open_path(const char *path, long len);
extern int themis_rt_output_close(long handle);

#define SELFHOST_DEFAULT_MEMORY_LIMIT_MB 3072L
#define SELFHOST_DEFAULT_TIMEOUT_SEC 600L
#define SELFHOST_OUTPUT_BUFFER_BYTES (64 * 1024)

static void timeout_handler(int sig) {
  (void)sig;
  static const char msg[] = "selfhost-launcher: TIMEOUT: compiler exceeded the wall-clock limit\n";
  ssize_t ignored = write(2, msg, sizeof(msg) - 1);
  (void)ignored;
  _exit(124);
}

static void install_timeout_guard(void) {
  long sec = SELFHOST_DEFAULT_TIMEOUT_SEC;
  const char *env = getenv("THEMIS_SELFHOST_TIMEOUT_SEC");
  if (env && *env) {
    char *end = NULL;
    long v = strtol(env, &end, 10);
    if (end && *end == '\0' && v >= 0) sec = v;
  }
  if (sec <= 0) return;
  struct sigaction sa;
  memset(&sa, 0, sizeof(sa));
  sa.sa_handler = timeout_handler;
  sigemptyset(&sa.sa_mask);
  sa.sa_flags = 0;
  if (sigaction(SIGALRM, &sa, NULL) == 0) alarm((unsigned int)sec);
}

static long long current_peak_rss_bytes(void) {
  struct rusage ru;
  if (getrusage(RUSAGE_SELF, &ru) != 0) return 0;
#if defined(__APPLE__)
  return (long long)ru.ru_maxrss; /* bytes on macOS */
#else
  return (long long)ru.ru_maxrss * 1024LL; /* KiB on Linux */
#endif
}

static void *memory_watchdog(void *arg) {
  unsigned long long limit = (unsigned long long)(uintptr_t)arg;
  for (;;) {
    long long rss = current_peak_rss_bytes();
    if (rss > 0 && (unsigned long long)rss > limit) {
      char buf[256];
      int n = snprintf(buf, sizeof(buf),
                       "selfhost-launcher: MEMORY LIMIT EXCEEDED: peak RSS %lld bytes exceeds limit %llu bytes\n",
                       rss, limit);
      if (n > 0) {
        ssize_t ignored = write(2, buf, (size_t)n);
        (void)ignored;
      }
      _exit(125);
    }
    struct timespec ts;
    ts.tv_sec = 0;
    ts.tv_nsec = 20L * 1000L * 1000L;
    nanosleep(&ts, NULL);
  }
  return NULL;
}

static void install_memory_guard(void) {
  long mb = SELFHOST_DEFAULT_MEMORY_LIMIT_MB;
  const char *env = getenv("THEMIS_SELFHOST_MEMORY_LIMIT_MB");
  if (env && *env) {
    char *end = NULL;
    long v = strtol(env, &end, 10);
    if (end && *end == '\0' && v >= 0) mb = v;
  }
  if (mb <= 0) return;
  unsigned long long limit = (unsigned long long)mb * 1024ULL * 1024ULL;
#if !defined(__APPLE__)
  struct rlimit lim;
  lim.rlim_cur = (rlim_t)limit;
  lim.rlim_max = lim.rlim_cur;
  if (setrlimit(RLIMIT_AS, &lim) != 0) {
    fprintf(stderr, "selfhost-launcher: warning: cannot set RLIMIT_AS to %ld MiB: %s; using RSS watchdog\n", mb, strerror(errno));
  }
#endif
  /* macOS rejects finite RLIMIT_AS/RLIMIT_RSS with EINVAL. The watchdog is
   * the portable hard guard; it uses peak RSS so a transient spike is caught
   * even if it subsides between samples. */
  pthread_t watchdog;
  pthread_attr_t attr;
  if (pthread_attr_init(&attr) == 0) {
    pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    if (pthread_create(&watchdog, &attr, memory_watchdog, (void *)(uintptr_t)limit) != 0) {
      fprintf(stderr, "selfhost-launcher: warning: cannot start memory watchdog\n");
    }
    pthread_attr_destroy(&attr);
  }
}

static unsigned char *read_file(const char *path, long *len_out) {
  FILE *f = fopen(path, "rb");
  if (!f) return NULL;
  if (fseek(f, 0, SEEK_END) != 0) { fclose(f); return NULL; }
  long n = ftell(f);
  if (n < 0) { fclose(f); return NULL; }
  rewind(f);
  unsigned char *buf = (unsigned char *)malloc((size_t)n + 1);
  if (!buf) { fclose(f); return NULL; }
  size_t got = fread(buf, 1, (size_t)n, f);
  fclose(f);
  if ((long)got != n) { free(buf); return NULL; }
  buf[n] = 0;
  *len_out = n;
  return buf;
}

static char *make_temp_path(const char *output_path, const char *tag) {
  size_t n = strlen(output_path) + strlen(tag) + 16;
  char *path = (char *)malloc(n);
  if (!path) return NULL;
  snprintf(path, n, "%s.selfhost-%s.XXXXXX", output_path, tag);
  int fd = mkstemp(path);
  if (fd < 0) { free(path); return NULL; }
  close(fd);
  return path;
}

static int copy_file_to(FILE *dst, const char *src_path) {
  FILE *src = fopen(src_path, "rb");
  if (!src) return 0;
  char buf[SELFHOST_OUTPUT_BUFFER_BYTES];
  size_t got;
  while ((got = fread(buf, 1, sizeof(buf), src)) > 0) {
    if (fwrite(buf, 1, got, dst) != got) { fclose(src); return 0; }
  }
  int ok = ferror(src) == 0;
  fclose(src);
  return ok;
}

struct run_args {
  const unsigned char *src;
  long len;
  int check_mode;
  long out_rel;
  long out_decl;
  long out_func;
  long out_checks;
  struct text out;
};

static void *run_compile(void *arg) {
  struct run_args *r = (struct run_args *)arg;
  if (r->check_mode) {
    r->out = themis_selfhost_x2ecompiler__check_x5fprogram((const char *)r->src, r->len, 0);
  } else {
    r->out = themis_selfhost_x2ecompiler__compile_x5fprogram((const char *)r->src, r->len, 0, r->out_rel, r->out_decl, r->out_func, r->out_checks);
  }
  return NULL;
}

static double elapsed_since(const struct timespec *start) {
  struct timespec now;
  clock_gettime(CLOCK_MONOTONIC, &now);
  return (double)(now.tv_sec - start->tv_sec) + (double)(now.tv_nsec - start->tv_nsec) / 1e9;
}

static void maybe_report(const struct timespec *start) {
  const char *env = getenv("THEMIS_SELFHOST_REPORT");
  if (!env || !*env || strcmp(env, "0") == 0) return;
  long long rss = current_peak_rss_bytes();
  fprintf(stderr, "selfhost-launcher: peak_rss_bytes=%lld elapsed_seconds=%.3f\n", rss, elapsed_since(start));
}

int main(int argc, char **argv) {
  int check_mode = 0;
  const char *source_path = NULL;
  const char *output_path = NULL;
  if (argc == 4 && strcmp(argv[1], "--json") == 0 && strcmp(argv[2], "--check") == 0) {
    check_mode = 1;
    source_path = argv[3];
  } else if (argc == 3) {
    source_path = argv[1];
    output_path = argv[2];
  } else {
    fprintf(stderr, "usage: %s <source.themis> <out.tir.json>\n       %s --json --check <source.themis>\n", argv[0], argv[0]);
    return 2;
  }
  install_memory_guard();
  install_timeout_guard();

  struct timespec started;
  clock_gettime(CLOCK_MONOTONIC, &started);
  long len = 0;
  unsigned char *src = read_file(source_path, &len);
  if (!src) {
    fprintf(stderr, "selfhost-launcher: cannot read %s\n", source_path);
    return 2;
  }

  char *tmp_rel = NULL;
  char *tmp_decl = NULL;
  char *tmp_func = NULL;
  char *tmp_checks = NULL;
  long h_rel = 0;
  long h_decl = 0;
  long h_func = 0;
  long h_checks = 0;
  if (!check_mode) {
    tmp_rel = make_temp_path(output_path, "rel");
    tmp_decl = make_temp_path(output_path, "decl");
    tmp_func = make_temp_path(output_path, "func");
    tmp_checks = make_temp_path(output_path, "checks");
    if (!tmp_rel || !tmp_decl || !tmp_func || !tmp_checks) {
      fprintf(stderr, "selfhost-launcher: cannot create temporary output files next to %s: %s\n", output_path, strerror(errno));
      goto io_error;
    }
    h_rel = themis_rt_output_open_path(tmp_rel, (long)strlen(tmp_rel));
    h_decl = themis_rt_output_open_path(tmp_decl, (long)strlen(tmp_decl));
    h_func = themis_rt_output_open_path(tmp_func, (long)strlen(tmp_func));
    h_checks = themis_rt_output_open_path(tmp_checks, (long)strlen(tmp_checks));
    if (h_rel <= 0 || h_decl <= 0 || h_func <= 0 || h_checks <= 0) {
      fprintf(stderr, "selfhost-launcher: cannot open temporary output sinks next to %s\n", output_path);
      goto io_error;
    }
  }

  /* The recursive-descent compiler uses a large native stack on the full
   * self-source; run it on a worker thread with a 64 MiB stack so the
   * host process does not exhaust the main-thread stack. This is stack
   * safety only; heap-bounded streaming output is handled by the sinks. */
  struct run_args args;
  args.src = src;
  args.len = len;
  args.check_mode = check_mode;
  args.out_rel = h_rel;
  args.out_decl = h_decl;
  args.out_func = h_func;
  args.out_checks = h_checks;
  args.out.ptr = NULL;
  args.out.len = 0;
  pthread_t thr;
  pthread_attr_t attr;
  int ran_on_thread = 0;
  if (pthread_attr_init(&attr) == 0) {
    if (pthread_attr_setstacksize(&attr, (size_t)64 * 1024 * 1024) == 0 &&
        pthread_create(&thr, &attr, run_compile, &args) == 0) {
      ran_on_thread = 1;
      pthread_join(thr, NULL);
    }
    pthread_attr_destroy(&attr);
  }
  if (!ran_on_thread) {
    run_compile(&args);
  }
  struct text out = args.out;

  if (check_mode) {
    if (out.len > 0) fwrite(out.ptr, 1, (size_t)out.len, stdout);
    fputc('\n', stdout);
    int ok = (out.len >= 10 && strstr(out.ptr, "\"ok\":true") != NULL) ? 0 : 1;
    maybe_report(&started);
    free(src);
    return ok;
  }

  int close_rel = themis_rt_output_close(h_rel);
  int close_decl = themis_rt_output_close(h_decl);
  int close_func = themis_rt_output_close(h_func);
  int close_checks = themis_rt_output_close(h_checks);
  h_rel = 0;
  h_decl = 0;
  h_func = 0;
  h_checks = 0;
  int compile_error = (out.len >= 7 && strncmp(out.ptr, "ERROR: ", 7) == 0);
  if (compile_error) {
    fwrite(out.ptr, 1, (size_t)out.len, stderr);
    fputc('\n', stderr);
    goto io_error;
  }
  if (close_rel != 0 || close_decl != 0 || close_func != 0 || close_checks != 0) {
    fprintf(stderr, "selfhost-launcher: cannot flush temporary output files next to %s\n", output_path);
    goto io_error;
  }

  char *tmp_final = make_temp_path(output_path, "out");
  if (!tmp_final) {
    fprintf(stderr, "selfhost-launcher: cannot create final temporary output next to %s: %s\n", output_path, strerror(errno));
    goto io_error;
  }
  FILE *dst = fopen(tmp_final, "wb");
  if (!dst) {
    fprintf(stderr, "selfhost-launcher: cannot open final temporary output %s: %s\n", tmp_final, strerror(errno));
    unlink(tmp_final);
    free(tmp_final);
    goto io_error;
  }
  int copied = copy_file_to(dst, tmp_rel) && copy_file_to(dst, tmp_decl) && copy_file_to(dst, tmp_func) && copy_file_to(dst, tmp_checks);
  if (fflush(dst) != 0) copied = 0;
  if (fclose(dst) != 0) copied = 0;
  if (!copied) {
    fprintf(stderr, "selfhost-launcher: cannot assemble output for %s\n", output_path);
    unlink(tmp_final);
    free(tmp_final);
    goto io_error;
  }
  if (rename(tmp_final, output_path) != 0) {
    fprintf(stderr, "selfhost-launcher: cannot rename %s to %s: %s\n", tmp_final, output_path, strerror(errno));
    unlink(tmp_final);
    free(tmp_final);
    goto io_error;
  }
  free(tmp_final);
  unlink(tmp_rel);
  unlink(tmp_decl);
  unlink(tmp_func);
  unlink(tmp_checks);
  free(tmp_rel);
  free(tmp_decl);
  free(tmp_func);
  free(tmp_checks);
  maybe_report(&started);
  free(src);
  return 0;

io_error:
  if (h_rel > 0) themis_rt_output_close(h_rel);
  if (h_decl > 0) themis_rt_output_close(h_decl);
  if (h_func > 0) themis_rt_output_close(h_func);
  if (h_checks > 0) themis_rt_output_close(h_checks);
  if (tmp_rel) { unlink(tmp_rel); free(tmp_rel); }
  if (tmp_decl) { unlink(tmp_decl); free(tmp_decl); }
  if (tmp_func) { unlink(tmp_func); free(tmp_func); }
  if (tmp_checks) { unlink(tmp_checks); free(tmp_checks); }
  maybe_report(&started);
  free(src);
  return 1;
}
