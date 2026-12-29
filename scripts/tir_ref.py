#!/usr/bin/env python3
"""Reference canonicalizer and TIR hash tool for the TIR schema v0.0.1.

The tool is part of the TIR schema companion artifact
THEMIS-TIR-SCHEMA-001 (spec/tir/themis-tir-schema.md). It uses the Python
standard library only and implements:

  * the canonical JSON review projection under RFC 8785 (JCS);
  * deterministic CBOR for the hashed form under RFC 8949 section 4.2.1
    (preferred serialization, definite lengths, bytewise lexicographic
    map key ordering, duplicate keys rejected at decode);
  * the tir_hash input formula of DR-ARCH-D01;
  * the closed-world structural validation of schema v0.0.1 mirrored by
    spec/tir/themis-tir-schema.schema.json.

Usage from the repository root:

  python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-01.json
  python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-01.json
  python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
  python3 scripts/tir_ref.py --self-test
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import sys

TIR_SCHEMA_VERSION = "0.0.1"
CANONICAL_FORM_VERSION = "0.0.1"
DEFAULT_HASH_ALGORITHM = "sha-256"
ALLOWED_HASH_ALGORITHMS = ("sha-256", "blake3")
DOMAIN_TAG = b"themis-tir-hash-v0"

I64_MIN = -(2 ** 63)
I64_MAX = 2 ** 63 - 1

VALUE_ID_RE = re.compile(r"^v[0-9]+$")
BLOCK_ID_RE = re.compile(r"^b[0-9]+$")
REGION_ID_RE = re.compile(r"^r[0-9]+$")
FUNCTION_ID_RE = re.compile(r"^f[0-9]+$")
NAME_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")

TYPE_KINDS = frozenset({"i64", "bool", "unit"})
COVERAGE_VALUES = frozenset({"absent", "present", "incomplete"})
VISIBILITIES = frozenset({"public", "private"})
REGION_KINDS = frozenset({"function_body", "loop_body", "branch", "scope"})
BINOP_OPS = {
    "add": "i64",
    "sub": "i64",
    "mul": "i64",
    "eq": "bool",
    "lt": "bool",
}
TERMINATOR_KINDS = frozenset({"return", "br", "cond_br", "unreachable"})
INSTRUCTION_KINDS = frozenset({"const", "let", "binop", "call"})


class CanonicalizationError(Exception):
    """A document cannot be represented in canonical form."""


class ValidationError(Exception):
    """A document violates the closed-world schema of v0.0.1."""


class CborError(Exception):
    """A CBOR encoding or decoding error."""


# ---------------------------------------------------------------------------
# Canonical JSON (RFC 8785 JCS) for TIR schema v0.0.1
# ---------------------------------------------------------------------------


def _jcs_string(value: str) -> str:
    out = ['"']
    for ch in value:
        code = ord(ch)
        if 0xD800 <= code <= 0xDFFF:
            raise CanonicalizationError("lone surrogate in string")
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif ch == "\b":
            out.append("\\b")
        elif ch == "\f":
            out.append("\\f")
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        elif code < 0x20:
            out.append("\\u%04x" % code)
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def _jcs_key_bytes(key: str) -> bytes:
    if not isinstance(key, str):
        raise CanonicalizationError("object key is not a string")
    try:
        return key.encode("utf-16-be")
    except UnicodeEncodeError as exc:
        raise CanonicalizationError("unencodable object key") from exc


def canonical_json(value) -> bytes:
    """Return the JCS canonical bytes of a TIR v0.0.1 review projection.

    The v0.0.1 TIR data model has no floating-point values, so a float is
    rejected. Integers are serialized as plain decimal digits.
    """
    if value is None:
        return b"null"
    if value is True:
        return b"true"
    if value is False:
        return b"false"
    if isinstance(value, int):
        return str(value).encode("ascii")
    if isinstance(value, float):
        raise CanonicalizationError(
            "floating-point numbers are not part of TIR schema 0.0.1"
        )
    if isinstance(value, str):
        return _jcs_string(value).encode("utf-8")
    if isinstance(value, bytes):
        raise CanonicalizationError("byte strings are not part of the JSON projection")
    if isinstance(value, list):
        return b"[" + b",".join(canonical_json(item) for item in value) + b"]"
    if isinstance(value, dict):
        keys = list(value.keys())
        for key in keys:
            if not isinstance(key, str):
                raise CanonicalizationError("object key is not a string")
        keys.sort(key=_jcs_key_bytes)
        parts = []
        for key in keys:
            parts.append(_jcs_string(key).encode("utf-8") + b":" + canonical_json(value[key]))
        return b"{" + b",".join(parts) + b"}"
    raise CanonicalizationError("unsupported value type in TIR projection")


def _pairs_hook(pairs):
    result = {}
    for key, item in pairs:
        if key in result:
            raise CanonicalizationError("duplicate object key: %r" % key)
        result[key] = item
    return result


def _reject_float(token):
    raise CanonicalizationError(
        "floating-point literal %r is not part of TIR schema 0.0.1" % token
    )


def _reject_constant(token):
    raise CanonicalizationError("non-finite literal %r is not valid JSON" % token)


def parse_json_strict(data: bytes):
    """Parse a TIR projection JSON file, rejecting duplicates and floats."""
    if isinstance(data, str):
        data = data.encode("utf-8")
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise CanonicalizationError("document is not valid UTF-8") from exc
    try:
        return json.loads(
            text,
            object_pairs_hook=_pairs_hook,
            parse_float=_reject_float,
            parse_constant=_reject_constant,
        )
    except CanonicalizationError:
        raise
    except ValueError as exc:
        raise CanonicalizationError("invalid JSON: %s" % exc) from exc


# ---------------------------------------------------------------------------
# Deterministic CBOR (RFC 8949 section 4.2.1, core deterministic encoding)
# ---------------------------------------------------------------------------


def _cbor_head(major: int, argument: int) -> bytes:
    if argument < 0:
        raise CborError("negative argument in CBOR head")
    if argument < 24:
        return bytes([(major << 5) | argument])
    if argument < 256:
        return bytes([(major << 5) | 24, argument])
    if argument < 65536:
        return bytes([(major << 5) | 25]) + argument.to_bytes(2, "big")
    if argument < 2 ** 32:
        return bytes([(major << 5) | 26]) + argument.to_bytes(4, "big")
    if argument < 2 ** 64:
        return bytes([(major << 5) | 27]) + argument.to_bytes(8, "big")
    raise CborError("integer out of CBOR range")


def cbor_encode(value) -> bytes:
    """Encode a value in the core deterministic CBOR encoding of RFC 8949."""
    if value is None:
        return b"\xf6"
    if value is True:
        return b"\xf5"
    if value is False:
        return b"\xf4"
    if isinstance(value, int):
        if value >= 0:
            return _cbor_head(0, value)
        return _cbor_head(1, -1 - value)
    if isinstance(value, float):
        raise CborError("floating-point values are not part of TIR schema 0.0.1")
    if isinstance(value, (bytes, bytearray)):
        raw = bytes(value)
        return _cbor_head(2, len(raw)) + raw
    if isinstance(value, str):
        raw = value.encode("utf-8")
        return _cbor_head(3, len(raw)) + raw
    if isinstance(value, list):
        return _cbor_head(4, len(value)) + b"".join(cbor_encode(item) for item in value)
    if isinstance(value, dict):
        encoded = []
        seen = set()
        for key, item in value.items():
            key_bytes = cbor_encode(key)
            if key_bytes in seen:
                raise CborError("duplicate map key encoding")
            seen.add(key_bytes)
            encoded.append((key_bytes, cbor_encode(item)))
        encoded.sort(key=lambda pair: pair[0])
        body = b"".join(key + item for key, item in encoded)
        return _cbor_head(5, len(encoded)) + body
    raise CborError("unsupported value type in CBOR encoding")


class _CborReader:
    def __init__(self, data: bytes):
        self.data = data
        self.pos = 0

    def read(self, count: int) -> bytes:
        end = self.pos + count
        if end > len(self.data):
            raise CborError("unexpected end of CBOR input")
        chunk = self.data[self.pos:end]
        self.pos = end
        return chunk

    def head(self):
        initial = self.read(1)[0]
        major = initial >> 5
        additional = initial & 0x1F
        if additional < 24:
            argument = additional
        elif additional in (24, 25, 26, 27):
            size = 1 << (additional - 24)
            raw = self.read(size)
            argument = int.from_bytes(raw, "big")
            if size == 1 and argument < 24:
                raise CborError("non-preferred one-byte integer encoding")
            if size == 2 and argument < 256:
                raise CborError("non-preferred two-byte integer encoding")
            if size == 4 and argument < 65536:
                raise CborError("non-preferred four-byte integer encoding")
            if size == 8 and argument < 2 ** 32:
                raise CborError("non-preferred eight-byte integer encoding")
        elif additional == 31:
            raise CborError("indefinite-length item is not deterministic CBOR")
        else:
            raise CborError("reserved additional information value")
        return major, argument


def cbor_decode(data: bytes):
    """Decode deterministic CBOR, rejecting non-preferred forms and duplicates."""
    reader = _CborReader(data)
    value = _decode_item(reader)
    if reader.pos != len(data):
        raise CborError("trailing bytes after CBOR item")
    return value


def _decode_item(reader: _CborReader):
    major, argument = reader.head()
    if major == 0:
        return argument
    if major == 1:
        return -1 - argument
    if major == 2:
        return reader.read(argument)
    if major == 3:
        try:
            return reader.read(argument).decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CborError("invalid UTF-8 text string") from exc
    if major == 4:
        return [_decode_item(reader) for _ in range(argument)]
    if major == 5:
        result = {}
        previous_key = None
        for _ in range(argument):
            start = reader.pos
            key = _decode_item(reader)
            key_end = reader.pos
            key_bytes = reader.data[start:key_end]
            if previous_key is not None and key_bytes <= previous_key:
                raise CborError(
                    "map keys are not in strict bytewise lexicographic order"
                )
            previous_key = key_bytes
            if isinstance(key, (bytes, bytearray)):
                key = bytes(key)
            if key in result:
                raise CborError("duplicate map key")
            result[key] = _decode_item(reader)
        return result
    if major == 6:
        raise CborError("tags are not part of TIR schema 0.0.1")
    if major == 7:
        if argument == 20:
            return False
        if argument == 21:
            return True
        if argument == 22:
            return None
        raise CborError("unsupported simple value or floating-point value")
    raise CborError("unsupported CBOR major type")


# ---------------------------------------------------------------------------
# Structural validation of schema v0.0.1
# ---------------------------------------------------------------------------


def _type_kind(value, path, errors):
    if not isinstance(value, dict) or set(value.keys()) != {"kind"}:
        errors.append("%s: type must be an object with only 'kind'" % path)
        return None
    kind = value["kind"]
    if kind not in TYPE_KINDS:
        errors.append("%s: type kind %r is not in the closed set" % (path, kind))
        return None
    return kind


def _check_keys(value, expected, path, errors):
    if not isinstance(value, dict):
        errors.append("%s: expected object" % path)
        return False
    keys = set(value.keys())
    missing = sorted(set(expected) - keys)
    extra = sorted(keys - set(expected))
    if missing:
        errors.append("%s: missing required field(s) %s" % (path, missing))
    if extra:
        errors.append("%s: unknown field(s) %s" % (path, extra))
    return not missing and not extra


def _signature_kinds(value, path, errors):
    if not _check_keys(value, ("params", "result"), path, errors):
        return None
    params = value["params"]
    if not isinstance(params, list):
        errors.append("%s.params: expected array" % path)
        return None
    param_kinds = []
    for index, param in enumerate(params):
        kind = _type_kind(param, "%s.params[%d]" % (path, index), errors)
        if kind is None:
            return None
        param_kinds.append(kind)
    result = _type_kind(value["result"], "%s.result" % path, errors)
    if result is None:
        return None
    return (tuple(param_kinds), result)


def _coverage(value, path, errors):
    if not _check_keys(value, ("capabilities", "effects"), path, errors):
        return
    for field in ("capabilities", "effects"):
        item = value[field]
        if item not in COVERAGE_VALUES:
            errors.append(
                "%s.%s: coverage value %r is not in the closed set" % (path, field, item)
            )


def validate_document(document) -> list:
    """Return a list of structural validation errors for a TIR document."""
    errors = []
    if not _check_keys(
        document,
        ("tir_schema_version", "canonical_form_version", "source_revision", "module"),
        "document",
        errors,
    ):
        return errors
    if document["tir_schema_version"] != TIR_SCHEMA_VERSION:
        errors.append("document.tir_schema_version: unsupported version")
    if document["canonical_form_version"] != CANONICAL_FORM_VERSION:
        errors.append("document.canonical_form_version: unsupported version")
    source_revision = document["source_revision"]
    if not isinstance(source_revision, str) or not source_revision:
        errors.append("document.source_revision: expected non-empty string")
    module = document["module"]
    if not _check_keys(
        module,
        ("module_id", "generation_id", "export_table", "functions"),
        "document.module",
        errors,
    ):
        return errors
    if not isinstance(module["module_id"], str) or not module["module_id"]:
        errors.append("document.module.module_id: expected non-empty string")
    if not isinstance(module["generation_id"], str) or not module["generation_id"]:
        errors.append("document.module.generation_id: expected non-empty string")

    functions = module["functions"]
    functions_by_id = {}
    functions_by_symbol = {}
    if not isinstance(functions, list) or not functions:
        errors.append("document.module.functions: expected non-empty array")
        functions = []
    declared_functions_by_id = {}
    declared_functions_by_symbol = {}
    for candidate in functions:
        if not isinstance(candidate, dict):
            continue
        candidate_id = candidate.get("id")
        if isinstance(candidate_id, str) and candidate_id not in declared_functions_by_id:
            declared_functions_by_id[candidate_id] = candidate
        candidate_symbol = candidate.get("symbol_id")
        if isinstance(candidate_symbol, str) and candidate_symbol not in declared_functions_by_symbol:
            declared_functions_by_symbol[candidate_symbol] = candidate
    for index, function in enumerate(functions):
        path = "document.module.functions[%d]" % index
        if not _check_keys(
            function,
            (
                "id",
                "symbol_id",
                "display_name",
                "visibility",
                "signature",
                "arguments",
                "entry_block",
                "regions",
                "coverage",
            ),
            path,
            errors,
        ):
            continue
        function_id = function["id"]
        if not isinstance(function_id, str) or not FUNCTION_ID_RE.match(function_id):
            errors.append("%s.id: expected f<digits>" % path)
        elif function_id in functions_by_id:
            errors.append("%s.id: duplicate function id %s" % (path, function_id))
        for field in ("symbol_id", "display_name"):
            if not isinstance(function[field], str) or not function[field]:
                errors.append("%s.%s: expected non-empty string" % (path, field))
        if function["visibility"] not in VISIBILITIES:
            errors.append("%s.visibility: value is not in the closed set" % path)
        signature = _signature_kinds(function["signature"], path + ".signature", errors)
        arguments = function["arguments"]
        value_types = {}
        if not isinstance(arguments, list):
            errors.append("%s.arguments: expected array" % path)
            arguments = []
        for arg_index, argument in enumerate(arguments):
            arg_path = "%s.arguments[%d]" % (path, arg_index)
            if not _check_keys(argument, ("id", "type"), arg_path, errors):
                continue
            value_id = argument["id"]
            if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
                errors.append("%s.id: expected v<digits>" % arg_path)
            elif value_id in value_types:
                errors.append("%s.id: duplicate value id %s" % (arg_path, value_id))
            else:
                kind = _type_kind(argument["type"], arg_path + ".type", errors)
                if kind is not None:
                    value_types[value_id] = kind
        if signature is not None and isinstance(arguments, list):
            arg_kinds = tuple(
                value_types.get(arg.get("id")) if isinstance(arg, dict) else None
                for arg in arguments
            )
            if arg_kinds != signature[0]:
                errors.append("%s.arguments: argument types do not match signature params" % path)
        _coverage(function["coverage"], path + ".coverage", errors)

        regions = function["regions"]
        block_ids = set()
        block_records = []
        if not isinstance(regions, list) or not regions:
            errors.append("%s.regions: expected non-empty array" % path)
            regions = []
        region_ids = set()
        for region_index, region in enumerate(regions):
            region_path = "%s.regions[%d]" % (path, region_index)
            if not _check_keys(region, ("id", "kind", "blocks", "coverage"), region_path, errors):
                continue
            region_id = region["id"]
            if not isinstance(region_id, str) or not REGION_ID_RE.match(region_id):
                errors.append("%s.id: expected r<digits>" % region_path)
            elif region_id in region_ids:
                errors.append("%s.id: duplicate region id %s" % (region_path, region_id))
            else:
                region_ids.add(region_id)
            if region["kind"] not in REGION_KINDS:
                errors.append("%s.kind: value is not in the closed set" % region_path)
            _coverage(region["coverage"], region_path + ".coverage", errors)
            blocks = region["blocks"]
            if not isinstance(blocks, list):
                errors.append("%s.blocks: expected array" % region_path)
                blocks = []
            for block_index, block in enumerate(blocks):
                block_path = "%s.blocks[%d]" % (region_path, block_index)
                if not _check_keys(block, ("id", "instructions", "terminator"), block_path, errors):
                    continue
                block_id = block["id"]
                if not isinstance(block_id, str) or not BLOCK_ID_RE.match(block_id):
                    errors.append("%s.id: expected b<digits>" % block_path)
                elif block_id in block_ids:
                    errors.append("%s.id: duplicate block id %s" % (block_path, block_id))
                else:
                    block_ids.add(block_id)
                block_records.append((block_path, block))

        # Collect instruction definitions across the function first.
        instruction_defs = []
        for block_path, block in block_records:
            instructions = block["instructions"]
            if not isinstance(instructions, list):
                errors.append("%s.instructions: expected array" % block_path)
                continue
            for instr_index, instruction in enumerate(instructions):
                instruction_defs.append(
                    ("%s.instructions[%d]" % (block_path, instr_index), instruction)
                )
        for instr_path, instruction in instruction_defs:
            if not isinstance(instruction, dict) or instruction.get("kind") not in INSTRUCTION_KINDS:
                errors.append("%s: instruction kind is not in the closed set" % instr_path)
                continue
            kind = instruction["kind"]
            value_id = instruction.get("id")
            if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
                errors.append("%s.id: expected v<digits>" % instr_path)
                continue
            if value_id in value_types:
                errors.append("%s.id: duplicate value id %s" % (instr_path, value_id))
                continue
            if kind == "const":
                if not _check_keys(instruction, ("kind", "id", "type", "value"), instr_path, errors):
                    continue
                tkind = _type_kind(instruction["type"], instr_path + ".type", errors)
                literal = instruction["value"]
                if tkind == "i64":
                    if isinstance(literal, bool) or not isinstance(literal, int):
                        errors.append("%s.value: expected i64 integer" % instr_path)
                    elif literal < I64_MIN or literal > I64_MAX:
                        errors.append("%s.value: outside the i64 range" % instr_path)
                elif tkind == "bool":
                    if not isinstance(literal, bool):
                        errors.append("%s.value: expected bool" % instr_path)
                elif tkind == "unit":
                    if literal is not None:
                        errors.append("%s.value: unit const value must be null" % instr_path)
                if tkind is not None:
                    value_types[value_id] = tkind
            elif kind == "let":
                if not _check_keys(
                    instruction, ("kind", "id", "name", "type", "value"), instr_path, errors
                ):
                    continue
                tkind = _type_kind(instruction["type"], instr_path + ".type", errors)
                if not isinstance(instruction["name"], str) or not NAME_RE.match(instruction["name"]):
                    errors.append("%s.name: expected identifier" % instr_path)
                if tkind is not None:
                    value_types[value_id] = tkind
            elif kind == "binop":
                if not _check_keys(
                    instruction,
                    ("kind", "id", "op", "operands", "type"),
                    instr_path,
                    errors,
                ):
                    continue
                tkind = _type_kind(instruction["type"], instr_path + ".type", errors)
                op = instruction["op"]
                if op not in BINOP_OPS:
                    errors.append("%s.op: value is not in the closed set" % instr_path)
                elif tkind is not None and BINOP_OPS[op] != tkind:
                    errors.append("%s.type: result type does not match binop %s" % (instr_path, op))
                if not isinstance(instruction["operands"], list) or len(instruction["operands"]) != 2:
                    errors.append("%s.operands: expected two values" % instr_path)
                if tkind is not None:
                    value_types[value_id] = tkind
            elif kind == "call":
                if not _check_keys(
                    instruction,
                    ("kind", "id", "callee", "arguments", "type"),
                    instr_path,
                    errors,
                ):
                    continue
                tkind = _type_kind(instruction["type"], instr_path + ".type", errors)
                callee = instruction["callee"]
                if not isinstance(callee, str) or not FUNCTION_ID_RE.match(callee):
                    errors.append("%s.callee: expected f<digits>" % instr_path)
                elif callee not in declared_functions_by_id:
                    errors.append("%s.callee: unresolved function %s" % (instr_path, callee))
                if not isinstance(instruction["arguments"], list):
                    errors.append("%s.arguments: expected array" % instr_path)
                if tkind is not None:
                    value_types[value_id] = tkind

        # Now check references, typing and terminators.
        def check_ref(value_id, path, expected_kind=None):
            if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
                errors.append("%s: expected v<digits>" % path)
                return None
            if value_id not in value_types:
                errors.append("%s: unresolved value %s" % (path, value_id))
                return None
            kind = value_types[value_id]
            if expected_kind is not None and kind != expected_kind:
                errors.append("%s: value %s has type %s, expected %s" % (path, value_id, kind, expected_kind))
            return kind

        for instr_path, instruction in instruction_defs:
            if not isinstance(instruction, dict):
                continue
            kind = instruction.get("kind")
            if kind == "let":
                if isinstance(instruction.get("value"), str):
                    ref_kind = check_ref(instruction["value"], instr_path + ".value")
                    tkind = instruction.get("type")
                    if isinstance(tkind, dict) and ref_kind is not None:
                        if tkind.get("kind") != ref_kind:
                            errors.append("%s.type: let type does not match its value" % instr_path)
            elif kind == "binop":
                operands = instruction.get("operands")
                if isinstance(operands, list) and len(operands) == 2:
                    for op_index, operand in enumerate(operands):
                        check_ref(operand, "%s.operands[%d]" % (instr_path, op_index), "i64")
            elif kind == "call":
                callee = instruction.get("callee")
                arguments = instruction.get("arguments")
                if isinstance(arguments, list):
                    for arg_index, argument in enumerate(arguments):
                        check_ref(argument, "%s.arguments[%d]" % (instr_path, arg_index))
                callee_function = declared_functions_by_id.get(callee) if isinstance(callee, str) else None
                if callee_function is not None and isinstance(arguments, list):
                    callee_sig = callee_function["signature"] if isinstance(callee_function, dict) else None
                    if isinstance(callee_sig, dict):
                        params = callee_sig.get("params")
                        if isinstance(params, list) and len(params) != len(arguments):
                            errors.append("%s.arguments: arity does not match callee signature" % instr_path)
                        result = callee_sig.get("result")
                        tkind = instruction.get("type")
                        if isinstance(result, dict) and isinstance(tkind, dict):
                            if result.get("kind") != tkind.get("kind"):
                                errors.append("%s.type: call type does not match callee result" % instr_path)

        entry_block = function["entry_block"]
        if not isinstance(entry_block, str) or not BLOCK_ID_RE.match(entry_block):
            errors.append("%s.entry_block: expected b<digits>" % path)
        elif entry_block not in block_ids:
            errors.append("%s.entry_block: unresolved block %s" % (path, entry_block))

        for block_path, block in block_records:
            terminator = block["terminator"]
            tpath = block_path + ".terminator"
            if not isinstance(terminator, dict):
                errors.append("%s: expected object" % tpath)
                continue
            kind = terminator.get("kind")
            if kind not in TERMINATOR_KINDS:
                errors.append("%s.kind: value is not in the closed set" % tpath)
                continue
            if kind == "return":
                if not _check_keys(terminator, ("kind", "value"), tpath, errors):
                    continue
                expected_result = signature[1] if signature is not None else None
                check_ref(terminator["value"], tpath + ".value", expected_result)
            elif kind == "br":
                if not _check_keys(terminator, ("kind", "target"), tpath, errors):
                    continue
                target = terminator["target"]
                if not isinstance(target, str) or target not in block_ids:
                    errors.append("%s.target: unresolved block %r" % (tpath, target))
            elif kind == "cond_br":
                if not _check_keys(
                    terminator, ("kind", "cond", "then_block", "else_block"), tpath, errors
                ):
                    continue
                check_ref(terminator["cond"], tpath + ".cond", "bool")
                for field in ("then_block", "else_block"):
                    target = terminator[field]
                    if not isinstance(target, str) or target not in block_ids:
                        errors.append("%s.%s: unresolved block %r" % (tpath, field, target))
            else:
                if not _check_keys(terminator, ("kind",), tpath, errors):
                    continue

        if isinstance(function_id, str) and FUNCTION_ID_RE.match(function_id):
            functions_by_id[function_id] = function
        symbol_id = function.get("symbol_id")
        if isinstance(symbol_id, str) and symbol_id:
            if symbol_id in functions_by_symbol:
                errors.append("%s.symbol_id: duplicate symbol id %s" % (path, symbol_id))
            else:
                functions_by_symbol[symbol_id] = function

    export_table = module["export_table"]
    if _check_keys(export_table, ("schema_version", "exports"), "document.module.export_table", errors):
        if export_table["schema_version"] != TIR_SCHEMA_VERSION:
            errors.append("document.module.export_table.schema_version: unsupported version")
        exports = export_table["exports"]
        if not isinstance(exports, list):
            errors.append("document.module.export_table.exports: expected array")
            exports = []
        export_names = set()
        for index, entry in enumerate(exports):
            path = "document.module.export_table.exports[%d]" % index
            if not _check_keys(entry, ("symbol_id", "export_name", "signature"), path, errors):
                continue
            symbol_id = entry["symbol_id"]
            export_name = entry["export_name"]
            if not isinstance(export_name, str) or not export_name:
                errors.append("%s.export_name: expected non-empty string" % path)
            elif export_name in export_names:
                errors.append("%s.export_name: duplicate export name %s" % (path, export_name))
            else:
                export_names.add(export_name)
            export_sig = _signature_kinds(entry["signature"], path + ".signature", errors)
            function = declared_functions_by_symbol.get(symbol_id)
            if not isinstance(symbol_id, str):
                errors.append("%s.symbol_id: expected string" % path)
            elif function is None:
                errors.append("%s.symbol_id: unresolved symbol %s" % (path, symbol_id))
            else:
                function_sig = function.get("signature")
                if export_sig is not None and isinstance(function_sig, dict):
                    params = function_sig.get("params")
                    result = function_sig.get("result")
                    if isinstance(params, list) and isinstance(result, dict):
                        function_kinds = (
                            tuple(p.get("kind") if isinstance(p, dict) else None for p in params),
                            result.get("kind"),
                        )
                        if export_sig != function_kinds:
                            errors.append(
                                "%s.signature: export signature does not match function signature" % path
                            )
    return errors


# ---------------------------------------------------------------------------
# TIR hash input formula (DR-ARCH-D01, THEMIS-TIR-SCHEMA-001 section 3)
# ---------------------------------------------------------------------------


def length_prefix(value: str) -> bytes:
    if not isinstance(value, str):
        raise CanonicalizationError("length-prefixed field is not a string")
    raw = value.encode("utf-8")
    if len(raw) > 2 ** 32 - 1:
        raise CanonicalizationError("length-prefixed field is too long")
    return len(raw).to_bytes(4, "big") + raw


def tir_hash_preimage(document) -> bytes:
    """Return the exact tir_hash input bytes of a validated TIR document."""
    cbor_bytes = cbor_encode(document)
    return b"".join(
        [
            DOMAIN_TAG,
            length_prefix(document["tir_schema_version"]),
            length_prefix(document["canonical_form_version"]),
            length_prefix(document["source_revision"]),
            cbor_bytes,
        ]
    )


def digest_for_algorithm(preimage: bytes, algorithm: str) -> str:
    if algorithm == "sha-256":
        return hashlib.sha256(preimage).hexdigest()
    if algorithm == "blake3":
        raise CanonicalizationError(
            "hash_algorithm 'blake3' is allowed by the schema but is not "
            "implemented by this standard-library reference tool"
        )
    raise CanonicalizationError("unsupported hash_algorithm %r" % algorithm)


def tir_hash_record(document, algorithm: str = DEFAULT_HASH_ALGORITHM) -> dict:
    preimage = tir_hash_preimage(document)
    return {
        "canonicalization_version": document["canonical_form_version"],
        "hash_algorithm": algorithm,
        "digest": digest_for_algorithm(preimage, algorithm),
    }


# ---------------------------------------------------------------------------
# Document pipeline
# ---------------------------------------------------------------------------


def load_tir_file(path: str):
    """Read a TIR JSON file and return its parsed, validated value."""
    with open(path, "rb") as handle:
        data = handle.read()
    document = parse_json_strict(data)
    errors = validate_document(document)
    if errors:
        raise ValidationError("; ".join(errors))
    canonical = canonical_json(document)
    if canonical != data:
        raise CanonicalizationError(
            "file is not in canonical JCS form; expected %d canonical bytes"
            % len(canonical)
        )
    return document


def hash_file(path: str) -> dict:
    return tir_hash_record(load_tir_file(path))


# ---------------------------------------------------------------------------
# Commands
# ---------------------------------------------------------------------------


def command_hash(arguments: list) -> int:
    if len(arguments) != 1:
        print("usage: tir_ref.py hash <file.json>", file=sys.stderr)
        return 2
    try:
        record = hash_file(arguments[0])
    except (OSError, CanonicalizationError, ValidationError) as exc:
        print("ERROR: %s" % exc, file=sys.stderr)
        return 1
    print(json.dumps(record, sort_keys=True, separators=(",", ":")))
    return 0


def command_validate(arguments: list) -> int:
    if len(arguments) != 1:
        print("usage: tir_ref.py validate <file.json>", file=sys.stderr)
        return 2
    try:
        load_tir_file(arguments[0])
    except (OSError, CanonicalizationError, ValidationError) as exc:
        print("INVALID: %s" % exc)
        return 1
    print("VALID")
    return 0


def command_verify_dir(arguments: list) -> int:
    if len(arguments) != 1:
        print("usage: tir_ref.py verify-dir <fixture-dir>", file=sys.stderr)
        return 2
    directory = arguments[0]
    expected_path = os.path.join(directory, "expected-tir-hashes.json")
    try:
        with open(expected_path, "rb") as handle:
            expected = parse_json_strict(handle.read())
    except (OSError, CanonicalizationError) as exc:
        print("ERROR: cannot read expected hashes: %s" % exc, file=sys.stderr)
        return 1
    if not isinstance(expected, dict) or "fixtures" not in expected:
        print("ERROR: expected-tir-hashes.json has no fixtures map", file=sys.stderr)
        return 1
    if expected.get("tir_schema_version") != TIR_SCHEMA_VERSION:
        print("ERROR: expected-tir-hashes.json has an unsupported schema version", file=sys.stderr)
        return 1
    fixtures = expected["fixtures"]
    if not isinstance(fixtures, dict):
        print("ERROR: fixtures entry is not an object", file=sys.stderr)
        return 1
    failures = []
    verified = 0
    negative_rejected = 0
    listed = set(fixtures.keys())
    on_disk = sorted(
        name
        for name in os.listdir(directory)
        if name.startswith("TIR-") and name.endswith(".json")
    )
    for name in on_disk:
        path = os.path.join(directory, name)
        if name.startswith("TIR-N"):
            if name in listed:
                failures.append("%s: negative fixture must not have an expected digest" % name)
            try:
                load_tir_file(path)
            except (CanonicalizationError, ValidationError):
                negative_rejected += 1
            except OSError as exc:
                failures.append("%s: %s" % (name, exc))
            else:
                failures.append("%s: negative fixture was accepted" % name)
            continue
        if name not in listed:
            failures.append("%s: missing from expected-tir-hashes.json" % name)
            continue
        try:
            document = load_tir_file(path)
        except (CanonicalizationError, ValidationError) as exc:
            failures.append("%s: %s" % (name, exc))
            continue
        # Same-version round trip: canonical CBOR decode and re-encode.
        try:
            cbor_bytes = cbor_encode(document)
            if cbor_encode(cbor_decode(cbor_bytes)) != cbor_bytes:
                failures.append("%s: CBOR round trip changed the bytes" % name)
                continue
        except CborError as exc:
            failures.append("%s: CBOR round trip failed: %s" % (name, exc))
            continue
        record = tir_hash_record(document)
        if record != fixtures[name]:
            failures.append(
                "%s: digest record mismatch: expected %s, computed %s"
                % (name, json.dumps(fixtures[name], sort_keys=True), json.dumps(record, sort_keys=True))
            )
            continue
        verified += 1
        print("OK %s %s %s" % (name, record["hash_algorithm"], record["digest"]))
    for name in sorted(listed - set(on_disk)):
        failures.append("%s: listed in expected-tir-hashes.json but not on disk" % name)
    for failure in failures:
        print("FAIL %s" % failure)
    print(
        "verify-dir: %d fixtures verified, %d negative fixtures rejected, %d failures"
        % (verified, negative_rejected, len(failures))
    )
    return 0 if not failures else 1


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------


def _sample_document():
    return {
        "tir_schema_version": "0.0.1",
        "canonical_form_version": "0.0.1",
        "source_revision": "fixture:self-test",
        "module": {
            "module_id": "m.self.test",
            "generation_id": "gen-0000",
            "export_table": {"schema_version": "0.0.1", "exports": []},
            "functions": [
                {
                    "id": "f0",
                    "symbol_id": "sym.self.main",
                    "display_name": "main",
                    "visibility": "public",
                    "signature": {
                        "params": [{"kind": "i64"}],
                        "result": {"kind": "i64"},
                    },
                    "arguments": [{"id": "v0", "type": {"kind": "i64"}}],
                    "entry_block": "b0",
                    "regions": [
                        {
                            "id": "r0",
                            "kind": "function_body",
                            "blocks": [
                                {
                                    "id": "b0",
                                    "instructions": [
                                        {
                                            "kind": "const",
                                            "id": "v1",
                                            "type": {"kind": "i64"},
                                            "value": 0,
                                        }
                                    ],
                                    "terminator": {"kind": "return", "value": "v1"},
                                }
                            ],
                            "coverage": {"effects": "absent", "capabilities": "absent"},
                        }
                    ],
                    "coverage": {"effects": "absent", "capabilities": "absent"},
                }
            ],
        },
    }


def run_self_test() -> int:
    failures = []
    passed = 0

    def expect(name, condition):
        nonlocal passed
        if condition:
            passed += 1
        else:
            failures.append(name)

    # Case 1: canonical JSON key order and string rules (RFC 8785).
    expect(
        "jcs-key-order",
        canonical_json({"b": 1, "a": {"z": True, "y": None}})
        == b'{"a":{"y":null,"z":true},"b":1}',
    )
    expect(
        "jcs-utf16-key-order",
        canonical_json({"a": 1, "A": 2, "b": 3}) == b'{"A":2,"a":1,"b":3}',
    )
    # RFC 8785 sorts keys by UTF-16 code units: U+1F600 (D83D DE00) < U+FFFF.
    expect(
        "jcs-utf16-surrogate-order",
        canonical_json({"\uffff": 1, "\U0001f600": 2})
        == "{\"\U0001f600\":2,\"\uffff\":1}".encode("utf-8"),
    )
    expect(
        "jcs-string-escapes",
        canonical_json({"s": "q\"b\\c\n\u0001\u00e9"})
        == '{"s":"q\\"b\\\\c\\n\\u0001\u00e9"}'.encode("utf-8"),
    )
    expect(
        "jcs-no-whitespace",
        canonical_json([1, 2, {"k": [True, False]}]) == b'[1,2,{"k":[true,false]}]',
    )
    try:
        canonical_json({"k": 1.5})
        expect("jcs-float-rejected", False)
    except CanonicalizationError:
        expect("jcs-float-rejected", True)

    # Case 2: number rule (integers only, i64 range, duplicate key rejection).
    expect("number-zero", canonical_json(0) == b"0")
    expect("number-negative", canonical_json(-1) == b"-1")
    expect("number-i64-min", canonical_json(I64_MIN) == b"-9223372036854775808")
    expect("number-i64-max", canonical_json(I64_MAX) == b"9223372036854775807")
    try:
        parse_json_strict(b'{"a":1.0}')
        expect("number-float-literal-rejected", False)
    except CanonicalizationError:
        expect("number-float-literal-rejected", True)
    try:
        parse_json_strict(b'{"a":1,"a":2}')
        expect("duplicate-key-rejected", False)
    except CanonicalizationError:
        expect("duplicate-key-rejected", True)
    try:
        parse_json_strict(b'{"a":NaN}')
        expect("nan-rejected", False)
    except CanonicalizationError:
        expect("nan-rejected", True)
    document = _sample_document()
    document["module"]["functions"][0]["regions"][0]["blocks"][0]["instructions"][0]["value"] = I64_MAX + 1
    expect("i64-range-enforced", bool(validate_document(document)))

    # Case 3: deterministic CBOR encoding, preferred forms and strict decode.
    vectors = [
        (0, "00"),
        (23, "17"),
        (24, "1818"),
        (255, "18ff"),
        (256, "190100"),
        (65536, "1a00010000"),
        (2 ** 32, "1b0000000100000000"),
        (-1, "20"),
        (-24, "37"),
        (-25, "3818"),
        (True, "f5"),
        (False, "f4"),
        (None, "f6"),
        ("", "60"),
        ("a", "6161"),
        (b"\x01\x02", "420102"),
        ([1, 2], "820102"),
        ({"b": 1, "a": 2}, "a2616102616201"),
        ({"a": 3, "b": 1, "aa": 2}, "a361610361620162616102"),
    ]
    for value, expected_hex in vectors:
        actual = cbor_encode(value)
        expect(
            "cbor-vector-%s" % expected_hex,
            actual.hex() == expected_hex and cbor_decode(actual) == value,
        )
    expect(
        "cbor-round-trip-nested",
        cbor_encode(cbor_decode(cbor_encode(_sample_document())))
        == cbor_encode(_sample_document()),
    )
    try:
        cbor_decode(bytes.fromhex("a2616101616102"))
        expect("cbor-duplicate-key-rejected", False)
    except CborError:
        expect("cbor-duplicate-key-rejected", True)
    try:
        cbor_decode(bytes.fromhex("a2616201616102"))
        expect("cbor-unsorted-map-rejected", False)
    except CborError:
        expect("cbor-unsorted-map-rejected", True)
    try:
        cbor_decode(bytes.fromhex("1817"))
        expect("cbor-non-preferred-rejected", False)
    except CborError:
        expect("cbor-non-preferred-rejected", True)
    try:
        cbor_decode(bytes.fromhex("9f01ff"))
        expect("cbor-indefinite-rejected", False)
    except CborError:
        expect("cbor-indefinite-rejected", True)
    try:
        cbor_encode(1.5)
        expect("cbor-float-rejected", False)
    except CborError:
        expect("cbor-float-rejected", True)

    # Case 4: hash prefix formula and version-bound digest record.
    sample = _sample_document()
    preimage = tir_hash_preimage(sample)
    manual = (
        b"themis-tir-hash-v0"
        + b"\x00\x00\x00\x050.0.1"
        + b"\x00\x00\x00\x050.0.1"
        + b"\x00\x00\x00\x11fixture:self-test"
        + cbor_encode(sample)
    )
    expect("hash-prefix-layout", preimage == manual)
    expect("hash-domain-tag-length", len(DOMAIN_TAG) == 18)
    expect("hash-length-prefix-u32be", length_prefix("ab") == b"\x00\x00\x00\x02ab")
    record = tir_hash_record(sample)
    expect(
        "hash-record-shape",
        sorted(record.keys()) == ["canonicalization_version", "digest", "hash_algorithm"],
    )
    expect("hash-record-default-algorithm", record["hash_algorithm"] == "sha-256")
    expect(
        "hash-digest-hex",
        len(record["digest"]) == 64
        and all(ch in "0123456789abcdef" for ch in record["digest"]),
    )
    expect(
        "hash-digest-value",
        record["digest"] == hashlib.sha256(manual).hexdigest(),
    )
    changed = _sample_document()
    changed["tir_schema_version"] = "0.0.2"
    expect(
        "hash-version-bound",
        tir_hash_record(changed)["digest"] != record["digest"],
    )
    changed = _sample_document()
    changed["source_revision"] = "fixture:self-test-2"
    expect(
        "hash-source-revision-bound",
        tir_hash_record(changed)["digest"] != record["digest"],
    )
    try:
        tir_hash_record(sample, "md5")
        expect("hash-unknown-algorithm-rejected", False)
    except CanonicalizationError:
        expect("hash-unknown-algorithm-rejected", True)

    # Case 5: structural validation of the closed-world schema.
    expect("validate-sample-ok", validate_document(_sample_document()) == [])
    broken = _sample_document()
    broken["module"]["functions"][0]["coverage"]["effects"] = "probably"
    expect("validate-coverage-closed-set", bool(validate_document(broken)))
    broken = _sample_document()
    broken["module"]["functions"][0]["unknown_field"] = 1
    expect("validate-closed-world", bool(validate_document(broken)))
    broken = _sample_document()
    del broken["tir_schema_version"]
    expect("validate-required-version", bool(validate_document(broken)))
    broken = _sample_document()
    broken["module"]["functions"][0]["entry_block"] = "b9"
    expect("validate-block-reference", bool(validate_document(broken)))
    broken = _sample_document()
    del broken["module"]["functions"][0]["regions"][0]["coverage"]
    expect("validate-coverage-presence", bool(validate_document(broken)))

    print("self-test: %d passed, %d failed" % (passed, len(failures)))
    for failure in failures:
        print("FAIL %s" % failure)
    return 0 if not failures else 1


def main(argv: list) -> int:
    if "--self-test" in argv:
        return run_self_test()
    if not argv:
        print(__doc__.strip().splitlines()[0])
        print("usage: tir_ref.py {hash <file> | validate <file> | verify-dir <dir> | --self-test}")
        return 2
    command = argv[0]
    if command == "hash":
        return command_hash(argv[1:])
    if command == "validate":
        return command_validate(argv[1:])
    if command == "verify-dir":
        return command_verify_dir(argv[1:])
    print("unknown command: %s" % command, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
