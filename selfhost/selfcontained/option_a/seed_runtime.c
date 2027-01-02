/* SPDX-License-Identifier: Apache-2.0
 * Option A seed runtime (C0' only): closed-ABI host symbols for argv and fs
 * I/O with correct Darwin error handling. Linked with libSystem for the
 * stage0/clang seed executable C0' ONLY; C1/C2/C3 targets emitted by the
 * Option A codegen use their own syscall-only runtime helpers. Not a target.
 */
#include <stdint.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>

/* driver_entry.s defines _drv_state: [0] = argc, [8] = argv (64-bit each). */
extern int64_t drv_state[2];

int64_t themis_rt_process_arg_count(int64_t x) {
  (void)x;
  return drv_state[0];
}

int64_t themis_rt_process_args(int64_t i, const char *buf, int64_t cap) {
  int64_t argc = drv_state[0];
  if (i < 0 || i >= argc || buf == 0 || cap <= 0) return 0;
  char **argv = (char **)(intptr_t)drv_state[1];
  const char *s = argv[i];
  int64_t n = 0;
  while (s[n] != 0 && n < cap) {
    *(char *)((intptr_t)buf + n) = s[n];
    n++;
  }
  return n;
}

int64_t themis_rt_fs_read(const char *path, int64_t plen, char *buf, int64_t cap) {
  if (path == 0 || buf == 0 || plen < 0 || cap <= 0) return -1;
  char p[4096];
  if (plen >= (int64_t)sizeof(p)) return -1;
  memcpy(p, path, (size_t)plen);
  p[plen] = 0;
  int fd = open(p, O_RDONLY);
  if (fd < 0) return -1;
  int64_t total = 0;
  while (total < cap) {
    ssize_t r = read(fd, (char *)((intptr_t)buf + total), (size_t)(cap - total));
    if (r < 0) { close(fd); return -1; }
    if (r == 0) break;
    total += r;
  }
  char extra;
  ssize_t probe = read(fd, &extra, 1);
  close(fd);
  if (probe > 0) return -1; /* fail closed: input does not fit the buffer */
  return total;
}

int64_t themis_rt_fs_write(const char *path, int64_t plen, const char *data, int64_t dlen) {
  if (path == 0 || plen < 0 || data == 0 || dlen < 0) return -1;
  char p[4096];
  if (plen >= (int64_t)sizeof(p)) return -1;
  memcpy(p, path, (size_t)plen);
  p[plen] = 0;
  int fd = open(p, O_WRONLY | O_CREAT | O_TRUNC, 0644);
  if (fd < 0) return -1;
  int64_t total = 0;
  while (total < dlen) {
    ssize_t w = write(fd, (const char *)((intptr_t)data + total), (size_t)(dlen - total));
    if (w <= 0) { close(fd); return -1; }
    total += w;
  }
  close(fd);
  return total;
}
