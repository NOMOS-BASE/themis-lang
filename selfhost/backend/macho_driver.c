/* Bootstrap seed harness for the Themis Mach-O emitter prototype.
 *
 * The emitter (selfhost/backend/macho_emit.themis) computes the complete
 * signed Mach-O in Themis and returns it as Text; this harness only writes the
 * returned bytes to a path and performs no code generation, layout or signing.
 * The generated executable has no dependency on this harness, the host runtime,
 * stage0, LLVM or clang.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct text { const char *ptr; long len; };

extern struct text themis_selfhost_x2ebackend_x2emacho__emit_x5fprogram(long exit_code, const char *msg, long msglen, long heap);
extern struct text themis_selfhost_x2ebackend_x2emacho__emit_x5ftir_x5fprogram(const char *tir, long tir_len, long heap);

int main(int argc, char **argv) {
  if (argc < 2) {
    fprintf(stderr, "usage: %s <out.macho> [message] [exit-code]\n", argv[0]);
    return 2;
  }
  struct text out;
  if (argc >= 3 && strcmp(argv[1], "--tir") == 0) {
    const char *tir_path = argv[2];
    if (argc != 4) {
      fprintf(stderr, "usage: %s --tir <tir.json> <out.macho>\n", argv[0]);
      return 2;
    }
    FILE *tf = fopen(tir_path, "rb");
    if (!tf) {
      fprintf(stderr, "macho_driver: cannot read %s\n", tir_path);
      return 2;
    }
    fseek(tf, 0, SEEK_END);
    long tlen = ftell(tf);
    rewind(tf);
    char *tir = (char *)malloc((size_t)tlen + 1);
    if (!tir) { fclose(tf); return 2; }
    if ((long)fread(tir, 1, (size_t)tlen, tf) != tlen) { fclose(tf); free(tir); return 2; }
    fclose(tf);
    tir[tlen] = 0;
    out = themis_selfhost_x2ebackend_x2emacho__emit_x5ftir_x5fprogram(tir, tlen, 0);
    free(tir);
    argv[1] = argv[3];
  } else {
    const char *message = (argc > 2) ? argv[2] : "themis selfhost backend\n";
    long exit_code = (argc > 3) ? strtol(argv[3], NULL, 10) : 42;
    long msglen = (long)strlen(message);
    out = themis_selfhost_x2ebackend_x2emacho__emit_x5fprogram(exit_code, message, msglen, 0);
  }
  if (!out.ptr || out.len <= 0) {
    fprintf(stderr, "macho_driver: emitter returned no bytes\n");
    return 1;
  }
  FILE *f = fopen(argv[1], "wb");
  if (!f) {
    fprintf(stderr, "macho_driver: cannot write %s\n", argv[1]);
    return 1;
  }
  size_t wrote = fwrite(out.ptr, 1, (size_t)out.len, f);
  fclose(f);
  if (wrote != (size_t)out.len) {
    fprintf(stderr, "macho_driver: short write\n");
    return 1;
  }
  fprintf(stderr, "macho_driver: wrote %ld bytes to %s\n", out.len, argv[1]);
  return 0;
}
