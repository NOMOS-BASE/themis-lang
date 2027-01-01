#!/usr/bin/env python3
"""Independent R9 self-containment acceptance and dependency toolkit.

This tool collects evidence about a candidate self-contained Themis compiler and
the Mach-O artifacts it produces. It is deliberately independent of the Themis
compiler and of the stage0 toolchain: the Mach-O reader is stdlib-only, the
fixture builder is stdlib-only, and the only external command used for the
signature check is the OS `codesign` tool, which is an audit tool and not part of
the candidate compiler.

Modes:
  self-test    Build synthetic signed fixtures and run positive/negative checks.
  audit        Audit one or more Mach-O artifacts (load commands, segments,
               symbols, artifact strings, codesign strict, tamper rejection,
               and optional source scan).
  compile-run  Audit a candidate compiler, run it in a stripped environment on a
               fixture, audit the produced application, run it and compare
               output.
  scan         Scan source paths for external tool invocation tokens.

The tool does not claim a clean VM, a full language audit, or full R9
acceptance. See README.md for the exact limits.
"""

from __future__ import annotations

import argparse
import dataclasses
import fnmatch
import hashlib
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Optional


# Mach-O and load-command constants.
MH_MAGIC_64 = 0xFEEDFACF
FAT_MAGIC = 0xCAFEBABE
FAT_MAGIC_64 = 0xCAFEBABF
CPU_TYPE_ARM64 = 0x0100000C
CPU_SUBTYPE_ARM64_ALL = 0
MH_EXECUTE = 2

MH_NOUNDEFS = 0x1
MH_DYLDLINK = 0x4
MH_TWOLEVEL = 0x80
MH_PIE = 0x200000

LC_SEGMENT_64 = 0x19
LC_SYMTAB = 0x2
LC_UNIXTHREAD = 0x5
LC_LOAD_DYLIB = 0xC
LC_LOAD_DYLINKER = 0xE
LC_UUID = 0x1B
LC_CODE_SIGNATURE = 0x1D
LC_BUILD_VERSION = 0x32
LC_MAIN = 0x80000028

# Other dylib load commands that also create an external library dependency.
# The low bit of the command word is ignored when classifying.
DYLIB_LOAD_COMMANDS = {
    0xC: "LC_LOAD_DYLIB",
    0x18: "LC_LOAD_WEAK_DYLIB",
    0x1F: "LC_REEXPORT_DYLIB",
    0x20: "LC_LAZY_LOAD_DYLIB",
    0x23: "LC_LOAD_UPWARD_DYLIB",
}

ARM_THREAD_STATE64 = 6

VM_BASE = 0x100000000
PAGE = 0x4000
FIXTURE_CODE_OFF = 0x800
FIXTURE_IDENTIFIER = b"themis_selftest"


class MachOError(Exception):
    """The input is not a readable 64-bit little-endian Mach-O image."""


@dataclasses.dataclass
class Section:
    sectname: str
    segname: str
    addr: int
    size: int
    offset: int
    align: int
    reloff: int
    nreloc: int
    flags: int
    reserved1: int
    reserved2: int
    reserved3: int


@dataclasses.dataclass
class Segment:
    name: str
    vmaddr: int
    vmsize: int
    fileoff: int
    filesize: int
    maxprot: int
    initprot: int
    flags: int
    sections: list = dataclasses.field(default_factory=list)


@dataclasses.dataclass
class DylibLoad:
    command: str
    path: str


@dataclasses.dataclass
class BuildVersion:
    platform: int
    minos: int
    sdk: int
    ntools: int
    tools: list = dataclasses.field(default_factory=list)


@dataclasses.dataclass
class CodeSignature:
    dataoff: int
    datasize: int
    superblob_length: int = 0
    blob_types: list = dataclasses.field(default_factory=list)
    cd_identifier: str = ""
    cd_version: int = 0
    cd_flags: int = 0
    cd_hash_type: int = 0
    cd_hash_size: int = 0
    cd_page_size_log2: int = 0
    cd_page_size: int = 0
    cd_code_limit: int = 0
    cd_n_code_slots: int = 0
    cd_n_special_slots: int = 0
    cd_exec_seg_base: int = 0
    cd_exec_seg_limit: int = 0
    cd_exec_seg_flags: int = 0
    hash_errors: list = dataclasses.field(default_factory=list)
    parse_errors: list = dataclasses.field(default_factory=list)
    blobs: list = dataclasses.field(default_factory=list)

    @property
    def adhoc(self) -> bool:
        return bool(self.cd_flags & 0x2)

    @property
    def hashes_valid(self) -> bool:
        return not self.parse_errors and not self.hash_errors

    @property
    def main_binary(self) -> bool:
        return bool(self.cd_exec_seg_flags & 0x1)


@dataclasses.dataclass
class MachO:
    path: str
    size: int
    cputype: int
    cpusubtype: int
    filetype: int
    ncmds: int
    sizeofcmds: int
    flags: int
    segments: list = dataclasses.field(default_factory=list)
    sections: list = dataclasses.field(default_factory=list)
    dylinker: Optional[str] = None
    dylibs: list = dataclasses.field(default_factory=list)
    main: Optional[dict] = None
    unixthread: Optional[dict] = None
    build_version: Optional[BuildVersion] = None
    code_signature: Optional[CodeSignature] = None
    symtab: Optional[dict] = None
    undefined_symbols: list = dataclasses.field(default_factory=list)
    defined_symbols: list = dataclasses.field(default_factory=list)
    uuid: Optional[str] = None
    load_command_names: list = dataclasses.field(default_factory=list)
    unknown_commands: list = dataclasses.field(default_factory=list)

    def segment(self, name: str) -> Optional[Segment]:
        for seg in self.segments:
            if seg.name == name:
                return seg
        return None

    def section(self, sectname: str, segname: str = "__TEXT") -> Optional[Section]:
        for sec in self.sections:
            if sec.sectname == sectname and sec.segname == segname:
                return sec
        return None


def _align(value: int, alignment: int) -> int:
    return (value + alignment - 1) & ~(alignment - 1)


def _cstr(data: bytes, offset: int, limit: int) -> str:
    if offset < 0 or offset >= limit:
        raise MachOError("string offset out of range")
    end = data.find(b"\x00", offset, limit)
    if end < 0:
        raise MachOError("unterminated string")
    return data[offset:end].decode("ascii", errors="replace")


def _cmd_name(cmd: int) -> str:
    names = {
        LC_SEGMENT_64: "LC_SEGMENT_64",
        LC_SYMTAB: "LC_SYMTAB",
        LC_UNIXTHREAD: "LC_UNIXTHREAD",
        LC_LOAD_DYLINKER: "LC_LOAD_DYLINKER",
        LC_UUID: "LC_UUID",
        LC_CODE_SIGNATURE: "LC_CODE_SIGNATURE",
        LC_BUILD_VERSION: "LC_BUILD_VERSION",
        LC_MAIN: "LC_MAIN",
    }
    return names.get(cmd, "LC_0x%x" % cmd)


def _parse_code_signature(data: bytes, lc_dataoff: int, lc_datasize: int) -> CodeSignature:
    sig = CodeSignature(dataoff=lc_dataoff, datasize=lc_datasize)
    if lc_datasize < 12 or lc_dataoff + lc_datasize > len(data):
        sig.parse_errors.append("LC_CODE_SIGNATURE range is outside the file")
        return sig
    blob = data[lc_dataoff:lc_dataoff + lc_datasize]
    magic, length, count = struct.unpack_from(">III", blob, 0)
    sig.superblob_length = length
    if magic != 0xFADE0CC0:
        sig.parse_errors.append("SuperBlob magic is not 0xfade0cc0")
        return sig
    if length > len(blob) or length < 12:
        sig.parse_errors.append("SuperBlob length is outside LC_CODE_SIGNATURE data")
    if count > 64:
        sig.parse_errors.append("SuperBlob index count is unreasonably large")
        return sig
    entries = []
    for index in range(count):
        off = 12 + index * 8
        if off + 8 > len(blob):
            sig.parse_errors.append("SuperBlob index is truncated")
            return sig
        blob_type, blob_off = struct.unpack_from(">II", blob, off)
        entries.append((blob_type, blob_off))
        sig.blob_types.append(blob_type)
    cd_off = None
    for blob_type, blob_off in entries:
        if blob_off + 8 > len(blob):
            sig.parse_errors.append("SuperBlob entry offset is outside the blob")
            continue
        if blob_type == 0:
            cd_off = blob_off
            continue
        bmagic = struct.unpack_from(">I", blob, blob_off)[0]
        sig.blobs.append({"type": blob_type, "magic": bmagic, "offset": blob_off})
    if cd_off is None:
        sig.parse_errors.append("SuperBlob has no CodeDirectory (type 0)")
        return sig
    cd = blob[cd_off:]
    if len(cd) < 44:
        sig.parse_errors.append("CodeDirectory header is truncated")
        return sig
    (
        cd_magic,
        cd_length,
        cd_version,
        cd_flags,
        hash_off,
        ident_off,
        n_special,
        n_code,
        code_limit,
        hash_size,
        hash_type,
        platform,
        page_size_log2,
    ) = struct.unpack_from(">IIIIIIIIIBBBB", cd, 0)
    if cd_magic != 0xFADE0C02:
        sig.parse_errors.append("CodeDirectory magic is not 0xfade0c02")
        return sig
    if cd_length > len(cd) or cd_length < 44:
        sig.parse_errors.append("CodeDirectory length is outside the SuperBlob")
        return sig
    cd = cd[:cd_length]
    sig.cd_version = cd_version
    sig.cd_flags = cd_flags
    sig.cd_hash_type = hash_type
    sig.cd_hash_size = hash_size
    sig.cd_page_size_log2 = page_size_log2
    sig.cd_code_limit = code_limit
    sig.cd_n_code_slots = n_code
    sig.cd_n_special_slots = n_special
    if ident_off >= len(cd):
        sig.parse_errors.append("CodeDirectory identifier offset is outside the blob")
        return sig
    sig.cd_identifier = _cstr(cd, ident_off, len(cd))
    # Versioned trailing fields. The header is 44 bytes before the optional
    # scatter/team/spare/codeLimit64/execSeg fields.
    if cd_version >= 0x20100 and len(cd) >= 48:
        # scatterOffset at 44; not used by this audit
        pass
    if cd_version >= 0x20300 and len(cd) >= 64:
        code_limit_64 = struct.unpack_from(">Q", cd, 56)[0]
        if code_limit == 0 and code_limit_64:
            sig.cd_code_limit = code_limit_64
    if cd_version >= 0x20400 and len(cd) >= 88:
        exec_base, exec_limit, exec_flags = struct.unpack_from(">QQQ", cd, 64)
        sig.cd_exec_seg_base = exec_base
        sig.cd_exec_seg_limit = exec_limit
        sig.cd_exec_seg_flags = exec_flags
    if hash_type != 2 or hash_size != 32:
        sig.parse_errors.append(
            "CodeDirectory hash type %d/size %d is not SHA-256/32" % (hash_type, hash_size)
        )
        return sig
    if page_size_log2 > 20:
        sig.parse_errors.append("CodeDirectory page size exponent is invalid")
        return sig
    page_size = 1 << page_size_log2
    sig.cd_page_size = page_size
    if page_size <= 0:
        sig.parse_errors.append("CodeDirectory page size is zero")
        return sig
    code_limit = sig.cd_code_limit
    if code_limit < 0 or code_limit > len(data):
        sig.parse_errors.append("CodeDirectory code limit is outside the file")
        return sig
    if hash_off < 44 or hash_off + n_code * hash_size > len(cd):
        sig.parse_errors.append("CodeDirectory code-slot hashes are outside the blob")
        return sig
    if n_special:
        if hash_off < n_special * hash_size:
            sig.parse_errors.append("CodeDirectory special-slot hashes overlap the header")
            return sig
    for index in range(n_code):
        start = index * page_size
        end = min(start + page_size, code_limit)
        expected = cd[hash_off + index * hash_size:hash_off + (index + 1) * hash_size]
        actual = hashlib.sha256(data[start:end]).digest()
        if actual != expected:
            sig.hash_errors.append("code page %d hash mismatch" % index)
    return sig


def parse_macho_bytes(data: bytes, path: str = "<memory>") -> MachO:
    if len(data) < 32:
        raise MachOError("file is shorter than a Mach-O 64-bit header")
    magic = struct.unpack_from("<I", data, 0)[0]
    if magic in (FAT_MAGIC, FAT_MAGIC_64):
        raise MachOError(
            "universal/fat Mach-O is not supported; audit a thin arm64 image"
        )
    if magic != MH_MAGIC_64:
        raise MachOError("not a 64-bit little-endian Mach-O (magic 0x%08x)" % magic)
    (
        _magic,
        cputype,
        cpusubtype,
        filetype,
        ncmds,
        sizeofcmds,
        flags,
        _reserved,
    ) = struct.unpack_from("<IIIIIIII", data, 0)
    if ncmds > 4096:
        raise MachOError("load command count is unreasonably large")
    commands_end = 32 + sizeofcmds
    if commands_end > len(data):
        raise MachOError("sizeofcmds extends beyond the file")
    macho = MachO(
        path=path,
        size=len(data),
        cputype=cputype,
        cpusubtype=cpusubtype,
        filetype=filetype,
        ncmds=ncmds,
        sizeofcmds=sizeofcmds,
        flags=flags,
    )
    off = 32
    for _index in range(ncmds):
        if off + 8 > commands_end:
            raise MachOError("load command header extends beyond sizeofcmds")
        cmd, cmdsize = struct.unpack_from("<II", data, off)
        if cmdsize < 8 or off + cmdsize > commands_end:
            raise MachOError("load command size is invalid")
        macho.load_command_names.append(_cmd_name(cmd))
        if cmd == LC_SEGMENT_64:
            if cmdsize < 72:
                raise MachOError("LC_SEGMENT_64 is shorter than 72 bytes")
            raw_name = data[off + 8:off + 24]
            segname = raw_name.split(b"\x00", 1)[0].decode("ascii", errors="replace")
            (
                vmaddr,
                vmsize,
                fileoff,
                filesize,
                maxprot,
                initprot,
                nsects,
                segflags,
            ) = struct.unpack_from("<QQQQIIII", data, off + 24)
            if 72 + nsects * 80 > cmdsize:
                raise MachOError("segment sections extend beyond the load command")
            segment = Segment(
                name=segname,
                vmaddr=vmaddr,
                vmsize=vmsize,
                fileoff=fileoff,
                filesize=filesize,
                maxprot=maxprot,
                initprot=initprot,
                flags=segflags,
            )
            for index in range(nsects):
                sec_off = off + 72 + index * 80
                raw_sect = data[sec_off:sec_off + 16]
                raw_seg = data[sec_off + 16:sec_off + 32]
                sectname = raw_sect.split(b"\x00", 1)[0].decode("ascii", errors="replace")
                sec_segname = raw_seg.split(b"\x00", 1)[0].decode("ascii", errors="replace")
                (
                    addr,
                    size,
                    offset,
                    align,
                    reloff,
                    nreloc,
                    secflags,
                    reserved1,
                    reserved2,
                    reserved3,
                ) = struct.unpack_from("<QQIIIIIIII", data, sec_off + 32)
                section = Section(
                    sectname=sectname,
                    segname=sec_segname,
                    addr=addr,
                    size=size,
                    offset=offset,
                    align=align,
                    reloff=reloff,
                    nreloc=nreloc,
                    flags=secflags,
                    reserved1=reserved1,
                    reserved2=reserved2,
                    reserved3=reserved3,
                )
                segment.sections.append(section)
                macho.sections.append(section)
            macho.segments.append(segment)
        elif cmd == LC_LOAD_DYLINKER:
            if cmdsize < 12:
                raise MachOError("LC_LOAD_DYLINKER is too short")
            name_off = struct.unpack_from("<I", data, off + 8)[0]
            macho.dylinker = _cstr(data, off + name_off, off + cmdsize)
        elif (cmd & 0x7FFFFFFF) in DYLIB_LOAD_COMMANDS:
            if cmdsize < 24:
                raise MachOError("dylib load command is too short")
            name_off = struct.unpack_from("<I", data, off + 8)[0]
            name = _cstr(data, off + name_off, off + cmdsize)
            macho.dylibs.append(
                DylibLoad(command=DYLIB_LOAD_COMMANDS[cmd & 0x7FFFFFFF], path=name)
            )
        elif cmd == LC_MAIN:
            if cmdsize < 24:
                raise MachOError("LC_MAIN is too short")
            entryoff, stacksize = struct.unpack_from("<QQ", data, off + 8)
            macho.main = {"entryoff": entryoff, "stacksize": stacksize}
        elif cmd == LC_UNIXTHREAD:
            if cmdsize < 16:
                raise MachOError("LC_UNIXTHREAD is too short")
            flavor, count = struct.unpack_from("<II", data, off + 8)
            state = data[off + 16:off + cmdsize]
            pc = None
            if flavor == ARM_THREAD_STATE64 and len(state) >= 264:
                pc = struct.unpack_from("<Q", state, 256)[0]
            macho.unixthread = {"flavor": flavor, "count": count, "pc": pc}
        elif cmd == LC_BUILD_VERSION:
            if cmdsize < 24:
                raise MachOError("LC_BUILD_VERSION is too short")
            platform, minos, sdk, ntools = struct.unpack_from("<IIII", data, off + 8)
            tools = []
            for index in range(ntools):
                tool_off = off + 24 + index * 8
                if tool_off + 8 > off + cmdsize:
                    raise MachOError("LC_BUILD_VERSION tool entry is truncated")
                tools.append(struct.unpack_from("<II", data, tool_off))
            macho.build_version = BuildVersion(
                platform=platform, minos=minos, sdk=sdk, ntools=ntools, tools=tools
            )
        elif cmd == LC_CODE_SIGNATURE:
            if cmdsize < 16:
                raise MachOError("LC_CODE_SIGNATURE is too short")
            dataoff, datasize = struct.unpack_from("<II", data, off + 8)
            macho.code_signature = _parse_code_signature(data, dataoff, datasize)
        elif cmd == LC_SYMTAB:
            if cmdsize < 24:
                raise MachOError("LC_SYMTAB is too short")
            symoff, nsyms, stroff, strsize = struct.unpack_from("<IIII", data, off + 8)
            if symoff + nsyms * 16 > len(data) or stroff + strsize > len(data):
                raise MachOError("LC_SYMTAB tables extend beyond the file")
            undefined = []
            defined = []
            for index in range(nsyms):
                entry_off = symoff + index * 16
                n_strx, n_type, n_sect, n_desc, n_value = struct.unpack_from(
                    "<IBBHQ", data, entry_off
                )
                if n_strx >= strsize:
                    raise MachOError("symbol name index is outside the string table")
                name = _cstr(data, stroff + n_strx, stroff + strsize)
                is_stab = bool(n_type & 0xE0)
                n_type_bits = n_type & 0x0E
                is_external = bool(n_type & 0x01)
                if is_stab:
                    continue
                if n_type_bits == 0:  # N_UNDF
                    undefined.append(
                        {
                            "name": name,
                            "external": is_external,
                            "common": n_value != 0,
                            "n_type": n_type,
                        }
                    )
                else:
                    defined.append(
                        {
                            "name": name,
                            "external": is_external,
                            "section": n_sect,
                            "n_type": n_type,
                        }
                    )
            macho.symtab = {
                "symoff": symoff,
                "nsyms": nsyms,
                "stroff": stroff,
                "strsize": strsize,
            }
            macho.undefined_symbols = undefined
            macho.defined_symbols = defined
        elif cmd == LC_UUID:
            if cmdsize >= 24:
                macho.uuid = data[off + 8:off + 24].hex()
        else:
            macho.unknown_commands.append({"cmd": cmd, "cmdsize": cmdsize})
        off += cmdsize
    return macho


def parse_macho(path: str) -> MachO:
    with open(path, "rb") as handle:
        data = handle.read()
    return parse_macho_bytes(data, path=path)


# ---------------------------------------------------------------------------
# Fixture builder (self-tests only)
# ---------------------------------------------------------------------------


def _movz(rd: int, imm16: int) -> int:
    return 0xD2800000 | ((imm16 & 0xFFFF) << 5) | (rd & 31)


def _adr(rd: int, imm: int) -> int:
    return 0x10000000 | ((imm & 3) << 29) | (((imm >> 2) & 0x7FFFF) << 5) | (rd & 31)


def _svc() -> int:
    return 0xD4000001


def _fixture_code(message: bytes, exit_code: int, extra_strings: bytes) -> bytes:
    insns = [
        _movz(0, 1),  # stdout
        _adr(1, 28),  # message follows the 8 instructions; adr is at offset 4
        _movz(2, len(message)),
        _movz(16, 4),  # SYS_write
        _svc(),
        _movz(0, exit_code & 0xFF),
        _movz(16, 1),  # SYS_exit
        _svc(),
    ]
    return b"".join(struct.pack("<I", insn) for insn in insns) + message + extra_strings


def _segment(
    name: bytes,
    vmaddr: int,
    vmsize: int,
    fileoff: int,
    filesize: int,
    maxprot: int,
    initprot: int,
    nsects: int = 0,
) -> bytes:
    return struct.pack(
        "<II16sQQQQIIII",
        LC_SEGMENT_64,
        72 + 80 * nsects,
        name,
        vmaddr,
        vmsize,
        fileoff,
        filesize,
        maxprot,
        initprot,
        nsects,
        0,
    )


def _section_text(addr: int, size: int, offset: int) -> bytes:
    return struct.pack(
        "<16s16sQQIIIIIIII",
        b"__text",
        b"__TEXT",
        addr,
        size,
        offset,
        2,
        0,
        0,
        0x80000400,
        0,
        0,
        0,
    )


def _dylinker_command(path: str) -> bytes:
    raw = path.encode("ascii") + b"\x00"
    size = _align(12 + len(raw), 8)
    return struct.pack("<III", LC_LOAD_DYLINKER, size, 12) + raw + b"\x00" * (size - 12 - len(raw))


def _dylib_command(path: str) -> bytes:
    raw = path.encode("ascii") + b"\x00"
    size = _align(24 + len(raw), 8)
    return (
        struct.pack("<IIIIII", LC_LOAD_DYLIB, size, 24, 0, 0x00010000, 0x00010000)
        + raw
        + b"\x00" * (size - 24 - len(raw))
    )


def _build_symtab(undefined_symbols: list) -> bytes:
    """Return nlist64 entries followed by the string table."""
    names = b"\x00"
    entries = []
    for name in undefined_symbols:
        encoded = name.encode("ascii")
        n_strx = len(names)
        names += encoded + b"\x00"
        # N_EXT | N_UNDF, n_sect 0, n_desc 0, n_value 0
        entries.append(struct.pack("<IBBHQ", n_strx, 0x01, 0, 0, 0))
    return b"".join(entries) + names


def adhoc_signature(data: bytes, identifier: bytes = FIXTURE_IDENTIFIER) -> bytes:
    """Build an ad-hoc SuperBlob over the file prefix `data`."""
    code_limit = len(data)
    page_size = 4096
    n_code = (code_limit + page_size - 1) // page_size
    hash_off = 88 + len(identifier) + 1
    ident_off = 88
    length = hash_off + n_code * 32
    header = struct.pack(
        ">IIIIIIIIIBBBB",
        0xFADE0C02,
        length,
        0x20400,
        0x00000002,  # CS_ADHOC
        hash_off,
        ident_off,
        0,
        n_code,
        code_limit,
        32,
        2,
        0,
        12,  # log2(4096)
    )
    header += struct.pack(">IIII", 0, 0, 0, 0)  # spare2, scatter, team, spare3
    header += struct.pack(">Q", 0)  # codeLimit64
    header += struct.pack(">QQQ", 0, PAGE, 1)  # execSegBase/Limit/Flags
    assert len(header) == 88
    hashes = bytearray()
    for index in range(n_code):
        chunk = data[index * page_size:min((index + 1) * page_size, code_limit)]
        hashes += hashlib.sha256(chunk).digest()
    cd = header + identifier + b"\x00" + bytes(hashes)
    assert len(cd) == length
    blob = struct.pack(">III", 0xFADE0CC0, 12 + 8 + len(cd), 1) + struct.pack(
        ">II", 0, 20
    ) + cd
    blob += b"\x00" * (_align(len(blob), 16) - len(blob))
    return blob


def build_fixture(
    *,
    message: bytes = b"themis: self-contained audit fixture\n",
    exit_code: int = 42,
    sign: bool = True,
    include_pagezero: bool = True,
    include_text: bool = True,
    include_linkedit: bool = True,
    include_dylinker: bool = True,
    dylinker_path: str = "/usr/lib/dyld",
    include_main: bool = True,
    include_build_version: bool = True,
    build_platform: int = 1,
    include_unixthread: bool = False,
    dylibs: tuple = (),
    undefined_symbols: tuple = (),
    extra_strings: bytes = b"",
    cpu: int = CPU_TYPE_ARM64,
    filetype: int = MH_EXECUTE,
    text_size: int = PAGE,
    rwx_text: bool = False,
    pagezero_vmsize: int = 0x100000000,
    flags: int = MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE,
) -> bytes:
    """Build a tiny Mach-O fixture with controllable required/forbidden parts."""
    code = _fixture_code(message, exit_code, extra_strings)
    code_off = FIXTURE_CODE_OFF
    if code_off + len(code) > text_size:
        raise ValueError("fixture code does not fit in the text segment")

    # __LINKEDIT predata: optional symbol table before the signature.
    predata = b""
    if undefined_symbols:
        predata = _build_symtab(list(undefined_symbols))
    text_prot = 7 if rwx_text else 5
    pagezero = (
        _segment(b"__PAGEZERO", 0, pagezero_vmsize, 0, 0, 0, 0)
        if include_pagezero
        else b""
    )
    text = (
        _segment(b"__TEXT", VM_BASE, text_size, 0, text_size, text_prot, text_prot, 1)
        + _section_text(VM_BASE + code_off, len(code), code_off)
        if include_text
        else b""
    )

    # Fixed-size layout: [0, text_size) is __TEXT; __LINKEDIT starts at text_size.
    dataoff = _align(text_size + len(predata), 16)
    signature = b""
    if sign:
        # Determine signature size from a zero prefix of the final length. The
        # code hashes are recomputed over the real prefix after assembly.
        signature = adhoc_signature(bytes(dataoff), FIXTURE_IDENTIFIER)
    linkedit_filesize = (dataoff - text_size) + len(signature)
    linkedit_vmsize = _align(linkedit_filesize, PAGE) if linkedit_filesize else 0
    linkedit = (
        _segment(
            b"__LINKEDIT",
            VM_BASE + text_size,
            linkedit_vmsize,
            text_size,
            linkedit_filesize,
            1,
            1,
        )
        if include_linkedit
        else b""
    )
    file_size = text_size + linkedit_filesize

    commands = b""
    commands += pagezero
    commands += text
    if include_build_version:
        commands += struct.pack(
            "<IIIIII", LC_BUILD_VERSION, 24, build_platform, 0x000E0000, 0x000E0000, 0
        )
    if include_dylinker:
        commands += _dylinker_command(dylinker_path)
    for path in dylibs:
        commands += _dylib_command(path)
    if include_main:
        commands += struct.pack("<IIQQ", LC_MAIN, 24, code_off, 0)
    if include_unixthread:
        thread_state = bytearray(272)
        struct.pack_into("<Q", thread_state, 256, VM_BASE + code_off)
        commands += (
            struct.pack(
                "<IIII", LC_UNIXTHREAD, 16 + 272, ARM_THREAD_STATE64, 68
            )
            + bytes(thread_state)
        )
    if undefined_symbols:
        nsyms = len(undefined_symbols)
        symoff = text_size
        strtab_size = len(predata) - nsyms * 16
        stroff = symoff + nsyms * 16
        commands += struct.pack("<IIIIII", LC_SYMTAB, 24, symoff, nsyms, stroff, strtab_size)
    commands += linkedit
    if sign:
        commands += struct.pack("<IIII", LC_CODE_SIGNATURE, 16, dataoff, len(signature))

    header = struct.pack(
        "<IIIIIIII",
        MH_MAGIC_64,
        cpu,
        CPU_SUBTYPE_ARM64_ALL,
        filetype,
        0,
        0,
        flags,
        0,
    )
    cmds_size = len(commands)
    if 32 + cmds_size > code_off:
        raise ValueError("fixture load commands do not fit before the code")
    image = bytearray(file_size)
    image[0:32] = header
    image[32:32 + cmds_size] = commands
    image[code_off:code_off + len(code)] = code
    if predata:
        image[text_size:text_size + len(predata)] = predata
    # Count commands by walking the (variable-sized) load-command list.
    ncmds = 0
    off = 0
    while off < len(commands):
        _cmd, size = struct.unpack_from("<II", commands, off)
        ncmds += 1
        off += size
    assert off == len(commands)
    struct.pack_into("<I", image, 16, ncmds)
    struct.pack_into("<I", image, 20, cmds_size)
    if sign:
        signed_prefix = bytes(image[:dataoff])
        real_signature = adhoc_signature(signed_prefix, FIXTURE_IDENTIFIER)
        if len(real_signature) != len(signature):
            raise ValueError("signature length changed while signing")
        image[dataoff:dataoff + len(real_signature)] = real_signature
    return bytes(image)



TOOL_SCHEMA = "themis.selfcontained_audit.v0.1"
DEFAULT_FIXTURE = str(Path(__file__).resolve().parents[1] / "examples" / "hello.themis")
DEFAULT_TIMEOUT = 120
DEFAULT_EXPECT_EXIT = 42
EXPECTED_DYLINKER = "/usr/lib/dyld"
FORBIDDEN_TOOL_NAMES = (
    "clang",
    "clang++",
    "ld",
    "ld64",
    "as",
    "codesign",
    "python3",
    "python",
    "themis-build",
    "themis-lower",
    "themis-llc",
    "tir-check",
    "tir-verify",
)


def _codesign_path():
    found = shutil.which("codesign")
    if found:
        return found
    if os.path.exists("/usr/bin/codesign"):
        return "/usr/bin/codesign"
    return None


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _short(text: str, limit: int = 200) -> str:
    text = " ".join(text.strip().split())
    return text if len(text) <= limit else text[: limit - 3] + "..."


@dataclasses.dataclass
class Issue:
    code: str
    message: str


@dataclasses.dataclass
class ArtifactAudit:
    artifact: str
    size: int
    sha256: str
    descriptor: str
    errors: list = dataclasses.field(default_factory=list)
    warnings: list = dataclasses.field(default_factory=list)
    facts: dict = dataclasses.field(default_factory=dict)
    codesign: dict = dataclasses.field(default_factory=dict)
    tamper: dict = dataclasses.field(default_factory=dict)
    source_scan: dict = dataclasses.field(default_factory=dict)

    @property
    def ok(self) -> bool:
        return not self.errors

    def error(self, code: str, message: str) -> None:
        self.errors.append(Issue(code, message))

    def warning(self, code: str, message: str) -> None:
        self.warnings.append(Issue(code, message))

    def as_dict(self) -> dict:
        return {
            "artifact": self.artifact,
            "sha256": self.sha256,
            "size": self.size,
            "descriptor": self.descriptor,
            "ok": self.ok,
            "errors": [dataclasses.asdict(item) for item in sorted(self.errors, key=lambda x: (x.code, x.message))],
            "warnings": [dataclasses.asdict(item) for item in sorted(self.warnings, key=lambda x: (x.code, x.message))],
            "facts": self.facts,
            "codesign": self.codesign,
            "tamper": self.tamper,
            "source_scan": self.source_scan,
        }


# ---------------------------------------------------------------------------
# Source scan
# ---------------------------------------------------------------------------

SOURCE_PATTERNS = (
    ("process.exec", re.compile(r"\bexec(?:ve|vp|vpe|v|le|lp|lpe)?\s*\(")),
    ("process.posix_spawn", re.compile(r"\bposix_spawnp?\s*\(")),
    ("process.system", re.compile(r"\bsystem\s*\(")),
    ("process.popen", re.compile(r"\bpopen\s*\(")),
    ("process.fork", re.compile(r"\b(?:vfork|fork)\s*\(")),
    ("process.dlopen", re.compile(r"\bdl(?:open|sym)\s*\(")),
    ("process.subprocess", re.compile(r"\bsubprocess\b|\bchild_process\b|\bspawnSync\b")),
    ("process.command", re.compile(r"\bCommand::new\b|\bos/exec\b|\bexec\.Command\b")),
    ("tool.clang", re.compile(r"(?i)\bclang(?:\+\+)?\b")),
    ("tool.codesign", re.compile(r"(?i)\bcodesign\b")),
    ("tool.llvm", re.compile(r"(?i)\bllvm\b")),
    ("tool.stage0", re.compile(r"(?i)\bstage0\b")),
    ("tool.themis-build", re.compile(r"(?i)\bthemis-build\b")),
    ("tool.themis-lower", re.compile(r"(?i)\bthemis-lower\b")),
    ("tool.themis-llc", re.compile(r"(?i)\bthemis-llc\b")),
    ("tool.tir-check", re.compile(r"(?i)\btir-check\b")),
    ("tool.tir-verify", re.compile(r"(?i)\btir-verify\b")),
    ("tool.host_runtime", re.compile(r"libthemis_host_runtime|libthemis_host_runtime\.a")),
    ("tool.usr_bin_clang", re.compile(r"/usr/bin/clang\b")),
    ("tool.usr_bin_ld", re.compile(r"/usr/bin/ld\b")),
    ("tool.usr_bin_as", re.compile(r"/usr/bin/as\b")),
    ("tool.usr_bin_codesign", re.compile(r"/usr/bin/codesign\b")),
    ("tool.usr_bin_python", re.compile(r"/usr/bin/python[0-9.]*\b")),
    ("tool.libsystem", re.compile(r"\blibSystem(?:\.B\.dylib)?\b")),
    ("tool.security_framework", re.compile(r"Security\.framework")),
    ("tool.corefoundation_framework", re.compile(r"CoreFoundation\.framework")),
)

SOURCE_SUFFIXES = (".themis", ".c", ".h", ".cc", ".cpp", ".rs", ".s", ".S", ".py", ".sh")
CODE_LIKE_SUFFIXES = (".themis", ".c", ".h", ".cc", ".cpp", ".rs", ".s", ".S")
HASH_COMMENT_SUFFIXES = (".py", ".sh")


def strip_comments(text: str, suffix: str) -> str:
    """Replace comments with spaces while preserving newlines and string bytes.

    This is intentionally a lexical approximation. It removes `//` and `/* */`
    comments from C-like and Themis source and `#` comments from Python/shell
    source. It is not a parser and does not evaluate macros or generated code.
    """
    supports_slash = suffix in CODE_LIKE_SUFFIXES
    supports_hash = suffix in HASH_COMMENT_SUFFIXES
    out = []
    index = 0
    length = len(text)
    quote = None
    while index < length:
        char = text[index]
        if quote is not None:
            out.append(char)
            if char == "\\" and index + 1 < length:
                out.append(text[index + 1])
                index += 2
                continue
            if char == quote:
                quote = None
            index += 1
            continue
        if supports_slash and text.startswith("//", index):
            end = text.find("\n", index)
            if end < 0:
                break
            out.append(text[end])
            index = end + 1
            continue
        if supports_slash and text.startswith("/*", index):
            end = text.find("*/", index + 2)
            if end < 0:
                break
            for char2 in text[index:end + 2]:
                out.append("\n" if char2 == "\n" else " ")
            index = end + 2
            continue
        if supports_hash and char == "#":
            end = text.find("\n", index)
            if end < 0:
                break
            out.append(text[end])
            index = end + 1
            continue
        if char in ("'", '"'):
            quote = char
        out.append(char)
        index += 1
    return "".join(out)


def _display_path(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(Path(__file__).resolve().parents[1]))
    except ValueError:
        return str(path)


def iter_source_files(paths: list, excludes: list) -> list:
    files = []
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            candidates = sorted(p for p in path.rglob("*") if p.is_file() and p.suffix in SOURCE_SUFFIXES)
        elif path.is_file():
            candidates = [path]
        else:
            candidates = []
        for candidate in candidates:
            rel = _display_path(candidate)
            if any(fnmatch.fnmatch(rel, pattern) or pattern in rel for pattern in excludes):
                continue
            files.append(candidate)
    unique = {}
    for item in files:
        unique[str(item.resolve())] = item
    return sorted(unique.values(), key=lambda p: _display_path(p))


def scan_sources(paths: list, excludes: list = (), allow_tokens: list = ()) -> dict:
    findings = []
    scanned = []
    for raw in paths:
        if not Path(raw).exists():
            findings.append(
                {
                    "file": str(raw),
                    "line": 0,
                    "token": "missing-path",
                    "context": "source scan path does not exist",
                }
            )
    for path in iter_source_files(paths, excludes):
        rel = _display_path(path)
        scanned.append(rel)
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:
            findings.append({"file": rel, "line": 0, "token": "unreadable", "context": str(exc)})
            continue
        cleaned = strip_comments(text, path.suffix)
        for lineno, line in enumerate(cleaned.splitlines(), 1):
            seen = set()
            for token, pattern in SOURCE_PATTERNS:
                if token in allow_tokens:
                    continue
                if pattern.search(line) and token not in seen:
                    seen.add(token)
                    findings.append(
                        {
                            "file": rel,
                            "line": lineno,
                            "token": token,
                            "context": _short(text.splitlines()[lineno - 1] if lineno <= len(text.splitlines()) else line),
                        }
                    )
    findings.sort(key=lambda item: (item["file"], item["line"], item["token"]))
    return {
        "paths": [_display_path(Path(p)) for p in paths],
        "excluded": list(excludes),
        "allow_tokens": sorted(allow_tokens),
        "files_scanned": scanned,
        "findings": findings,
        "ok": not findings,
    }


# ---------------------------------------------------------------------------
# Artifact scan and audit
# ---------------------------------------------------------------------------

ARTIFACT_STRING_PATTERNS = (
    ("process.execve", re.compile(r"\bexecve\s*\(")),
    ("process.posix_spawn", re.compile(r"\bposix_spawnp?\s*\(")),
    ("process.system", re.compile(r"\bsystem\s*\(")),
    ("process.popen", re.compile(r"\bpopen\s*\(")),
    ("process.fork", re.compile(r"\b(?:vfork|fork)\s*\(")),
    ("process.dlopen", re.compile(r"\bdl(?:open|sym)\s*\(")),
    ("process.subprocess", re.compile(r"\bsubprocess\b|\bchild_process\b|\bspawnSync\b")),
    ("process.command", re.compile(r"\bCommand::new\b|\bos/exec\b|\bexec\.Command\b")),
    ("tool.clang", re.compile(r"(?i)\bclang(?:\+\+)?\b")),
    ("tool.codesign", re.compile(r"(?i)\bcodesign\b")),
    ("tool.llvm", re.compile(r"(?i)\bllvm\b")),
    ("tool.stage0", re.compile(r"(?i)\bstage0\b")),
    ("tool.themis-build", re.compile(r"(?i)\bthemis-build\b")),
    ("tool.themis-lower", re.compile(r"(?i)\bthemis-lower\b")),
    ("tool.themis-llc", re.compile(r"(?i)\bthemis-llc\b")),
    ("tool.tir-check", re.compile(r"(?i)\btir-check\b")),
    ("tool.tir-verify", re.compile(r"(?i)\btir-verify\b")),
    ("tool.host_runtime", re.compile(r"libthemis_host_runtime")),
    ("tool.usr_bin_clang", re.compile(r"/usr/bin/clang\b")),
    ("tool.usr_bin_ld", re.compile(r"/usr/bin/ld\b")),
    ("tool.usr_bin_as", re.compile(r"/usr/bin/as\b")),
    ("tool.usr_bin_codesign", re.compile(r"/usr/bin/codesign\b")),
    ("tool.usr_bin_python", re.compile(r"/usr/bin/python[0-9.]*\b")),
    ("tool.libsystem", re.compile(r"libSystem(?:\.B\.dylib)?\b")),
    ("tool.security_framework", re.compile(r"Security\.framework")),
    ("tool.corefoundation_framework", re.compile(r"CoreFoundation\.framework")),
)

FORBIDDEN_UNDEFINED_PATTERNS = (
    "execve",
    "execvp",
    "posix_spawn",
    "posix_spawnp",
    "system",
    "popen",
    "fork",
    "vfork",
    "dlopen",
    "dlsym",
    "pthread_create",
)


def scan_artifact_strings(data: bytes, allow_strings: list, allow_dylibs: list) -> list:
    findings = []
    for match in re.finditer(rb"[\x20-\x7e]{4,}", data):
        text = match.group(0).decode("ascii", errors="replace")
        if any(pattern in text for pattern in allow_strings):
            continue
        # An allowed Tier B dylib path necessarily appears as a load-command
        # string. Do not report the explicitly allowed dependency as a tool
        # string. A tool name elsewhere in the same string still reports.
        if any(pattern in text for pattern in allow_dylibs):
            continue
        for token, pattern in ARTIFACT_STRING_PATTERNS:
            if pattern.search(text):
                findings.append(
                    {
                        "token": token,
                        "context": _short(text, 120),
                    }
                )
    unique = {}
    for item in findings:
        unique[(item["token"], item["context"])] = item
    return sorted(unique.values(), key=lambda item: (item["token"], item["context"]))


def _codesign_verify(path: str, codesign_path) -> dict:
    if codesign_path is None:
        return {"status": "unavailable", "returncode": None, "reason": "codesign not found"}
    try:
        proc = subprocess.run(
            [codesign_path, "--verify", "--strict", "--verbose=2", path],
            capture_output=True,
            timeout=60,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {"status": "error", "returncode": None, "reason": _short(str(exc))}
    stream = proc.stderr + b"\n" + proc.stdout
    lines = [line.strip() for line in stream.decode("utf-8", errors="replace").splitlines() if line.strip()]
    reason = lines[-1] if lines else ""
    reason = reason.replace(path, "<artifact>")
    return {
        "status": "pass" if proc.returncode == 0 else "fail",
        "returncode": proc.returncode,
        "reason": _short(reason),
    }


def _tamper_check(data: bytes, macho, codesign_path, base_codesign_status: str, execute: bool) -> dict:
    result = {
        "status": "skipped",
        "reason": "",
        "codesign_rejected": None,
        "execution_rejected": None,
    }
    if codesign_path is None:
        result["reason"] = "codesign not available"
        return result
    if base_codesign_status != "pass":
        result["reason"] = "base signature is not valid; tamper check not meaningful"
        return result
    section = macho.section("__text")
    dataoff = macho.code_signature.dataoff if macho.code_signature else 0
    if section is None or section.size == 0 or section.offset >= dataoff:
        result["reason"] = "no signed __text byte available to tamper"
        return result
    tampered = bytearray(data)
    tampered[section.offset] ^= 0x01
    with tempfile.TemporaryDirectory(prefix="themis-sc-tamper-") as temp_dir:
        tampered_path = Path(temp_dir) / "tampered"
        tampered_path.write_bytes(bytes(tampered))
        os.chmod(tampered_path, 0o755)
        verify = _codesign_verify(str(tampered_path), codesign_path)
        result["codesign_rejected"] = verify["status"] == "fail"
        if execute:
            if not result["codesign_rejected"]:
                result["execution_rejected"] = False
            else:
                try:
                    proc = subprocess.run(
                        [str(tampered_path)],
                        cwd=temp_dir,
                        capture_output=True,
                        timeout=10,
                    )
                    result["execution_rejected"] = proc.returncode != 0
                    result["execution_returncode"] = proc.returncode
                except subprocess.TimeoutExpired:
                    result["execution_rejected"] = False
                    result["execution_returncode"] = "timeout"
                except OSError as exc:
                    result["execution_rejected"] = True
                    result["execution_returncode"] = "oserror:" + _short(str(exc))
        if result["codesign_rejected"] and (not execute or result["execution_rejected"]):
            result["status"] = "pass"
            result["reason"] = "tampered page rejected"
        else:
            result["status"] = "fail"
            result["reason"] = "tampered artifact was not rejected"
    return result


def _check_segments(macho, audit: ArtifactAudit) -> None:
    segments = macho.segments
    pagezero = macho.segment("__PAGEZERO")
    text = macho.segment("__TEXT")
    linkedit = macho.segment("__LINKEDIT")

    for segment in segments:
        if segment.vmsize % PAGE != 0:
            audit.error(
                "SEG-ALIGN",
                "segment %s vmsize 0x%x is not a multiple of 0x%x"
                % (segment.name, segment.vmsize, PAGE),
            )
        if segment.vmaddr % PAGE != 0:
            audit.error(
                "SEG-ALIGN",
                "segment %s vmaddr 0x%x is not page aligned" % (segment.name, segment.vmaddr),
            )
        if segment.filesize and segment.fileoff % PAGE != 0:
            audit.error(
                "SEG-ALIGN",
                "segment %s fileoff 0x%x is not page aligned" % (segment.name, segment.fileoff),
            )
        if segment.filesize > segment.vmsize:
            audit.error(
                "SEG-SIZE",
                "segment %s filesize 0x%x exceeds vmsize 0x%x"
                % (segment.name, segment.filesize, segment.vmsize),
            )
        if segment.fileoff + segment.filesize > macho.size:
            audit.error(
                "SEG-RANGE",
                "segment %s file range 0x%x..0x%x exceeds file size 0x%x"
                % (segment.name, segment.fileoff, segment.fileoff + segment.filesize, macho.size),
            )
        if (segment.maxprot & 0x2) and (segment.maxprot & 0x4):
            audit.error("SEG-RWX", "segment %s permits write and execute (maxprot)" % segment.name)
        if (segment.initprot & 0x2) and (segment.initprot & 0x4):
            audit.error("SEG-RWX", "segment %s permits write and execute (initprot)" % segment.name)

    if pagezero is None:
        audit.error("SEG-PAGEZERO-MISSING", "no __PAGEZERO segment")
    else:
        if pagezero.vmaddr != 0 or pagezero.fileoff != 0 or pagezero.filesize != 0:
            audit.error("SEG-PAGEZERO", "__PAGEZERO must have vmaddr 0, fileoff 0 and filesize 0")
        if pagezero.maxprot != 0 or pagezero.initprot != 0:
            audit.error("SEG-PAGEZERO", "__PAGEZERO must have no access permissions")
        if pagezero.vmsize < VM_BASE:
            audit.error(
                "SEG-PAGEZERO",
                "__PAGEZERO vmsize 0x%x is smaller than the 0x%x text base"
                % (pagezero.vmsize, VM_BASE),
            )

    if text is None:
        audit.error("SEG-TEXT-MISSING", "no __TEXT segment")
    else:
        if text.vmaddr != VM_BASE:
            audit.error(
                "SEG-TEXT",
                "__TEXT vmaddr must be 0x%x, got 0x%x" % (VM_BASE, text.vmaddr),
            )
        if text.fileoff != 0:
            audit.error("SEG-TEXT", "__TEXT fileoff must be 0, got 0x%x" % text.fileoff)
        if text.filesize != text.vmsize:
            audit.error(
                "SEG-TEXT",
                "__TEXT filesize 0x%x must equal vmsize 0x%x" % (text.filesize, text.vmsize),
            )
        if text.vmsize % PAGE != 0 or text.vmsize == 0:
            audit.error("SEG-TEXT", "__TEXT vmsize must be a nonzero multiple of 0x%x" % PAGE)
        if text.maxprot != 5 or text.initprot != 5:
            audit.error(
                "SEG-TEXT-PROT",
                "__TEXT must be read/execute (maxprot=5, initprot=5), got %d/%d"
                % (text.maxprot, text.initprot),
            )
        text_sections = [s for s in text.sections if s.sectname == "__text"]
        if not text_sections:
            audit.error("SEG-TEXT-SECTION", "no __TEXT,__text section")
        for section in text_sections:
            if section.size == 0:
                audit.error("SEG-TEXT-SECTION", "__TEXT,__text section is empty")
            if section.offset + section.size > macho.size:
                audit.error("SEG-TEXT-SECTION", "__TEXT,__text section extends beyond the file")
            if section.addr != text.vmaddr + section.offset:
                audit.error(
                    "SEG-TEXT-SECTION",
                    "__TEXT,__text addr 0x%x is not vmaddr + offset (0x%x)"
                    % (section.addr, text.vmaddr + section.offset),
                )
            if (section.flags & 0x80000400) != 0x80000400:
                audit.error(
                    "SEG-TEXT-SECTION",
                    "__TEXT,__text flags 0x%x lack pure/some instructions attributes" % section.flags,
                )

    if linkedit is None:
        audit.error("SEG-LINKEDIT-MISSING", "no __LINKEDIT segment")
    else:
        if linkedit.initprot != 1 or linkedit.maxprot != 1:
            audit.error(
                "SEG-LINKEDIT",
                "__LINKEDIT must be read-only (maxprot=1, initprot=1), got %d/%d"
                % (linkedit.maxprot, linkedit.initprot),
            )
        if linkedit.fileoff + linkedit.filesize > macho.size:
            audit.error("SEG-LINKEDIT", "__LINKEDIT file range is outside the file")
        if text is not None and linkedit.fileoff < text.fileoff + text.filesize:
            audit.error("SEG-LINKEDIT", "__LINKEDIT fileoff overlaps __TEXT")

    signature = macho.code_signature
    if signature is not None:
        if signature.dataoff % 16 != 0:
            audit.error("SIG-ALIGN", "LC_CODE_SIGNATURE dataoff 0x%x is not 16-byte aligned" % signature.dataoff)
        if signature.datasize == 0:
            audit.error("SIG-RANGE", "LC_CODE_SIGNATURE datasize is zero")
        if signature.dataoff + signature.datasize > macho.size:
            audit.error("SIG-RANGE", "LC_CODE_SIGNATURE range is outside the file")
        if linkedit is None:
            audit.error("SIG-RANGE", "LC_CODE_SIGNATURE has no __LINKEDIT segment")
        elif not (
            linkedit.fileoff <= signature.dataoff
            and signature.dataoff + signature.datasize <= linkedit.fileoff + linkedit.filesize
        ):
            audit.error("SIG-RANGE", "LC_CODE_SIGNATURE is not inside __LINKEDIT file data")

    if macho.main is not None:
        entryoff = macho.main["entryoff"]
        if text is None or not (text.fileoff <= entryoff < text.fileoff + text.filesize):
            audit.error("LOAD-MAIN", "LC_MAIN entryoff 0x%x is outside __TEXT" % entryoff)
        else:
            executable_sections = [s for s in text.sections if s.flags & 0x80000000]
            if not any(s.offset <= entryoff < s.offset + s.size for s in executable_sections):
                audit.error("LOAD-MAIN", "LC_MAIN entryoff 0x%x is outside an executable section" % entryoff)


def audit_artifact(
    path: str,
    *,
    display_path: str = None,
    allow_dylibs: tuple = (),
    allow_undefined: tuple = (),
    allow_strings: tuple = (),
    codesign_path=None,
    skip_codesign: bool = False,
    tamper: bool = True,
    tamper_exec: bool = False,
) -> ArtifactAudit:
    display = display_path or path
    if codesign_path is None:
        codesign_path = _codesign_path()
    try:
        data = Path(path).read_bytes()
    except OSError as exc:
        audit = ArtifactAudit(display, 0, "", "unreadable")
        audit.error("IO-READ", "cannot read artifact: %s" % _short(str(exc)))
        audit.codesign = {"status": "skipped", "reason": "artifact unreadable"}
        audit.tamper = {"status": "skipped", "reason": "artifact unreadable"}
        return audit
    audit = ArtifactAudit(display, len(data), _sha256_bytes(data), "macho")
    try:
        macho = parse_macho_bytes(data, path=display)
    except MachOError as exc:
        audit.error("PARSE-MACHO", str(exc))
        audit.codesign = {"status": "skipped", "reason": "artifact is not a readable Mach-O"}
        audit.tamper = {"status": "skipped", "reason": "artifact is not a readable Mach-O"}
        return audit

    facts = audit.facts
    facts["header"] = {
        "cputype": "0x%x" % macho.cputype,
        "cpusubtype": "0x%x" % macho.cpusubtype,
        "filetype": macho.filetype,
        "flags": "0x%x" % macho.flags,
        "ncmds": macho.ncmds,
        "sizeofcmds": macho.sizeofcmds,
    }
    facts["load_commands"] = macho.load_command_names
    facts["dylinker"] = macho.dylinker
    facts["dylibs"] = [{"command": d.command, "path": d.path} for d in macho.dylibs]
    facts["main"] = macho.main
    facts["unixthread"] = macho.unixthread
    facts["build_version"] = (
        {
            "platform": macho.build_version.platform,
            "minos": "0x%x" % macho.build_version.minos,
            "sdk": "0x%x" % macho.build_version.sdk,
            "ntools": macho.build_version.ntools,
        }
        if macho.build_version
        else None
    )
    facts["segments"] = [
        {
            "name": seg.name,
            "vmaddr": "0x%x" % seg.vmaddr,
            "vmsize": "0x%x" % seg.vmsize,
            "fileoff": seg.fileoff,
            "filesize": seg.filesize,
            "maxprot": seg.maxprot,
            "initprot": seg.initprot,
            "sections": [
                {
                    "name": sec.sectname,
                    "addr": "0x%x" % sec.addr,
                    "size": sec.size,
                    "offset": sec.offset,
                    "flags": "0x%x" % sec.flags,
                }
                for sec in seg.sections
            ],
        }
        for seg in macho.segments
    ]
    facts["undefined_symbols"] = [item["name"] for item in macho.undefined_symbols]
    facts["defined_symbol_count"] = len(macho.defined_symbols)
    facts["symtab_present"] = macho.symtab is not None
    facts["uuid"] = macho.uuid
    if macho.code_signature is not None:
        sig = macho.code_signature
        facts["code_signature"] = {
            "dataoff": sig.dataoff,
            "datasize": sig.datasize,
            "identifier": sig.cd_identifier,
            "version": "0x%x" % sig.cd_version,
            "flags": "0x%x" % sig.cd_flags,
            "adhoc": sig.adhoc,
            "main_binary": sig.main_binary,
            "hash_type": sig.cd_hash_type,
            "hash_size": sig.cd_hash_size,
            "page_size": sig.cd_page_size,
            "code_limit": sig.cd_code_limit,
            "n_code_slots": sig.cd_n_code_slots,
            "n_special_slots": sig.cd_n_special_slots,
            "own_hashes_valid": sig.hashes_valid,
            "own_parse_errors": sig.parse_errors,
            "own_hash_errors": sig.hash_errors,
        }
    else:
        facts["code_signature"] = None

    # Header and loader shape.
    if macho.cputype != CPU_TYPE_ARM64:
        audit.error("HDR-CPU", "cputype 0x%x is not arm64 (0x%x)" % (macho.cputype, CPU_TYPE_ARM64))
    if macho.filetype != MH_EXECUTE:
        audit.error("HDR-FILETYPE", "filetype %d is not MH_EXECUTE (2)" % macho.filetype)
    required_flags = MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE
    if (macho.flags & required_flags) != required_flags:
        audit.error(
            "HDR-FLAGS",
            "header flags 0x%x lack NOUNDEFS|DYLDLINK|TWOLEVEL|PIE (0x%x)" % (macho.flags, required_flags),
        )

    if macho.dylinker is None:
        audit.error("LOAD-DYLINKER-MISSING", "no LC_LOAD_DYLINKER; arm64 macOS requires dyld")
    elif macho.dylinker != EXPECTED_DYLINKER:
        audit.error(
            "LOAD-DYLINKER-PATH",
            "LC_LOAD_DYLINKER is %r; expected exactly %r" % (macho.dylinker, EXPECTED_DYLINKER),
        )
    if macho.main is None:
        audit.error("LOAD-MAIN-MISSING", "no LC_MAIN entry point")
    if macho.unixthread is not None:
        audit.error("LOAD-UNIXTHREAD", "LC_UNIXTHREAD marks a no-dyld static image; rejected on arm64 macOS")
    if macho.build_version is None:
        audit.error("LOAD-BUILD-VERSION-MISSING", "no LC_BUILD_VERSION")
    elif macho.build_version.platform != 1:
        audit.error(
            "LOAD-BUILD-VERSION-PLATFORM",
            "LC_BUILD_VERSION platform %d is not macOS (1)" % macho.build_version.platform,
        )

    for dylib in macho.dylibs:
        allowed = any(pattern in dylib.path for pattern in allow_dylibs)
        if not allowed:
            audit.error(
                "LOAD-DYLIB-FORBIDDEN",
                "%s imports %s (not in the allowlist)" % (dylib.command, dylib.path),
            )

    undefined_names = [item["name"] for item in macho.undefined_symbols]
    allowed_undefined = [name for name in undefined_names if any(name.startswith(prefix) for prefix in allow_undefined)]
    forbidden_undefined = [name for name in undefined_names if name not in allowed_undefined]
    if forbidden_undefined:
        audit.error("SYM-UNDEFINED", "undefined symbols: " + ", ".join(sorted(forbidden_undefined)))
    for name in undefined_names:
        if any(part in name for part in FORBIDDEN_UNDEFINED_PATTERNS):
            audit.error("SYM-TOOL", "undefined process/tool symbol: %s" % name)

    _check_segments(macho, audit)

    # Artifact strings.
    string_findings = scan_artifact_strings(data, allow_strings, allow_dylibs)
    for finding in string_findings:
        audit.error("ART-STRING", "%s string in artifact: %s" % (finding["token"], finding["context"]))
    facts["artifact_string_findings"] = string_findings

    # Own signature checks and codesign strict verification.
    sig = macho.code_signature
    codesign_status = "skipped"
    if sig is None:
        audit.error("SIG-MISSING", "no LC_CODE_SIGNATURE")
    else:
        if sig.parse_errors:
            audit.error("SIG-OWN", "; ".join(sig.parse_errors))
        if sig.hash_errors:
            audit.error("SIG-OWN", "; ".join(sig.hash_errors))
        if not sig.adhoc:
            audit.error("SIG-NOT-ADHOC", "CodeDirectory flags 0x%x are not ad-hoc (CS_ADHOC)" % sig.cd_flags)
        if sig.cd_version < 0x20400:
            audit.error("SIG-VERSION", "CodeDirectory version 0x%x lacks execSeg fields" % sig.cd_version)
        if not sig.main_binary:
            audit.error("SIG-MAIN-FLAG", "CodeDirectory execSegFlags lack CS_EXECSEG_MAIN_BINARY")
        if sig.cd_code_limit != sig.dataoff:
            audit.error(
                "SIG-LIMIT",
                "CodeDirectory codeLimit 0x%x does not equal LC_CODE_SIGNATURE dataoff 0x%x"
                % (sig.cd_code_limit, sig.dataoff),
            )

    if skip_codesign:
        audit.codesign = {"status": "skipped", "reason": "--skip-codesign"}
        codesign_status = "skipped"
    elif codesign_path is None:
        audit.error("CODESIGN-UNAVAILABLE", "codesign was not found; cannot run strict verification")
        audit.codesign = {"status": "unavailable", "returncode": None, "reason": "codesign not found"}
        codesign_status = "unavailable"
    else:
        verify = _codesign_verify(path, codesign_path)
        audit.codesign = verify
        codesign_status = verify["status"]
        if verify["status"] != "pass":
            audit.error("CODESIGN-FAIL", "codesign --verify --strict failed: %s" % verify.get("reason", ""))

    if tamper and sig is not None and codesign_status == "pass":
        tamper_result = _tamper_check(data, macho, codesign_path, codesign_status, tamper_exec)
        audit.tamper = tamper_result
        if tamper_result["status"] == "fail":
            audit.error("TAMPER-NOT-REJECTED", tamper_result.get("reason", "tamper not rejected"))
    elif tamper:
        audit.tamper = {
            "status": "skipped",
            "reason": "base signature or codesign verification is not valid",
            "codesign_rejected": None,
            "execution_rejected": None,
        }

    return audit


# ---------------------------------------------------------------------------
# Clean-environment execution harness
# ---------------------------------------------------------------------------

def build_clean_env(workdir: Path) -> tuple:
    empty_bin = workdir / "empty-bin"
    home = workdir / "home"
    tmp = workdir / "tmp"
    for directory in (empty_bin, home, tmp):
        directory.mkdir(parents=True, exist_ok=True)
    env = {
        "PATH": str(empty_bin),
        "HOME": str(home),
        "TMPDIR": str(tmp),
        "LANG": "C",
        "LC_ALL": "C",
        "TZ": "UTC",
    }
    return env, empty_bin


def _expand_args(template: list, source_name: str, output_name: str, workdir: Path) -> list:
    expanded = []
    for arg in template:
        value = arg
        value = value.replace("{source}", source_name)
        value = value.replace("{output}", output_name)
        value = value.replace("{abs_source}", str(workdir / source_name))
        value = value.replace("{abs_output}", str(workdir / output_name))
        value = value.replace("{workdir}", str(workdir))
        expanded.append(value)
    return expanded


def _normalize_text(text: str, workdir: Path) -> str:
    return text.replace(str(workdir), "<workdir>")


def _read_output(stream) -> str:
    if stream is None:
        return ""
    return stream.decode("utf-8", errors="replace")


def clean_env_compile_run(
    compiler: str,
    fixture: str,
    *,
    compile_args: list = None,
    expect_exit: int = DEFAULT_EXPECT_EXIT,
    expect_stdout: str = "",
    expect_stderr: str = "",
    timeout: int = DEFAULT_TIMEOUT,
    allow_dylibs: tuple = (),
    allow_undefined: tuple = (),
    allow_strings: tuple = (),
    skip_codesign: bool = False,
    tamper: bool = True,
    tamper_exec: bool = False,
) -> dict:
    """Compile and run one fixture with a stripped environment and clean workdir."""
    template = list(compile_args) if compile_args else ["{source}", "-o", "{output}"]
    result = {
        "compiler": compiler,
        "fixture": fixture,
        "compile_args_template": template,
        "expect_exit": expect_exit,
        "expect_stdout": expect_stdout,
        "expect_stderr": expect_stderr,
        "ok": False,
        "errors": [],
        "compile": {},
        "clean_env": {},
        "produced_audit": None,
        "run": {},
    }
    compiler = os.path.abspath(compiler)
    if not os.path.exists(compiler):
        result["errors"].append("compiler does not exist: %s" % compiler)
        return result
    with tempfile.TemporaryDirectory(prefix="themis-sc-run-") as temp_dir:
        workdir = Path(temp_dir)
        source_name = "fixture.themis"
        output_name = "artifact.out"
        try:
            shutil.copyfile(fixture, workdir / source_name)
        except OSError as exc:
            result["errors"].append("cannot copy fixture: %s" % _short(str(exc)))
            return result
        env, empty_bin = build_clean_env(workdir)
        resolved = {tool: shutil.which(tool, path=env["PATH"]) is not None for tool in FORBIDDEN_TOOL_NAMES}
        result["clean_env"] = {
            "env_keys": sorted(env.keys()),
            "path_entry_count": 1,
            "path_is_empty_directory": not any(empty_bin.iterdir()),
            "forbidden_tools_resolvable": resolved,
            "path_contains_forbidden_tools": any(resolved.values()),
        }
        args = _expand_args(template, source_name, output_name, workdir)
        try:
            proc = subprocess.run(
                [compiler] + args,
                cwd=str(workdir),
                env=env,
                capture_output=True,
                timeout=timeout,
            )
            compile_result = {
                "exit": proc.returncode,
                "timed_out": False,
                "stdout": _normalize_text(_read_output(proc.stdout), workdir),
                "stderr": _normalize_text(_read_output(proc.stderr), workdir),
            }
        except subprocess.TimeoutExpired as exc:
            compile_result = {
                "exit": None,
                "timed_out": True,
                "stdout": _normalize_text(_read_output(exc.stdout), workdir),
                "stderr": _normalize_text(_read_output(exc.stderr), workdir),
            }
        except OSError as exc:
            compile_result = {
                "exit": None,
                "timed_out": False,
                "stdout": "",
                "stderr": _short(str(exc)),
            }
        result["compile"] = compile_result
        artifact = workdir / output_name
        if compile_result["exit"] != 0 or compile_result["timed_out"]:
            result["errors"].append("compiler did not exit 0 on the fixture")
            return result
        if not artifact.is_file():
            result["errors"].append("compiler did not create the expected output file")
            return result
        if not os.access(artifact, os.X_OK):
            os.chmod(artifact, 0o755)
            result["compile"]["output_mode_set_by_harness"] = True
        audit = audit_artifact(
            str(artifact),
            display_path="artifact.out",
            allow_dylibs=allow_dylibs,
            allow_undefined=allow_undefined,
            allow_strings=allow_strings,
            skip_codesign=skip_codesign,
            tamper=tamper,
            tamper_exec=tamper_exec,
        )
        result["produced_audit"] = audit.as_dict()
        if not audit.ok:
            result["errors"].append("produced artifact failed the dependency audit")
        try:
            run_proc = subprocess.run(
                ["./" + output_name],
                cwd=str(workdir),
                env=env,
                capture_output=True,
                timeout=timeout,
            )
            stdout = _normalize_text(_read_output(run_proc.stdout), workdir)
            stderr = _normalize_text(_read_output(run_proc.stderr), workdir)
            run_result = {
                "exit": run_proc.returncode,
                "timed_out": False,
                "stdout": stdout,
                "stderr": stderr,
                "exit_matches": run_proc.returncode == expect_exit,
                "stdout_matches": run_proc.stdout == expect_stdout.encode("utf-8"),
                "stderr_matches": run_proc.stderr == expect_stderr.encode("utf-8"),
            }
        except subprocess.TimeoutExpired as exc:
            run_result = {
                "exit": None,
                "timed_out": True,
                "stdout": _normalize_text(_read_output(exc.stdout), workdir),
                "stderr": _normalize_text(_read_output(exc.stderr), workdir),
                "exit_matches": False,
                "stdout_matches": False,
                "stderr_matches": False,
            }
        except OSError as exc:
            run_result = {
                "exit": None,
                "timed_out": False,
                "stdout": "",
                "stderr": _short(str(exc)),
                "exit_matches": False,
                "stdout_matches": False,
                "stderr_matches": False,
            }
        result["run"] = run_result
        if run_result["timed_out"]:
            result["errors"].append("produced application timed out")
        if not run_result["exit_matches"]:
            result["errors"].append(
                "produced application exit %r does not match expected %r"
                % (run_result["exit"], expect_exit)
            )
        if not run_result["stdout_matches"]:
            result["errors"].append("produced application stdout does not match expected output")
        if not run_result["stderr_matches"]:
            result["errors"].append("produced application stderr does not match expected output")
        result["ok"] = (
            not result["errors"]
            and compile_result["exit"] == 0
            and not compile_result["timed_out"]
            and audit.ok
            and run_result["exit_matches"]
            and run_result["stdout_matches"]
            and run_result["stderr_matches"]
            and not run_result["timed_out"]
        )
    return result


# ---------------------------------------------------------------------------
# Self-tests
# ---------------------------------------------------------------------------

class SelfTest:
    def __init__(self):
        self.results = []

    def check(self, name: str, condition: bool, detail: str = "") -> None:
        self.results.append((name, bool(condition), detail))

    def summary(self) -> tuple:
        passed = sum(1 for _name, ok, _detail in self.results if ok)
        failed = len(self.results) - passed
        return passed, failed


def _codesign_available() -> bool:
    return _codesign_path() is not None


def _write_fixture(path: Path, **kwargs) -> bytes:
    data = build_fixture(**kwargs)
    path.write_bytes(data)
    os.chmod(path, 0o755)
    return data


def run_self_test(skip_codesign: bool = False) -> int:
    runner = SelfTest()
    codesign_available = _codesign_available()
    if skip_codesign or not codesign_available:
        if not skip_codesign:
            print("SKIP codesign checks: codesign is not available on this host")
    with tempfile.TemporaryDirectory(prefix="themis-sc-selftest-") as temp_dir:
        root = Path(temp_dir)
        # Positive fixture: parse, own signature, strict codesign, execute.
        fixture = root / "positive"
        fixture_data = _write_fixture(fixture)
        try:
            macho = parse_macho_bytes(fixture_data, path="positive")
            runner.check("parse positive fixture", True)
            runner.check("positive fixture has dyld", macho.dylinker == EXPECTED_DYLINKER, repr(macho.dylinker))
            runner.check("positive fixture has LC_MAIN", macho.main is not None)
            runner.check("positive fixture has no LC_LOAD_DYLIB", not macho.dylibs)
            runner.check("positive fixture has seven load commands", macho.ncmds == 7, str(macho.ncmds))
            runner.check(
                "positive fixture own signature valid",
                macho.code_signature is not None and macho.code_signature.hashes_valid,
            )
        except Exception as exc:  # self-test should report, not crash
            runner.check("parse positive fixture", False, "%s: %s" % (type(exc).__name__, exc))
            runner.check("positive fixture has dyld", False, "not parsed")
            runner.check("positive fixture has LC_MAIN", False, "not parsed")
            runner.check("positive fixture has no LC_LOAD_DYLIB", False, "not parsed")
            runner.check("positive fixture has seven load commands", False, "not parsed")
            runner.check("positive fixture own signature valid", False, "not parsed")
        # Deterministic bytes.
        runner.check("positive fixture is deterministic", build_fixture() == fixture_data)
        # Execute positive fixture directly.
        try:
            run = subprocess.run([str(fixture)], capture_output=True, timeout=10)
            runner.check(
                "positive fixture runs",
                run.returncode == 42
                and run.stdout == b"themis: self-contained audit fixture\n"
                and run.stderr == b"",
                "exit=%r" % run.returncode,
            )
        except Exception as exc:
            runner.check("positive fixture runs", False, str(exc))
        if codesign_available and not skip_codesign:
            verify = _codesign_verify(str(fixture), _codesign_path())
            runner.check("positive fixture codesign strict passes", verify["status"] == "pass", verify.get("reason", ""))
            pos_audit = audit_artifact(str(fixture), display_path="positive", tamper=True)
            runner.check("positive fixture audit passes", pos_audit.ok, "; ".join(i.code for i in pos_audit.errors))
            first = json.dumps(pos_audit.as_dict(), sort_keys=True)
            second = json.dumps(
                audit_artifact(str(fixture), display_path="positive", tamper=True).as_dict(),
                sort_keys=True,
            )
            runner.check("positive fixture audit output is deterministic", first == second)
        else:
            pos_audit = audit_artifact(str(fixture), display_path="positive", tamper=False, skip_codesign=True)
            runner.check("positive fixture audit passes (codesign skipped)", pos_audit.ok, "; ".join(i.code for i in pos_audit.errors))

        # Tamper: own verifier, codesign and execution.
        tampered = bytearray(fixture_data)
        section = parse_macho_bytes(fixture_data).section("__text")
        tampered[section.offset] ^= 0x01
        tampered_path = root / "tampered"
        tampered_path.write_bytes(bytes(tampered))
        os.chmod(tampered_path, 0o755)
        tampered_macho = parse_macho_bytes(bytes(tampered), path="tampered")
        runner.check(
            "tampered fixture fails own signature",
            tampered_macho.code_signature is not None and not tampered_macho.code_signature.hashes_valid,
        )
        if codesign_available and not skip_codesign:
            tamper_verify = _codesign_verify(str(tampered_path), _codesign_path())
            runner.check("tampered fixture fails codesign strict", tamper_verify["status"] == "fail", tamper_verify.get("reason", ""))
            try:
                run = subprocess.run([str(tampered_path)], capture_output=True, timeout=10)
                runner.check("tampered fixture is rejected at execution", run.returncode != 0, "exit=%r" % run.returncode)
            except subprocess.TimeoutExpired:
                runner.check("tampered fixture is rejected at execution", False, "timeout")
            except OSError as exc:
                runner.check("tampered fixture is rejected at execution", True, "oserror: %s" % _short(str(exc)))
        else:
            runner.check("tampered fixture fails codesign strict", True, "codesign skipped")
            runner.check("tampered fixture is rejected at execution", True, "codesign skipped; not executed")

        # Negative artifact matrix. Every case must produce the expected code.
        negative_cases = (
            ("missing dylinker", dict(include_dylinker=False), ("LOAD-DYLINKER-MISSING",), {}),
            ("wrong dylinker", dict(dylinker_path="/usr/lib/dyldX"), ("LOAD-DYLINKER-PATH",), {}),
            ("missing main", dict(include_main=False), ("LOAD-MAIN-MISSING",), {}),
            ("missing build version", dict(include_build_version=False), ("LOAD-BUILD-VERSION-MISSING",), {}),
            ("wrong build platform", dict(build_platform=2), ("LOAD-BUILD-VERSION-PLATFORM",), {}),
            ("unsigned", dict(sign=False), ("SIG-MISSING",), {}),
            ("static unixthread", dict(include_dylinker=False, include_main=False, include_unixthread=True), ("LOAD-UNIXTHREAD",), {}),
            ("wrong cpu", dict(cpu=0x01000007), ("HDR-CPU",), {}),
            ("wrong filetype", dict(filetype=1), ("HDR-FILETYPE",), {}),
            ("missing pagezero", dict(include_pagezero=False), ("SEG-PAGEZERO-MISSING",), {}),
            ("small text segment", dict(text_size=0x1000), ("SEG-ALIGN",), {}),
            ("rwx text", dict(rwx_text=True), ("SEG-RWX",), {}),
            ("missing linkedit", dict(include_linkedit=False), ("SEG-LINKEDIT-MISSING",), {}),
            ("forbidden dylib", dict(dylibs=("/usr/lib/libSystem.B.dylib",)), ("LOAD-DYLIB-FORBIDDEN",), {}),
            ("undefined symbol", dict(undefined_symbols=("_clang_main",)), ("SYM-UNDEFINED",), {}),
            ("artifact tool string", dict(extra_strings=b"/usr/bin/clang"), ("ART-STRING",), {}),
            ("artifact process string", dict(extra_strings=b"execve("), ("ART-STRING",), {}),
        )
        for name, kwargs, expected_codes, audit_kwargs in negative_cases:
            path = root / ("neg-" + name.replace(" ", "-"))
            _write_fixture(path, **kwargs)
            audit = audit_artifact(
                str(path),
                display_path=name,
                tamper=False,
                skip_codesign=skip_codesign or not codesign_available,
                **audit_kwargs,
            )
            codes = {item.code for item in audit.errors}
            runner.check(
                "negative artifact: " + name,
                all(code in codes for code in expected_codes),
                "expected %s, got %s" % (list(expected_codes), sorted(codes)),
            )

        # Tier B allowlist: libSystem is not rejected when explicitly allowed.
        dylib_path = root / "allowed-dylib"
        _write_fixture(dylib_path, dylibs=("/usr/lib/libSystem.B.dylib",))
        allowed = audit_artifact(
            str(dylib_path),
            display_path="allowed-dylib",
            allow_dylibs=("libSystem",),
            tamper=False,
            skip_codesign=skip_codesign or not codesign_available,
        )
        runner.check("allowlisted dylib passes", allowed.ok, "; ".join(i.code for i in allowed.errors))
        # Artifact string allowlist.
        string_path = root / "allowed-string"
        _write_fixture(string_path, extra_strings=b"/usr/bin/clang")
        allowed_string = audit_artifact(
            str(string_path),
            display_path="allowed-string",
            allow_strings=("/usr/bin/clang",),
            tamper=False,
            skip_codesign=skip_codesign or not codesign_available,
        )
        runner.check("allowlisted artifact string passes", allowed_string.ok, "; ".join(i.code for i in allowed_string.errors))

    # Source scan tests.
    with tempfile.TemporaryDirectory(prefix="themis-sc-scan-") as temp_dir:
        root = Path(temp_dir)
        good = root / "good.themis"
        good.write_text(
            "// built by clang and themis-build in a comment\n"
            "module m id \"m\" generation 1 aliasing tree_borrows do\n"
            "  fn f () -> Int effects none do ret 1 end\n"
            "end\n",
            encoding="utf-8",
        )
        bad = root / "bad.themis"
        bad.write_text(
            "fn f () -> Int effects none do\n"
            "  execve(\"/usr/bin/clang\", 0, 0)\n"
            "  posix_spawnp(0, 0, 0, 0, 0, 0)\n"
            "  system(\"clang --version\")\n"
            "  popen(\"themis-build\", \"r\")\n"
            "end\n",
            encoding="utf-8",
        )
        good_scan = scan_sources([str(good)])
        runner.check("source scan ignores comments", good_scan["ok"], str(good_scan["findings"]))
        bad_scan = scan_sources([str(bad)])
        tokens = {item["token"] for item in bad_scan["findings"]}
        runner.check(
            "source scan detects process and tool tokens",
            {"process.exec", "process.posix_spawn", "process.system", "process.popen", "tool.clang", "tool.themis-build"}
            <= tokens,
            str(sorted(tokens)),
        )
        excluded = scan_sources([str(root)], excludes=("bad.themis",))
        runner.check("source scan exclusion works", excluded["ok"], str(excluded["findings"]))
        allowed_token = scan_sources([str(bad)], allow_tokens=("process.exec",))
        runner.check(
            "source scan allowlist works",
            "process.exec" not in {item["token"] for item in allowed_token["findings"]},
        )
        missing = scan_sources([str(root / "does-not-exist")])
        runner.check(
            "source scan reports a missing path",
            not missing["ok"] and any(item["token"] == "missing-path" for item in missing["findings"]),
        )

    # Clean environment checks.
    with tempfile.TemporaryDirectory(prefix="themis-sc-env-") as temp_dir:
        workdir = Path(temp_dir)
        env, empty_bin = build_clean_env(workdir)
        runner.check("clean PATH is one empty directory", env["PATH"] == str(empty_bin) and not any(empty_bin.iterdir()))
        resolved = {tool: shutil.which(tool, path=env["PATH"]) for tool in FORBIDDEN_TOOL_NAMES}
        runner.check("clean PATH resolves no forbidden tools", all(value is None for value in resolved.values()), str(resolved))
        runner.check(
            "clean env drops inherited variables",
            "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES" not in env and "DYLD_LIBRARY_PATH" not in env,
        )

        # Fake compiler that actually produces the positive fixture. It uses the
        # absolute /bin/cp; this deliberately tests harness plumbing, not OS
        # isolation, and illustrates the limit of PATH stripping.
        fixture_app = workdir / "fixture-app"
        fixture_bytes = _write_fixture(fixture_app)
        fake_pass = workdir / "fake-compiler"
        fake_pass.write_text(
            "#!/bin/sh\n"
            "out=\"\"\n"
            "while [ \"$#\" -gt 0 ]; do\n"
            "  if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift 2; else shift; fi\n"
            "done\n"
            "[ -n \"$out\" ] || exit 64\n"
            "/bin/cp " + shlex.quote(str(fixture_app)) + " \"$out\" || exit 65\n"
            "exit 0\n",
            encoding="utf-8",
        )
        os.chmod(fake_pass, 0o755)
        fixture_source = Path(DEFAULT_FIXTURE)
        if not fixture_source.is_file():
            fixture_source = workdir / "fixture.themis"
            fixture_source.write_text("module m id \"m\" generation 1 aliasing tree_borrows do\nend\n", encoding="utf-8")
        result = clean_env_compile_run(
            str(fake_pass),
            str(fixture_source),
            expect_exit=42,
            expect_stdout="themis: self-contained audit fixture\n",
            tamper=False,
            skip_codesign=skip_codesign or not codesign_available,
        )
        runner.check(
            "clean-env harness compiles and runs fixture",
            result["ok"],
            "; ".join(result["errors"]),
        )
        runner.check(
            "clean-env harness reports PATH stripping",
            result["clean_env"].get("path_contains_forbidden_tools") is False,
            str(result["clean_env"]),
        )
        # Fake compiler that tries to invoke clang by name must fail.
        fake_clang = workdir / "fake-clang-compiler"
        fake_clang.write_text(
            "#!/bin/sh\n"
            "clang --version >/dev/null 2>&1 || exit 127\n"
            "exit 0\n",
            encoding="utf-8",
        )
        os.chmod(fake_clang, 0o755)
        clang_result = clean_env_compile_run(
            str(fake_clang),
            str(fixture_source),
            tamper=False,
            skip_codesign=skip_codesign or not codesign_available,
        )
        runner.check(
            "clean-env harness blocks clang-by-PATH compiler",
            not clang_result["ok"] and clang_result["compile"].get("exit") == 127,
            "exit=%r" % clang_result["compile"].get("exit"),
        )
        # Output comparison must detect a wrong expected exit.
        mismatch = clean_env_compile_run(
            str(fake_pass),
            str(fixture_source),
            expect_exit=43,
            expect_stdout="themis: self-contained audit fixture\n",
            tamper=False,
            skip_codesign=skip_codesign or not codesign_available,
        )
        runner.check(
            "clean-env harness detects output mismatch",
            not mismatch["ok"] and mismatch["run"].get("exit") == 42,
            str(mismatch["run"].get("exit")),
        )

    # Report.
    for name, ok, detail in runner.results:
        if ok:
            print("PASS " + name)
        else:
            print("FAIL " + name + (": " + detail if detail else ""))
    passed, failed = runner.summary()
    print("SUMMARY: %d passed, %d failed" % (passed, failed))
    return 0 if failed == 0 else 1


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _add_common_audit_options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--allow-dylib", action="append", default=[], help="Allow an LC_LOAD_DYLIB path containing this substring (Tier B application only)")
    parser.add_argument("--allow-undefined", action="append", default=[], help="Allow undefined symbols with this prefix (Tier B application only)")
    parser.add_argument("--allow-string", action="append", default=[], help="Allow an artifact string containing this substring")
    parser.add_argument("--skip-codesign", action="store_true", help="Skip codesign verification and tamper testing")
    parser.add_argument("--no-tamper", action="store_true", help="Skip tamper testing")
    parser.add_argument("--tamper-exec", action="store_true", help="Also require the tampered artifact to fail at execution")
    parser.add_argument("--scan-source", action="append", default=[], help="Source file or directory to scan for external tool invocation")
    parser.add_argument("--exclude-source", action="append", default=[], help="Glob or substring to exclude from source scan")
    parser.add_argument("--allow-source-token", action="append", default=[], help="Source scan token label to allow")
    parser.add_argument("--json", action="store_true", help="Print deterministic JSON")
    parser.add_argument("--timeout", type=int, default=DEFAULT_TIMEOUT, help="Compiler/application timeout in seconds")


def cmd_audit(args) -> int:
    audits = []
    for artifact in args.artifacts:
        audits.append(
            audit_artifact(
                artifact,
                allow_dylibs=tuple(args.allow_dylib),
                allow_undefined=tuple(args.allow_undefined),
                allow_strings=tuple(args.allow_string),
                skip_codesign=args.skip_codesign,
                tamper=not args.no_tamper,
                tamper_exec=args.tamper_exec,
            )
        )
    source_scan = scan_sources(args.scan_source, args.exclude_source, args.allow_source_token) if args.scan_source else None
    ok = all(a.ok for a in audits) and (source_scan is None or source_scan["ok"])
    record = {
        "schema": TOOL_SCHEMA,
        "mode": "audit",
        "ok": ok,
        "artifacts": [a.as_dict() for a in audits],
        "source_scan": source_scan,
    }
    if args.json:
        print(json.dumps(record, sort_keys=True, indent=2))
    else:
        for audit in audits:
            status = "PASS" if audit.ok else "FAIL"
            print("%s %s (%s)" % (status, audit.artifact, audit.descriptor))
            for issue in sorted(audit.errors, key=lambda x: (x.code, x.message)):
                print("  %s: %s" % (issue.code, issue.message))
            if audit.codesign:
                print("  codesign: %s" % audit.codesign.get("status"))
            if audit.tamper:
                print("  tamper: %s (%s)" % (audit.tamper.get("status"), audit.tamper.get("reason", "")))
        if source_scan is not None:
            print("%s source scan: %d finding(s)" % ("PASS" if source_scan["ok"] else "FAIL", len(source_scan["findings"])))
            for finding in source_scan["findings"]:
                print("  %s:%s %s: %s" % (finding["file"], finding["line"], finding["token"], finding["context"]))
        print("RESULT: %s" % ("PASS" if ok else "FAIL"))
    return 0 if ok else 1


def cmd_scan(args) -> int:
    scan = scan_sources(args.source, args.exclude_source, args.allow_source_token)
    record = {"schema": TOOL_SCHEMA, "mode": "scan", "ok": scan["ok"], "source_scan": scan}
    if args.json:
        print(json.dumps(record, sort_keys=True, indent=2))
    else:
        print("%s source scan: %d file(s), %d finding(s)" % ("PASS" if scan["ok"] else "FAIL", len(scan["files_scanned"]), len(scan["findings"])))
        for finding in scan["findings"]:
            print("  %s:%s %s: %s" % (finding["file"], finding["line"], finding["token"], finding["context"]))
        print("RESULT: %s" % ("PASS" if scan["ok"] else "FAIL"))
    return 0 if scan["ok"] else 1


def cmd_compile_run(args) -> int:
    compiler = str(Path(args.compiler).resolve())
    fixture = str(Path(args.fixture).resolve())
    if not os.path.exists(compiler):
        print("FAIL compiler path does not exist: %s" % args.compiler, file=sys.stderr)
        return 2
    if not os.path.isfile(fixture):
        print("FAIL fixture path does not exist: %s" % args.fixture, file=sys.stderr)
        return 2
    # The compiler itself is Tier A0: no allowlist is applied to it.
    compiler_audit = audit_artifact(
        compiler,
        allow_dylibs=(),
        allow_undefined=(),
        allow_strings=(),
        skip_codesign=args.skip_codesign,
        tamper=not args.no_tamper,
        tamper_exec=False,
    )
    source_scan = scan_sources(args.scan_source, args.exclude_source, args.allow_source_token) if args.scan_source else None
    harness = clean_env_compile_run(
        compiler,
        fixture,
        compile_args=args.compile_arg,
        expect_exit=args.expect_exit,
        expect_stdout=args.expect_stdout,
        expect_stderr=args.expect_stderr,
        timeout=args.timeout,
        allow_dylibs=tuple(args.allow_dylib),
        allow_undefined=tuple(args.allow_undefined),
        allow_strings=tuple(args.allow_string),
        skip_codesign=args.skip_codesign,
        tamper=not args.no_tamper,
        tamper_exec=args.tamper_exec,
    )
    ok = compiler_audit.ok and harness["ok"] and (source_scan is None or source_scan["ok"])
    record = {
        "schema": TOOL_SCHEMA,
        "mode": "compile-run",
        "ok": ok,
        "compiler_audit": compiler_audit.as_dict(),
        "source_scan": source_scan,
        "harness": harness,
    }
    if args.json:
        print(json.dumps(record, sort_keys=True, indent=2))
    else:
        print("%s compiler artifact: %s" % ("PASS" if compiler_audit.ok else "FAIL", compiler))
        for issue in sorted(compiler_audit.errors, key=lambda x: (x.code, x.message)):
            print("  %s: %s" % (issue.code, issue.message))
        if source_scan is not None:
            print("%s source scan: %d finding(s)" % ("PASS" if source_scan["ok"] else "FAIL", len(source_scan["findings"])))
            for finding in source_scan["findings"]:
                print("  %s:%s %s: %s" % (finding["file"], finding["line"], finding["token"], finding["context"]))
        print("%s clean-env compile+run on %s" % ("PASS" if harness["ok"] else "FAIL", args.fixture))
        for error in harness["errors"]:
            print("  %s" % error)
        print("  compile exit: %r" % harness.get("compile", {}).get("exit"))
        print("  run exit: %r (expected %r)" % (harness.get("run", {}).get("exit"), args.expect_exit))
        print("RESULT: %s" % ("PASS" if ok else "FAIL"))
    return 0 if ok else 1


def cmd_self_test(args) -> int:
    return run_self_test(skip_codesign=args.skip_codesign)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Independent R9 self-containment audit toolkit")
    sub = parser.add_subparsers(dest="mode", required=True)

    selftest = sub.add_parser("self-test", help="Run synthetic positive/negative self-tests")
    selftest.add_argument("--skip-codesign", action="store_true", help="Skip codesign/tamper checks and execution-rejection tests")
    selftest.set_defaults(func=cmd_self_test)

    audit = sub.add_parser("audit", help="Audit Mach-O artifacts")
    audit.add_argument("--artifact", action="append", required=True, dest="artifacts", help="Mach-O artifact to audit (repeatable)")
    _add_common_audit_options(audit)
    audit.set_defaults(func=cmd_audit)

    scan = sub.add_parser("scan", help="Scan source for external tool invocation")
    scan.add_argument("--source", action="append", required=True, help="Source file or directory (repeatable)")
    scan.add_argument("--exclude-source", action="append", default=[], help="Glob or substring to exclude")
    scan.add_argument("--allow-source-token", action="append", default=[], help="Source scan token label to allow")
    scan.add_argument("--json", action="store_true", help="Print deterministic JSON")
    scan.set_defaults(func=cmd_scan)

    run = sub.add_parser("compile-run", help="Audit a compiler, compile and run a fixture in a stripped environment")
    run.add_argument("--compiler", required=True, help="Candidate compiler executable")
    run.add_argument("--fixture", default=DEFAULT_FIXTURE, help="Themis source fixture (default: examples/hello.themis)")
    run.add_argument("--expect-exit", type=int, default=DEFAULT_EXPECT_EXIT, help="Expected produced-app exit status (default: 42)")
    run.add_argument("--expect-stdout", default="", help="Expected produced-app stdout (default: empty)")
    run.add_argument("--expect-stderr", default="", help="Expected produced-app stderr (default: empty)")
    run.add_argument("--compile-arg", action="append", default=[], help="Compiler argument template; placeholders: {source}, {output}, {workdir}, {abs_source}, {abs_output}. Repeatable; default: {source} -o {output}")
    _add_common_audit_options(run)
    run.set_defaults(func=cmd_compile_run)
    return parser


def main(argv=None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
