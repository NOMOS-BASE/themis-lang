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

int main(int argc, char **argv) {
  if (argc < 2) {
    fprintf(stderr, "usage: %s <out.macho> [message] [exit-code]\n", argv[0]);
    return 2;
  }
  const char *message = (argc > 2) ? argv[2] : "themis selfhost backend\n";
  long exit_code = (argc > 3) ? strtol(argv[3], NULL, 10) : 42;
  long msglen = (long)strlen(message);
  struct text out = themis_selfhost_x2ebackend_x2emacho__emit_x5fprogram(exit_code, message, msglen, 0);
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
