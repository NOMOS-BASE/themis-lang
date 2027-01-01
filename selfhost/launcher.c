/*
 * selfhost/launcher.c -- bootstrap I/O shim for the Themis-authored compiler.
 *
 * Themis SB-0.1 programs have no argv or stdout. The self-host compiler is a
 * Themis library module that exports:
 *     compile_program(source: Text, allocator heap: Allocator) -> Text
 * Text is the ABI fat value {ptr, len} (ABI profile 0.2.1 section 2.1), passed
 * in two integer registers and returned in two integer registers.
 *
 * This launcher only performs file I/O around that call. It performs no
 * parsing, lexing, type checking or code generation; the Themis compiler does
 * all of that. On success it writes the returned Text to the output path. On
 * a compiler diagnostic the returned Text starts with "ERROR: " and is
 * printed to stderr with exit status 1.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>

struct text { const char *ptr; long len; };

extern struct text themis_selfhost_x2ecompiler__compile_x5fprogram(const char *src, long len, long heap);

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

struct run_args {
  const unsigned char *src;
  long len;
  struct text out;
};

static void *run_compile(void *arg) {
  struct run_args *r = (struct run_args *)arg;
  r->out = themis_selfhost_x2ecompiler__compile_x5fprogram((const char *)r->src, r->len, 0);
  return NULL;
}

int main(int argc, char **argv) {
  if (argc != 3) {
    fprintf(stderr, "usage: %s <source.themis> <out.tir.json>\n", argv[0]);
    return 2;
  }
  long len = 0;
  unsigned char *src = read_file(argv[1], &len);
  if (!src) {
    fprintf(stderr, "selfhost-launcher: cannot read %s\n", argv[1]);
    return 2;
  }
  /* The recursive-descent compiler uses a large native stack on the full
   * self-source; run it on a worker thread with a 64 MiB stack so the
   * host process does not exhaust the main-thread stack. */
  struct run_args args;
  args.src = src;
  args.len = len;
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
  if (out.len >= 7 && strncmp(out.ptr, "ERROR: ", 7) == 0) {
    fwrite(out.ptr, 1, (size_t)out.len, stderr);
    fputc('\n', stderr);
    free(src);
    return 1;
  }
  FILE *f = fopen(argv[2], "wb");
  if (!f) {
    fprintf(stderr, "selfhost-launcher: cannot write %s\n", argv[2]);
    free(src);
    return 2;
  }
  if (out.len > 0) fwrite(out.ptr, 1, (size_t)out.len, f);
  fclose(f);
  free(src);
  return 0;
}
