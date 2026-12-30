#!/usr/bin/env python3
"""Reference canonicalizer and TIR hash tool for the TIR schema v0.0.5.

The tool is part of the TIR schema companion artifact
THEMIS-TIR-SCHEMA-001 (spec/tir/themis-tir-schema.md). It uses the Python
standard library only and implements:

  * the canonical JSON review projection under RFC 8785 (JCS);
  * deterministic CBOR for the hashed form under RFC 8949 section 4.2.1
    (preferred serialization, definite lengths, bytewise lexicographic
    map key ordering, duplicate keys rejected at decode);
  * the tir_hash input formula of DR-ARCH-D01;
  * the closed-world structural validation of schema v0.0.5 mirrored by
    spec/tir/themis-tir-schema.schema.json, including types, declarations,
    metadata (compile-time budgets and monomorphization caps), the closed
    instruction set, the switch terminator with record patterns, nested
    patterns, scrutinee_field and block parameters.

Usage from the repository root:

  python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-01.json
  python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-01.json
  python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
  python3 scripts/tir_ref.py --self-test
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
import sys

TIR_SCHEMA_VERSION = "0.0.5"
CANONICAL_FORM_VERSION = "0.0.5"
DEFAULT_HASH_ALGORITHM = "sha-256"
ALLOWED_HASH_ALGORITHMS = ("sha-256", "blake3")
DOMAIN_TAG = b"themis-tir-hash-v0"

I64_MIN = -(2 ** 63)
I64_MAX = 2 ** 63 - 1
U64_MAX = 2 ** 64 - 1

VALUE_ID_RE = re.compile(r"^v[0-9]+$")
BLOCK_ID_RE = re.compile(r"^b[0-9]+$")
REGION_ID_RE = re.compile(r"^r[0-9]+$")
FUNCTION_ID_RE = re.compile(r"^f[0-9]+$")
IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
F64_RE = re.compile(r"^-?(0|[1-9][0-9]*)(\.[0-9]+)?$")
HEX_RE = re.compile(r"^(?:[0-9a-f]{2})*$")

TYPE_KINDS = frozenset(
    {
        "i64",
        "bool",
        "unit",
        "f64",
        "text",
        "bytes",
        "allocator",
        "record",
        "enum",
        "tuple",
        "array",
        "slice",
        "linear",
        "atomic",
        "borrow",
        "fn",
        "param",
    }
)
SCALAR_TYPE_KINDS = frozenset({"i64", "bool", "unit", "f64", "text", "bytes", "allocator"})
CONST_VALUE_TYPE_KINDS = frozenset({"i64", "bool", "unit", "f64", "text", "bytes"})
COVERAGE_VALUES = frozenset({"absent", "present", "incomplete"})
VISIBILITIES = frozenset({"public", "private"})
REGION_KINDS = frozenset({"function_body", "loop_body", "branch", "scope", "region_alloc"})
DECLARATION_KINDS = frozenset(
    {"record", "enum", "trait", "impl", "capability", "grant", "const", "fn"}
)
EXPORT_KINDS = frozenset({"fn", "capability", "const"})
SOURCE_KINDS = frozenset({"default", "build_profile"})
BUDGET_KINDS = ("recursion_depth", "type_length", "const_eval_fuel")
CAP_KINDS = (
    "instantiation_depth",
    "specializations_per_item",
    "code_size_bytes",
    "build_time_seconds",
)
TIERS = frozenset({"seq", "relaxed"})
ARGUMENT_MODIFIERS = frozenset({"move", "allocator", "grant"})
PATTERN_KINDS = frozenset({"variant", "int", "text", "bool", "wildcard", "ident", "record"})
NESTED_PATTERN_KINDS = frozenset(
    {"wildcard", "ident", "int", "text", "bool", "variant", "record"}
)
UNSUPPORTED_CONSTRUCTS = frozenset({"load", "unload"})
BINOP_OPS = frozenset(
    {
        "add",
        "sub",
        "mul",
        "div",
        "rem",
        "eq",
        "ne",
        "lt",
        "le",
        "gt",
        "ge",
        "and",
        "or",
    }
)
ARITH_NUMERIC_OPS = frozenset({"add", "sub", "mul", "div"})
EQUALS_OPS = frozenset({"eq", "ne"})
ORDER_OPS = frozenset({"lt", "le", "gt", "ge"})
LOGICAL_OPS = frozenset({"and", "or"})
TERMINATOR_KINDS = frozenset({"return", "br", "cond_br", "switch", "unreachable"})
INSTRUCTION_KINDS = frozenset(
    {
        "const",
        "let",
        "binop",
        "call",
        "const_ref",
        "unary",
        "tuple",
        "record_literal",
        "variant",
        "field",
        "array_literal",
        "borrow",
        "atomic",
        "move",
        "load_atomic",
        "store_atomic",
        "cas",
        "dispatch",
        "region_alloc",
        "variant_payload",
        "scrutinee_field",
        "unsupported_construct",
    }
)


class CanonicalizationError(Exception):
    """A document cannot be represented in canonical form."""


class ValidationError(Exception):
    """A document violates the closed-world schema of v0.0.5."""


class CborError(Exception):
    """A CBOR encoding or decoding error."""


def _is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


# ---------------------------------------------------------------------------
# Canonical JSON (RFC 8785 JCS) for TIR schema v0.0.2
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
    """Return the JCS canonical bytes of a TIR v0.0.2 review projection.

    Floats are never JSON numbers in v0.0.2: a Float value is a canonical
    decimal string, so any JSON floating-point literal is rejected.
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
            "floating-point numbers are not JSON numbers in TIR schema 0.0.2; "
            "Float values are canonical decimal strings"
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
        "floating-point literal %r is not valid in TIR schema 0.0.2; "
        "Float values are canonical decimal strings" % token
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
        raise CborError("floating-point values are never JSON numbers in TIR schema 0.0.2")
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
                raise CborError("map keys are not in strict bytewise lexicographic order")
            previous_key = key_bytes
            if isinstance(key, (bytes, bytearray)):
                key = bytes(key)
            if key in result:
                raise CborError("duplicate map key")
            result[key] = _decode_item(reader)
        return result
    if major == 6:
        raise CborError("tags are not part of TIR schema 0.0.2")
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
# Type helpers
# ---------------------------------------------------------------------------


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


def _check_optional_keys(value, required, optional, path, errors):
    if not isinstance(value, dict):
        errors.append("%s: expected object" % path)
        return False
    keys = set(value.keys())
    missing = sorted(set(required) - keys)
    extra = sorted(keys - (set(required) | set(optional)))
    if missing:
        errors.append("%s: missing required field(s) %s" % (path, missing))
    if extra:
        errors.append("%s: unknown field(s) %s" % (path, extra))
    return not missing and not extra


def _is_ident(value) -> bool:
    return isinstance(value, str) and bool(IDENT_RE.match(value))


def validate_type(value, path, errors, records=None):
    """Validate one type object of the closed-world model; return it or None.

    ``records`` maps declared record names to their declaration objects so
    that a record type alias (name + args) resolves and its structural fields
    agree with the substituted declaration fields.
    """
    if not isinstance(value, dict):
        errors.append("%s: type must be an object" % path)
        return None
    kind = value.get("kind")
    if not isinstance(kind, str) or kind not in TYPE_KINDS:
        errors.append("%s: type kind %r is not in the closed set" % (path, kind))
        return None
    if kind in SCALAR_TYPE_KINDS:
        _check_keys(value, ("kind",), path, errors)
        return value
    if kind == "record":
        if not _check_optional_keys(value, ("kind", "fields"), ("name", "args"), path, errors):
            return value
        has_name = "name" in value
        has_args = "args" in value
        if has_name != has_args:
            errors.append(
                "%s: record alias fields name and args must be present together or absent together"
                % path
            )
        alias_name = value.get("name") if has_name else None
        alias_args = value.get("args") if has_args else None
        if has_name and not _is_ident(alias_name):
            errors.append("%s.name: expected identifier" % path)
            alias_name = None
        if has_args:
            if not isinstance(alias_args, list):
                errors.append("%s.args: expected array" % path)
                alias_args = None
            else:
                for index, arg in enumerate(alias_args):
                    validate_type(arg, "%s.args[%d]" % (path, index), errors, records)
        fields = value["fields"]
        fields_ok = True
        if not isinstance(fields, list) or not fields:
            errors.append("%s.fields: expected non-empty array" % path)
            fields_ok = False
        else:
            names = set()
            for index, field in enumerate(fields):
                fpath = "%s.fields[%d]" % (path, index)
                if not _check_keys(field, ("name", "type"), fpath, errors):
                    fields_ok = False
                    continue
                if not _is_ident(field["name"]):
                    errors.append("%s.name: expected identifier" % fpath)
                elif field["name"] in names:
                    errors.append("%s.name: duplicate field name %s" % (fpath, field["name"]))
                else:
                    names.add(field["name"])
                validate_type(field["type"], fpath + ".type", errors, records)
        if alias_name is not None and alias_args is not None and records is not None:
            decl = records.get(alias_name)
            if decl is None:
                errors.append(
                    "%s.name: unresolved record declaration %r" % (path, alias_name)
                )
            else:
                generic_names = [
                    p["name"]
                    for p in decl.get("generic_params", [])
                    if isinstance(p, dict) and isinstance(p.get("name"), str)
                ]
                if len(generic_names) != len(alias_args):
                    errors.append(
                        "%s.args: record alias argument count does not match record generic parameters"
                        % path
                    )
                elif fields_ok:
                    mapping = dict(zip(generic_names, alias_args))
                    decl_fields = decl.get("fields")
                    expected_fields = None
                    if isinstance(decl_fields, list):
                        expected_fields = [
                            {
                                "name": f.get("name"),
                                "type": substitute_type(f.get("type"), mapping),
                            }
                            for f in decl_fields
                            if isinstance(f, dict)
                        ]
                    if expected_fields is None or not _record_fields_equal(
                        fields, expected_fields
                    ):
                        errors.append(
                            "%s.fields: record alias structural fields do not match record declaration %s"
                            % (path, alias_name)
                        )
        return value
    if kind == "enum":
        if not _check_keys(value, ("kind", "name", "args"), path, errors):
            return value
        if not _is_ident(value["name"]):
            errors.append("%s.name: expected identifier" % path)
        if not isinstance(value["args"], list):
            errors.append("%s.args: expected array" % path)
        else:
            for index, arg in enumerate(value["args"]):
                validate_type(arg, "%s.args[%d]" % (path, index), errors, records)
        return value
    if kind == "tuple":
        if not _check_keys(value, ("kind", "elements"), path, errors):
            return value
        elements = value["elements"]
        if not isinstance(elements, list) or not elements:
            errors.append("%s.elements: expected non-empty array" % path)
            return value
        for index, element in enumerate(elements):
            validate_type(element, "%s.elements[%d]" % (path, index), errors, records)
        return value
    if kind == "array":
        if not _check_keys(value, ("kind", "element", "size"), path, errors):
            return value
        validate_type(value["element"], path + ".element", errors, records)
        size = value["size"]
        if not _is_int(size) or size < 1 or size > U64_MAX:
            errors.append("%s.size: expected integer in [1, 2^64 - 1]" % path)
        return value
    if kind in ("slice", "linear", "atomic"):
        if not _check_keys(value, ("kind", "element"), path, errors):
            return value
        validate_type(value["element"], path + ".element", errors, records)
        return value
    if kind == "borrow":
        if not _check_keys(value, ("kind", "region", "mutable", "target"), path, errors):
            return value
        if not _is_ident(value["region"]):
            errors.append("%s.region: expected identifier" % path)
        if not isinstance(value["mutable"], bool):
            errors.append("%s.mutable: expected boolean" % path)
        validate_type(value["target"], path + ".target", errors, records)
        return value
    if kind == "fn":
        if not _check_keys(value, ("kind", "params", "result"), path, errors):
            return value
        params = value["params"]
        if not isinstance(params, list):
            errors.append("%s.params: expected array" % path)
        else:
            for index, param in enumerate(params):
                validate_type(param, "%s.params[%d]" % (path, index), errors, records)
        validate_type(value["result"], path + ".result", errors, records)
        return value
    if kind == "param":
        if not _check_keys(value, ("kind", "name"), path, errors):
            return value
        if not _is_ident(value["name"]):
            errors.append("%s.name: expected identifier" % path)
        return value
    errors.append("%s: unhandled type kind %r" % (path, kind))
    return None


def _strip_record_alias(value):
    """Return a copy of a type object with record alias annotations removed.

    The structural ``fields`` of a record type stay the authority of type
    equality; optional ``name`` and ``args`` are printing annotations only.
    """
    if isinstance(value, dict):
        out = {}
        for key, item in value.items():
            if value.get("kind") == "record" and key in ("name", "args"):
                continue
            out[key] = _strip_record_alias(item)
        return out
    if isinstance(value, list):
        return [_strip_record_alias(item) for item in value]
    return value


def types_equal(a, b) -> bool:
    return _strip_record_alias(a) == _strip_record_alias(b)


def _record_fields_equal(a, b) -> bool:
    if not isinstance(a, list) or not isinstance(b, list) or len(a) != len(b):
        return False
    for left, right in zip(a, b):
        if not isinstance(left, dict) or not isinstance(right, dict):
            return False
        if left.get("name") != right.get("name"):
            return False
        if not types_equal(left.get("type"), right.get("type")):
            return False
    return True


def _signatures_equal(a, b) -> bool:
    if not isinstance(a, tuple) or not isinstance(b, tuple):
        return False
    params_a, result_a = a
    params_b, result_b = b
    if len(params_a) != len(params_b):
        return False
    for left, right in zip(params_a, params_b):
        if not types_equal(left, right):
            return False
    return types_equal(result_a, result_b)


def validate_pattern(pattern, expected_type, path, errors, records, enums_by_name):
    """Validate a nested switch sub-pattern object of schema v0.0.5.

    Returns True when the pattern is irrefutable, False when it is refutable
    and None when it is structurally invalid.
    """
    if not isinstance(pattern, dict):
        errors.append("%s: pattern must be an object" % path)
        return None
    kind = pattern.get("kind")
    if not isinstance(kind, str) or kind not in NESTED_PATTERN_KINDS:
        errors.append("%s.kind: nested pattern kind %r is not in the closed set" % (path, kind))
        return None
    if kind == "wildcard":
        if not _check_keys(pattern, ("kind",), path, errors):
            return None
        return True
    if kind == "ident":
        if not _check_keys(pattern, ("kind", "name"), path, errors):
            return None
        if not _is_ident(pattern["name"]):
            errors.append("%s.name: expected identifier" % path)
            return None
        return True
    if kind in ("int", "text", "bool"):
        if not _check_keys(pattern, ("kind", "value"), path, errors):
            return None
        value = pattern["value"]
        if kind == "int":
            if not _is_int(value) or value < I64_MIN or value > I64_MAX:
                errors.append("%s.value: expected i64 integer" % path)
            if expected_type is not None and (
                not isinstance(expected_type, dict) or expected_type.get("kind") != "i64"
            ):
                errors.append("%s: int pattern requires an i64 value type" % path)
        elif kind == "text":
            if not isinstance(value, str):
                errors.append("%s.value: expected text string" % path)
            if expected_type is not None and (
                not isinstance(expected_type, dict) or expected_type.get("kind") != "text"
            ):
                errors.append("%s: text pattern requires a text value type" % path)
        else:
            if not isinstance(value, bool):
                errors.append("%s.value: expected bool" % path)
            if expected_type is not None and (
                not isinstance(expected_type, dict) or expected_type.get("kind") != "bool"
            ):
                errors.append("%s: bool pattern requires a bool value type" % path)
        return False
    if kind == "variant":
        if not _check_keys(
            pattern, ("kind", "variant", "payload_count", "payload"), path, errors
        ):
            return None
        variant_name = pattern["variant"]
        if not _is_ident(variant_name):
            errors.append("%s.variant: expected identifier" % path)
            return None
        payload_count = pattern["payload_count"]
        payload = pattern["payload"]
        if not _is_int(payload_count) or payload_count < 0:
            errors.append("%s.payload_count: expected non-negative integer" % path)
        if not isinstance(payload, list):
            errors.append("%s.payload: expected array" % path)
            payload = []
        if expected_type is not None:
            if not isinstance(expected_type, dict) or expected_type.get("kind") != "enum":
                errors.append("%s: variant pattern requires an enum value type" % path)
                return False
            enum_name = expected_type.get("name")
            decl = enums_by_name.get(enum_name)
            if decl is None:
                errors.append("%s: unresolved enum %r" % (path, enum_name))
                return False
            variant = None
            for candidate in decl.get("variants", []):
                if isinstance(candidate, dict) and candidate.get("name") == variant_name:
                    variant = candidate
                    break
            if variant is None:
                errors.append("%s.variant: unresolved variant %r" % (path, variant_name))
                return False
            variant_payload = variant.get("payload", [])
            if _is_int(payload_count) and payload_count != len(variant_payload):
                errors.append(
                    "%s.payload_count: does not match variant payload arity" % path
                )
            if len(payload) != len(variant_payload):
                errors.append("%s.payload: count does not match variant payload" % path)
            generic_names = [
                p["name"]
                for p in decl.get("generic_params", [])
                if isinstance(p, dict) and isinstance(p.get("name"), str)
            ]
            type_args = expected_type.get("args", [])
            if len(generic_names) != len(type_args):
                errors.append(
                    "%s: enum type argument count does not match enum generic parameters" % path
                )
            else:
                mapping = dict(zip(generic_names, type_args))
                for index, item in enumerate(payload):
                    item_type = (
                        substitute_type(variant_payload[index], mapping)
                        if index < len(variant_payload)
                        else None
                    )
                    validate_pattern(
                        item,
                        item_type,
                        "%s.payload[%d]" % (path, index),
                        errors,
                        records,
                        enums_by_name,
                    )
        return False
    # kind == "record"
    if not _check_keys(pattern, ("kind", "record_name", "fields"), path, errors):
        return None
    record_name = pattern["record_name"]
    if not _is_ident(record_name):
        errors.append("%s.record_name: expected identifier" % path)
    elif records is not None and record_name not in records:
        errors.append("%s.record_name: unresolved record declaration %r" % (path, record_name))
    fields = pattern["fields"]
    if not isinstance(fields, list) or not fields:
        errors.append("%s.fields: expected non-empty array" % path)
        return None
    irrefutable = True
    seen = set()
    for index, field in enumerate(fields):
        fpath = "%s.fields[%d]" % (path, index)
        if not _check_keys(field, ("name", "pattern"), fpath, errors):
            irrefutable = False
            continue
        field_name = field["name"]
        if not _is_ident(field_name):
            errors.append("%s.name: expected identifier" % fpath)
            irrefutable = False
            continue
        if field_name in seen:
            errors.append("%s.name: duplicate field pattern %s" % (fpath, field_name))
            irrefutable = False
            continue
        seen.add(field_name)
        field_type = None
        if expected_type is not None:
            if not isinstance(expected_type, dict) or expected_type.get("kind") != "record":
                errors.append("%s: record pattern requires a record value type" % path)
            else:
                for candidate in expected_type.get("fields", []):
                    if isinstance(candidate, dict) and candidate.get("name") == field_name:
                        field_type = candidate.get("type")
                        break
                if field_type is None:
                    errors.append(
                        "%s.name: field %r does not exist in the record value type"
                        % (fpath, field_name)
                    )
        sub = validate_pattern(
            field["pattern"], field_type, fpath + ".pattern", errors, records, enums_by_name
        )
        if sub is not True:
            irrefutable = False
    return irrefutable


def substitute_type(value, mapping):
    """Substitute generic param type names with concrete type arguments."""
    if not isinstance(value, dict):
        return value
    kind = value.get("kind")
    if kind == "param":
        return mapping.get(value.get("name"), value)
    if kind == "record":
        result = {
            "kind": "record",
            "fields": [
                {"name": f.get("name"), "type": substitute_type(f.get("type"), mapping)}
                for f in value.get("fields", [])
            ],
        }
        if "name" in value and "args" in value:
            result["name"] = value["name"]
            result["args"] = [substitute_type(a, mapping) for a in value.get("args", [])]
        return result
    if kind == "enum":
        return {
            "kind": "enum",
            "name": value.get("name"),
            "args": [substitute_type(a, mapping) for a in value.get("args", [])],
        }
    if kind == "tuple":
        return {
            "kind": "tuple",
            "elements": [substitute_type(e, mapping) for e in value.get("elements", [])],
        }
    if kind == "array":
        return {
            "kind": "array",
            "element": substitute_type(value.get("element"), mapping),
            "size": value.get("size"),
        }
    if kind in ("slice", "linear", "atomic"):
        return {"kind": kind, "element": substitute_type(value.get("element"), mapping)}
    if kind == "borrow":
        return {
            "kind": "borrow",
            "region": value.get("region"),
            "mutable": value.get("mutable"),
            "target": substitute_type(value.get("target"), mapping),
        }
    if kind == "fn":
        return {
            "kind": "fn",
            "params": [substitute_type(p, mapping) for p in value.get("params", [])],
            "result": substitute_type(value.get("result"), mapping),
        }
    return value


def render_type(value) -> str:
    """Deterministic textual type form used in specialization identities."""
    kind = value["kind"]
    if kind in SCALAR_TYPE_KINDS:
        return kind
    if kind == "record":
        if "name" in value and "args" in value:
            args = value.get("args", [])
            if not args:
                return value["name"]
            return value["name"] + "<" + ",".join(render_type(a) for a in args) + ">"
        return "record{" + ",".join(
            "%s:%s" % (f["name"], render_type(f["type"])) for f in value["fields"]
        ) + "}"
    if kind == "enum":
        args = value.get("args", [])
        if not args:
            return value["name"]
        return value["name"] + "<" + ",".join(render_type(a) for a in args) + ">"
    if kind == "tuple":
        return "(" + ",".join(render_type(e) for e in value["elements"]) + ")"
    if kind == "array":
        return "[" + render_type(value["element"]) + ";" + str(value["size"]) + "]"
    if kind == "slice":
        return "[" + render_type(value["element"]) + "]"
    if kind == "linear":
        return "linear<" + render_type(value["element"]) + ">"
    if kind == "atomic":
        return "atomic<" + render_type(value["element"]) + ">"
    if kind == "borrow":
        prefix = "&mut " if value["mutable"] else "&"
        return prefix + value["region"] + " " + render_type(value["target"])
    if kind == "fn":
        return "fn(" + ",".join(render_type(p) for p in value["params"]) + ")->" + render_type(
            value["result"]
        )
    if kind == "param":
        return value["name"]
    raise ValidationError("cannot render unknown type kind %r" % kind)


def collect_param_names(value, out):
    """Collect generic param type names appearing inside a type object."""
    if isinstance(value, dict):
        if value.get("kind") == "param" and isinstance(value.get("name"), str):
            out.add(value["name"])
        for item in value.values():
            collect_param_names(item, out)
    elif isinstance(value, list):
        for item in value:
            collect_param_names(item, out)


def _coverage(value, path, errors):
    if not _check_keys(value, ("capabilities", "effects"), path, errors):
        return
    for field in ("capabilities", "effects"):
        item = value[field]
        if item not in COVERAGE_VALUES:
            errors.append(
                "%s.%s: coverage value %r is not in the closed set" % (path, field, item)
            )


def _generic_params(value, path, errors):
    """Validate generic_params list; return list of names on success."""
    if not isinstance(value, list):
        errors.append("%s: expected array" % path)
        return []
    names = []
    for index, param in enumerate(value):
        ppath = "%s[%d]" % (path, index)
        if not isinstance(param, dict):
            errors.append("%s: expected object" % ppath)
            continue
        if not _check_optional_keys(param, ("name",), ("bound",), ppath, errors):
            continue
        if not _is_ident(param["name"]):
            errors.append("%s.name: expected identifier" % ppath)
        elif param["name"] in names:
            errors.append("%s.name: duplicate generic parameter %s" % (ppath, param["name"]))
        else:
            names.append(param["name"])
        if "bound" in param and not _is_ident(param["bound"]):
            errors.append("%s.bound: expected identifier" % ppath)
    return names


def _signature_types(value, path, errors, records=None):
    """Validate a function signature; return (params list, result) or None."""
    if not _check_keys(value, ("params", "result"), path, errors):
        return None
    params = value["params"]
    if not isinstance(params, list):
        errors.append("%s.params: expected array" % path)
        return None
    valid = True
    for index, param in enumerate(params):
        if validate_type(param, "%s.params[%d]" % (path, index), errors, records) is None:
            valid = False
    result = validate_type(value["result"], path + ".result", errors, records)
    if result is None or not valid:
        return None
    return (params, result)


def _trait_signature(value, path, errors, records=None):
    """Validate a trait method signature whose params are {name, type} objects.

    Returns (params list, result) or None. Trait method parameter names are
    required identifiers that are unique within the method (TIR-N21, TIR-N24).
    """
    if not _check_keys(value, ("params", "result"), path, errors):
        return None
    params = value["params"]
    if not isinstance(params, list):
        errors.append("%s.params: expected array" % path)
        return None
    names = set()
    for index, param in enumerate(params):
        ppath = "%s.params[%d]" % (path, index)
        if not _check_keys(param, ("name", "type"), ppath, errors):
            continue
        if not _is_ident(param["name"]):
            errors.append("%s.name: expected identifier" % ppath)
        elif param["name"] in names:
            errors.append(
                "%s.name: duplicate trait method parameter name %s" % (ppath, param["name"])
            )
        else:
            names.add(param["name"])
        validate_type(param["type"], ppath + ".type", errors, records)
    result = validate_type(value["result"], path + ".result", errors, records)
    if result is None:
        return None
    return (params, result)


def _const_value(value, type_value, path, errors):
    if not isinstance(type_value, dict):
        return
    kind = type_value.get("kind")
    if kind == "i64":
        if not _is_int(value):
            errors.append("%s: expected i64 integer" % path)
        elif value < I64_MIN or value > I64_MAX:
            errors.append("%s: outside the i64 range" % path)
    elif kind == "bool":
        if not isinstance(value, bool):
            errors.append("%s: expected bool" % path)
    elif kind == "unit":
        if value is not None:
            errors.append("%s: unit const value must be null" % path)
    elif kind == "f64":
        if not isinstance(value, str) or not F64_RE.match(value):
            errors.append("%s: f64 const value must be a canonical decimal string" % path)
        else:
            try:
                number = float(value)
            except ValueError:
                errors.append("%s: f64 const value is not a decimal number" % path)
            else:
                if not math.isfinite(number):
                    errors.append("%s: f64 const value must be finite" % path)
    elif kind == "text":
        if not isinstance(value, str):
            errors.append("%s: expected text string" % path)
    elif kind == "bytes":
        if not isinstance(value, str) or not HEX_RE.match(value):
            errors.append("%s: bytes const value must be a lowercase hex string" % path)
    elif kind in TYPE_KINDS:
        errors.append(
            "%s: const values carry only i64, bool, unit, f64, text and bytes types" % path
        )


def _effects(value, path, errors):
    if not isinstance(value, list):
        errors.append("%s: expected array" % path)
        return
    seen = set()
    for index, item in enumerate(value):
        if not _is_ident(item):
            errors.append("%s[%d]: expected identifier" % (path, index))
        elif item in seen:
            errors.append("%s[%d]: duplicate effect %s" % (path, index, item))
        else:
            seen.add(item)


# ---------------------------------------------------------------------------
# Structural validation of schema v0.0.2
# ---------------------------------------------------------------------------


def validate_document(document) -> list:
    """Return a list of structural validation errors for a TIR document."""
    errors = []
    if not isinstance(document, dict):
        return ["document: expected object"]
    if not _check_keys(
        document,
        ("tir_schema_version", "canonical_form_version", "source_revision", "module"),
        "document",
        errors,
    ):
        return errors
    if document["tir_schema_version"] != TIR_SCHEMA_VERSION:
        errors.append(
            "document.tir_schema_version: unsupported version %r; expected %r"
            % (document["tir_schema_version"], TIR_SCHEMA_VERSION)
        )
    if document["canonical_form_version"] != CANONICAL_FORM_VERSION:
        errors.append(
            "document.canonical_form_version: unsupported version %r; expected %r"
            % (document["canonical_form_version"], CANONICAL_FORM_VERSION)
        )
    source_revision = document["source_revision"]
    if not isinstance(source_revision, str) or not source_revision:
        errors.append("document.source_revision: expected non-empty string")
    module = document["module"]
    if not _check_keys(
        module,
        (
            "module_id",
            "generation_id",
            "module_name",
            "aliasing",
            "export_table",
            "declarations",
            "metadata",
            "functions",
        ),
        "document.module",
        errors,
    ):
        return errors
    for field in ("module_id", "generation_id", "module_name", "aliasing"):
        if not isinstance(module[field], str) or not module[field]:
            errors.append("document.module.%s: expected non-empty string" % field)

    # record declarations are resolved by name for record type aliases and
    # record patterns; build the map before any type object is validated.
    records_by_name = {}
    if isinstance(module["declarations"], list):
        for decl in module["declarations"]:
            if isinstance(decl, dict) and decl.get("kind") == "record":
                record_name = decl.get("name")
                if _is_ident(record_name) and record_name not in records_by_name:
                    records_by_name[record_name] = decl

    # -- metadata structure -------------------------------------------------
    metadata = module["metadata"]
    if _check_optional_keys(
        metadata,
        ("compile_time_budgets", "monomorphization_caps", "specializations"),
        (),
        "document.module.metadata",
        errors,
    ):
        for group_name, kinds in (
            ("compile_time_budgets", BUDGET_KINDS),
            ("monomorphization_caps", CAP_KINDS),
        ):
            group = metadata[group_name]
            gpath = "document.module.metadata.%s" % group_name
            if not _check_keys(group, kinds, gpath, errors):
                continue
            for kind_name in kinds:
                entry = group[kind_name]
                epath = "%s.%s" % (gpath, kind_name)
                if not _check_keys(entry, ("limit", "source"), epath, errors):
                    continue
                limit = entry["limit"]
                if not _is_int(limit) or limit < 0 or limit > U64_MAX:
                    errors.append("%s.limit: expected integer in [0, 2^64 - 1]" % epath)
                if entry["source"] not in SOURCE_KINDS:
                    errors.append("%s.source: value is not in the closed set" % epath)
        if not isinstance(metadata["specializations"], list):
            errors.append(
                "document.module.metadata.specializations: expected array"
            )

    # -- function headers pass ---------------------------------------------
    functions = module["functions"]
    if not isinstance(functions, list) or not functions:
        errors.append("document.module.functions: expected non-empty array")
        functions = []
    headers = {}
    headers_by_symbol = {}
    for index, function in enumerate(functions):
        path = "document.module.functions[%d]" % index
        if not isinstance(function, dict):
            errors.append("%s: expected object" % path)
            continue
        function_id = function.get("id")
        if not isinstance(function_id, str) or not FUNCTION_ID_RE.match(function_id):
            errors.append("%s.id: expected f<digits>" % path)
            continue
        if function_id in headers:
            errors.append("%s.id: duplicate function id %s" % (path, function_id))
            continue
        symbol_id = function.get("symbol_id")
        if not isinstance(symbol_id, str) or not symbol_id:
            errors.append("%s.symbol_id: expected non-empty string" % path)
            symbol_id = None
        elif symbol_id in headers_by_symbol:
            errors.append("%s.symbol_id: duplicate symbol id %s" % (path, symbol_id))
        display_name = function.get("display_name")
        if not isinstance(display_name, str) or not display_name:
            errors.append("%s.display_name: expected non-empty string" % path)
        signature = None
        if "signature" in function:
            signature = _signature_types(
                function["signature"], path + ".signature", errors, records_by_name
            )
        else:
            errors.append("%s: missing required field(s) ['signature']" % path)
        generic_param_names = []
        if "generic_params" in function:
            generic_param_names = _generic_params(
                function["generic_params"], path + ".generic_params", errors
            )
        else:
            errors.append("%s: missing required field(s) ['generic_params']" % path)
        header = {
            "id": function_id,
            "symbol_id": symbol_id,
            "display_name": display_name,
            "signature": signature,
            "generic_params": generic_param_names,
            "function": function,
            "path": path,
        }
        headers[function_id] = header
        if symbol_id is not None and symbol_id not in headers_by_symbol:
            headers_by_symbol[symbol_id] = header

    # -- declarations -------------------------------------------------------
    declarations = module["declarations"]
    decl_symbols = {}
    decl_by_symbol = {}
    enums_by_name = {}
    traits_by_name = {}
    capabilities_by_name = {}
    fn_decl_function_ids = {}
    impl_generic_params = {}
    if not isinstance(declarations, list):
        errors.append("document.module.declarations: expected array")
        declarations = []
    decl_common = ("kind", "symbol_id", "name")
    for index, decl in enumerate(declarations):
        path = "document.module.declarations[%d]" % index
        if not isinstance(decl, dict):
            errors.append("%s: expected object" % path)
            continue
        kind = decl.get("kind")
        if kind not in DECLARATION_KINDS:
            errors.append("%s.kind: value is not in the closed set" % path)
            continue
        symbol_id = decl.get("symbol_id")
        name = decl.get("name")
        if not isinstance(symbol_id, str) or not symbol_id:
            errors.append("%s.symbol_id: expected non-empty string" % path)
            symbol_id = None
        elif symbol_id in decl_symbols:
            errors.append("%s.symbol_id: duplicate declaration symbol %s" % (path, symbol_id))
        if not _is_ident(name):
            errors.append("%s.name: expected identifier" % path)
        if kind == "record":
            keys = decl_common + ("generic_params", "fields")
            if not _check_keys(decl, keys, path, errors):
                continue
            _generic_params(decl["generic_params"], path + ".generic_params", errors)
            fields = decl["fields"]
            if not isinstance(fields, list) or not fields:
                errors.append("%s.fields: expected non-empty array" % path)
            else:
                names = set()
                for f_index, field in enumerate(fields):
                    fpath = "%s.fields[%d]" % (path, f_index)
                    if not _check_keys(field, ("name", "type"), fpath, errors):
                        continue
                    if not _is_ident(field["name"]):
                        errors.append("%s.name: expected identifier" % fpath)
                    elif field["name"] in names:
                        errors.append("%s.name: duplicate field name" % fpath)
                    else:
                        names.add(field["name"])
                    validate_type(field["type"], fpath + ".type", errors, records_by_name)
        elif kind == "enum":
            keys = decl_common + ("generic_params", "variants")
            if not _check_keys(decl, keys, path, errors):
                continue
            _generic_params(decl["generic_params"], path + ".generic_params", errors)
            variants = decl["variants"]
            if not isinstance(variants, list) or not variants:
                errors.append("%s.variants: expected non-empty array" % path)
            else:
                names = set()
                for v_index, variant in enumerate(variants):
                    vpath = "%s.variants[%d]" % (path, v_index)
                    if not _check_keys(variant, ("name", "payload"), vpath, errors):
                        continue
                    if not _is_ident(variant["name"]):
                        errors.append("%s.name: expected identifier" % vpath)
                    elif variant["name"] in names:
                        errors.append("%s.name: duplicate variant name" % vpath)
                    else:
                        names.add(variant["name"])
                    payload = variant["payload"]
                    if not isinstance(payload, list):
                        errors.append("%s.payload: expected array" % vpath)
                    else:
                        for p_index, p_type in enumerate(payload):
                            validate_type(
                                p_type, "%s.payload[%d]" % (vpath, p_index), errors, records_by_name
                            )
                if isinstance(name, str) and name and name not in enums_by_name:
                    enums_by_name[name] = decl
        elif kind == "trait":
            keys = decl_common + ("generic_params", "methods")
            if not _check_keys(decl, keys, path, errors):
                continue
            _generic_params(decl["generic_params"], path + ".generic_params", errors)
            methods = decl["methods"]
            if not isinstance(methods, list):
                errors.append("%s.methods: expected array" % path)
            else:
                names = set()
                for m_index, method in enumerate(methods):
                    mpath = "%s.methods[%d]" % (path, m_index)
                    if not _check_keys(method, ("name", "signature", "effects"), mpath, errors):
                        continue
                    if not _is_ident(method["name"]):
                        errors.append("%s.name: expected identifier" % mpath)
                    elif method["name"] in names:
                        errors.append("%s.name: duplicate method name" % mpath)
                    else:
                        names.add(method["name"])
                    _trait_signature(
                        method["signature"], mpath + ".signature", errors, records_by_name
                    )
                    _effects(method["effects"], mpath + ".effects", errors)
                if isinstance(name, str) and name and name not in traits_by_name:
                    traits_by_name[name] = decl
        elif kind == "impl":
            keys = decl_common + ("generic_params", "trait_name", "for_type", "methods")
            if not _check_keys(decl, keys, path, errors):
                continue
            impl_param_names = _generic_params(
                decl["generic_params"], path + ".generic_params", errors
            )
            if not _is_ident(decl["trait_name"]):
                errors.append("%s.trait_name: expected identifier" % path)
            validate_type(decl["for_type"], path + ".for_type", errors, records_by_name)
            methods = decl["methods"]
            if not isinstance(methods, list):
                errors.append("%s.methods: expected array" % path)
            else:
                for m_index, method_id in enumerate(methods):
                    mpath = "%s.methods[%d]" % (path, m_index)
                    if not isinstance(method_id, str) or not FUNCTION_ID_RE.match(method_id):
                        errors.append("%s: expected f<digits>" % mpath)
                    elif method_id not in headers:
                        errors.append("%s: unresolved function %s" % (mpath, method_id))
                    else:
                        scope = impl_generic_params.setdefault(method_id, [])
                        for param_name in impl_param_names:
                            if param_name not in scope:
                                scope.append(param_name)
                        header = headers[method_id]
                        for own in header["generic_params"]:
                            if own in impl_param_names:
                                errors.append(
                                    "%s: duplicate generic parameter %s: function %s also "
                                    "declares it as its own generic parameter"
                                    % (mpath, own, method_id)
                                )
        elif kind == "capability":
            if _check_keys(decl, decl_common, path, errors):
                if isinstance(name, str) and name and name not in capabilities_by_name:
                    capabilities_by_name[name] = decl
        elif kind == "grant":
            keys = decl_common + ("capability", "boundary")
            if not _check_keys(decl, keys, path, errors):
                continue
            if not _is_ident(decl["capability"]):
                errors.append("%s.capability: expected identifier" % path)
            if not _is_ident(decl["boundary"]):
                errors.append("%s.boundary: expected identifier" % path)
        elif kind == "const":
            keys = decl_common + ("type", "value", "budget")
            if not _check_keys(decl, keys, path, errors):
                continue
            t = validate_type(decl["type"], path + ".type", errors, records_by_name)
            _const_value(decl["value"], t, path + ".value", errors)
            budget = decl["budget"]
            if not _is_int(budget) or budget < 0 or budget > U64_MAX:
                errors.append("%s.budget: expected non-negative integer" % path)
        elif kind == "fn":
            keys = decl_common + ("function_id",)
            if not _check_keys(decl, keys, path, errors):
                continue
            function_id = decl["function_id"]
            if not isinstance(function_id, str) or not FUNCTION_ID_RE.match(function_id):
                errors.append("%s.function_id: expected f<digits>" % path)
            elif function_id not in headers:
                errors.append("%s.function_id: unresolved function %s" % (path, function_id))
            else:
                header = headers[function_id]
                if header["symbol_id"] is not None and symbol_id != header["symbol_id"]:
                    errors.append("%s.symbol_id: does not match function symbol_id" % path)
                if isinstance(name, str) and header["display_name"] != name:
                    errors.append("%s.name: does not match function display_name" % path)
                if function_id in fn_decl_function_ids:
                    errors.append("%s.function_id: duplicate function declaration" % path)
                else:
                    fn_decl_function_ids[function_id] = decl
        if symbol_id is not None and symbol_id not in decl_symbols:
            decl_symbols[symbol_id] = kind
            decl_by_symbol[symbol_id] = decl

    for function_id in sorted(set(headers) - set(fn_decl_function_ids)):
        errors.append(
            "document.module.declarations: missing fn declaration for function %s" % function_id
        )

    # grant capability resolution and trait names for impl
    for index, decl in enumerate(declarations):
        if not isinstance(decl, dict):
            continue
        path = "document.module.declarations[%d]" % index
        if decl.get("kind") == "grant" and _is_ident(decl.get("capability")):
            if decl["capability"] not in capabilities_by_name:
                errors.append("%s.capability: unresolved capability %s" % (path, decl["capability"]))
        if decl.get("kind") == "impl" and _is_ident(decl.get("trait_name")):
            if decl["trait_name"] not in traits_by_name:
                errors.append("%s.trait_name: unresolved trait %s" % (path, decl["trait_name"]))

    # -- specializations ----------------------------------------------------
    specialization_map = {}
    if isinstance(metadata.get("specializations"), list):
        previous_identity = None
        for index, spec in enumerate(metadata["specializations"]):
            path = "document.module.metadata.specializations[%d]" % index
            if not _check_keys(spec, ("identity", "symbol_id", "type_args"), path, errors):
                continue
            identity = spec["identity"]
            symbol_id = spec["symbol_id"]
            type_args = spec["type_args"]
            if not isinstance(symbol_id, str) or not symbol_id:
                errors.append("%s.symbol_id: expected non-empty string" % path)
                continue
            if not isinstance(type_args, list) or not type_args:
                errors.append("%s.type_args: expected non-empty array" % path)
                continue
            valid_args = []
            for arg_index, arg in enumerate(type_args):
                if (
                    validate_type(
                        arg, "%s.type_args[%d]" % (path, arg_index), errors, records_by_name
                    )
                    is None
                ):
                    valid_args = None
                    break
                valid_args.append(arg)
            if valid_args is None:
                continue
            expected_identity = "%s[%s]" % (
                symbol_id,
                ",".join(render_type(arg) for arg in valid_args),
            )
            if not _is_ident_or_symbol(symbol_id) or (
                symbol_id not in decl_symbols and symbol_id not in headers_by_symbol
            ):
                errors.append("%s.symbol_id: unresolved symbol %s" % (path, symbol_id))
            if identity != expected_identity:
                errors.append(
                    "%s.identity: expected %r from symbol_id and type_args, got %r"
                    % (path, expected_identity, identity)
                )
            if previous_identity is not None and not (previous_identity < identity):
                errors.append(
                    "%s.identity: specializations are not in strict ascending identity order"
                    % path
                )
            previous_identity = identity
            if not isinstance(identity, str) or identity in specialization_map:
                errors.append("%s.identity: duplicate specialization identity" % path)
            else:
                specialization_map[identity] = spec

    # -- export table -------------------------------------------------------
    export_table = module["export_table"]
    exports_by_name = {}
    if _check_keys(
        export_table,
        ("schema_version", "exports"),
        "document.module.export_table",
        errors,
    ):
        if export_table["schema_version"] != TIR_SCHEMA_VERSION:
            errors.append(
                "document.module.export_table.schema_version: unsupported version %r"
                % export_table["schema_version"]
            )
        exports = export_table["exports"]
        if not isinstance(exports, list):
            errors.append("document.module.export_table.exports: expected array")
            exports = []
        export_names = set()
        for index, entry in enumerate(exports):
            path = "document.module.export_table.exports[%d]" % index
            if not _check_optional_keys(
                entry,
                ("version", "kind", "symbol_id", "export_name"),
                ("signature",),
                path,
                errors,
            ):
                continue
            if not _is_int(entry["version"]) or entry["version"] < 1:
                errors.append("%s.version: expected integer >= 1" % path)
            kind = entry["kind"]
            if kind not in EXPORT_KINDS:
                errors.append("%s.kind: value is not in the closed set" % path)
            symbol_id = entry["symbol_id"]
            export_name = entry["export_name"]
            if not isinstance(export_name, str) or not export_name:
                errors.append("%s.export_name: expected non-empty string" % path)
            elif export_name in export_names:
                errors.append("%s.export_name: duplicate export name %s" % (path, export_name))
            else:
                export_names.add(export_name)
                exports_by_name[export_name] = entry
            if not isinstance(symbol_id, str) or not symbol_id:
                errors.append("%s.symbol_id: expected non-empty string" % path)
                continue
            if kind == "fn":
                if "signature" not in entry:
                    errors.append("%s: missing required field(s) ['signature']" % path)
                    continue
                export_sig = _signature_types(
                    entry["signature"], path + ".signature", errors, records_by_name
                )
                header = headers_by_symbol.get(symbol_id)
                if header is None:
                    errors.append("%s.symbol_id: unresolved function symbol %s" % (path, symbol_id))
                elif export_sig is not None and header["signature"] is not None:
                    if not _signatures_equal(export_sig, header["signature"]):
                        errors.append(
                            "%s.signature: export signature does not match function signature"
                            % path
                        )
            else:
                if "signature" in entry:
                    errors.append("%s.signature: must be absent for export kind %s" % (path, kind))
                if decl_symbols.get(symbol_id) != kind:
                    errors.append(
                        "%s.symbol_id: unresolved %s symbol %s" % (path, kind, symbol_id)
                    )

    # -- function bodies ----------------------------------------------------
    context = {
        "headers": headers,
        "headers_by_symbol": headers_by_symbol,
        "decl_symbols": decl_symbols,
        "decls_by_symbol": decl_by_symbol,
        "enums_by_name": enums_by_name,
        "records_by_name": records_by_name,
        "specializations": specialization_map,
        "exports_by_name": exports_by_name,
        "impl_generic_params": impl_generic_params,
    }
    for function in functions:
        if isinstance(function, dict) and isinstance(function.get("id"), str):
            _validate_function(function, context, errors)
    return errors


def _is_ident_or_symbol(value) -> bool:
    return isinstance(value, str) and bool(value)


def validate_document_v01_compat(document):
    """Compatibility alias kept for callers that only need validation errors."""
    return validate_document(document)


def _validate_function(function, context, errors):
    function_id = function.get("id")
    path = context["headers"][function_id]["path"]
    header = context["headers"][function_id]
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
            "effects",
            "generic_params",
        ),
        path,
        errors,
    ):
        return
    if function["visibility"] not in VISIBILITIES:
        errors.append("%s.visibility: value is not in the closed set" % path)
    _effects(function["effects"], path + ".effects", errors)
    _coverage(function["coverage"], path + ".coverage", errors)
    signature = header["signature"]
    generic_param_names = set(header["generic_params"])
    generic_param_names |= set(
        context.get("impl_generic_params", {}).get(function_id, [])
    )
    records = context.get("records_by_name", {})

    value_types = {}

    # arguments
    arguments = function["arguments"]
    if not isinstance(arguments, list):
        errors.append("%s.arguments: expected array" % path)
        arguments = []
    arg_types = []
    argument_names = set()
    for arg_index, argument in enumerate(arguments):
        arg_path = "%s.arguments[%d]" % (path, arg_index)
        if not _check_optional_keys(
            argument, ("id", "name", "type"), ("modifier",), arg_path, errors
        ):
            arg_types.append(None)
            continue
        value_id = argument["id"]
        arg_name = argument["name"]
        if not _is_ident(arg_name):
            errors.append("%s.name: expected identifier" % arg_path)
        elif arg_name in argument_names:
            errors.append("%s.name: duplicate argument name %s" % (arg_path, arg_name))
        else:
            argument_names.add(arg_name)
        if "modifier" in argument and argument["modifier"] not in ARGUMENT_MODIFIERS:
            errors.append(
                "%s.modifier: value %r is not in the closed set"
                % (arg_path, argument["modifier"])
            )
        t = validate_type(argument["type"], arg_path + ".type", errors, records)
        arg_types.append(t)
        if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
            errors.append("%s.id: expected v<digits>" % arg_path)
        elif value_id in value_types:
            errors.append("%s.id: duplicate value id %s" % (arg_path, value_id))
        elif t is not None:
            value_types[value_id] = t
    if signature is not None:
        if len(signature[0]) != len(arguments):
            errors.append("%s.arguments: argument count does not match signature params" % path)
        else:
            for index, arg_type in enumerate(arg_types):
                if arg_type is not None and not types_equal(arg_type, signature[0][index]):
                    errors.append(
                        "%s.arguments[%d].type: does not match signature params[%d]"
                        % (path, index, index)
                    )

    # regions, blocks and block parameters
    regions = function["regions"]
    if not isinstance(regions, list) or not regions:
        errors.append("%s.regions: expected non-empty array" % path)
        regions = []
    region_ids = set()
    block_records = []
    block_params = {}
    blocks_by_id = {}
    region_alloc_regions = {}
    for region_index, region in enumerate(regions):
        region_path = "%s.regions[%d]" % (path, region_index)
        if not _check_optional_keys(
            region,
            ("id", "kind", "blocks", "coverage"),
            ("name", "allocator"),
            region_path,
            errors,
        ):
            continue
        region_id = region["id"]
        if not isinstance(region_id, str) or not REGION_ID_RE.match(region_id):
            errors.append("%s.id: expected r<digits>" % region_path)
        elif region_id in region_ids:
            errors.append("%s.id: duplicate region id %s" % (region_path, region_id))
        else:
            region_ids.add(region_id)
        kind = region["kind"]
        if kind not in REGION_KINDS:
            errors.append("%s.kind: value is not in the closed set" % region_path)
            continue
        _coverage(region["coverage"], region_path + ".coverage", errors)
        if kind == "region_alloc":
            if "name" not in region or "allocator" not in region:
                errors.append(
                    "%s: region kind region_alloc requires name and allocator" % region_path
                )
            else:
                if not _is_ident(region["name"]):
                    errors.append("%s.name: expected identifier" % region_path)
                else:
                    region_alloc_regions[(region["name"], region["allocator"])] = region
                if not _is_ident(region["allocator"]):
                    errors.append("%s.allocator: expected identifier" % region_path)
        else:
            for field in ("name", "allocator"):
                if field in region:
                    errors.append(
                        "%s.%s: allowed only when region kind is region_alloc"
                        % (region_path, field)
                    )
        blocks = region["blocks"]
        if not isinstance(blocks, list) or not blocks:
            errors.append("%s.blocks: expected non-empty array" % region_path)
            blocks = []
        for block_index, block in enumerate(blocks):
            block_path = "%s.blocks[%d]" % (region_path, block_index)
            if not _check_optional_keys(
                block,
                ("id", "instructions", "terminator"),
                ("params", "scope_name"),
                block_path,
                errors,
            ):
                continue
            block_id = block["id"]
            if not isinstance(block_id, str) or not BLOCK_ID_RE.match(block_id):
                errors.append("%s.id: expected b<digits>" % block_path)
            elif block_id in blocks_by_id:
                errors.append("%s.id: duplicate block id %s" % (block_path, block_id))
            else:
                blocks_by_id[block_id] = (block_path, region, block_index)
            if "scope_name" in block:
                if not _is_ident(block["scope_name"]):
                    errors.append("%s.scope_name: expected identifier" % block_path)
                if kind != "scope" or block_index != 0:
                    errors.append(
                        "%s.scope_name: allowed only on the first block of a scope region"
                        % block_path
                    )
            elif kind == "scope" and block_index == 0:
                errors.append(
                    "%s.scope_name: required on the first block of a scope region" % block_path
                )
            params = block.get("params", [])
            block_params[block_id] = params
            if not isinstance(params, list):
                errors.append("%s.params: expected array" % block_path)
                block_params[block_id] = []
            else:
                for param_index, param in enumerate(params):
                    param_path = "%s.params[%d]" % (block_path, param_index)
                    if not _check_keys(param, ("id", "type"), param_path, errors):
                        continue
                    value_id = param["id"]
                    t = validate_type(param["type"], param_path + ".type", errors, records)
                    if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
                        errors.append("%s.id: expected v<digits>" % param_path)
                    elif value_id in value_types:
                        errors.append(
                            "%s.id: duplicate value id %s" % (param_path, value_id)
                        )
                    elif t is not None:
                        value_types[value_id] = t
            block_records.append((block_path, block))

    # register instruction definitions
    instruction_defs = []
    for block_path, block in block_records:
        instructions = block["instructions"]
        if not isinstance(instructions, list):
            errors.append("%s.instructions: expected array" % block_path)
            continue
        for instr_index, instruction in enumerate(instructions):
            instr_path = "%s.instructions[%d]" % (block_path, instr_index)
            if not isinstance(instruction, dict):
                errors.append("%s: expected object" % instr_path)
                continue
            kind = instruction.get("kind")
            if kind not in INSTRUCTION_KINDS:
                errors.append("%s: instruction kind %r is not in the closed set" % (instr_path, kind))
                continue
            value_id = instruction.get("id")
            if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
                errors.append("%s.id: expected v<digits>" % instr_path)
                continue
            if "type" not in instruction:
                errors.append("%s: missing required field(s) ['type']" % instr_path)
                continue
            t = validate_type(instruction["type"], instr_path + ".type", errors, records)
            if value_id in value_types:
                errors.append("%s.id: duplicate value id %s" % (instr_path, value_id))
                continue
            if t is not None:
                value_types[value_id] = t
            instruction_defs.append((instr_path, instruction))

    def get_value(value_id, value_path, expected=None):
        if not isinstance(value_id, str) or not VALUE_ID_RE.match(value_id):
            errors.append("%s: expected v<digits>" % value_path)
            return None
        if value_id not in value_types:
            errors.append("%s: unresolved value %s" % (value_path, value_id))
            return None
        t = value_types[value_id]
        if expected is not None and not types_equal(t, expected):
            errors.append(
                "%s: value %s has type %s, expected %s"
                % (value_path, value_id, json.dumps(t, sort_keys=True), json.dumps(expected, sort_keys=True))
            )
            return None
        return t

    def check_edge(edge, edge_path, target_value):
        if not _check_keys(edge, ("target", "args"), edge_path, errors):
            return
        target = edge["target"]
        if not isinstance(target, str) or target not in blocks_by_id:
            errors.append("%s.target: unresolved block %r" % (edge_path, target))
            return
        args = edge["args"]
        if not isinstance(args, list):
            errors.append("%s.args: expected array" % edge_path)
            return
        params = block_params.get(target, [])
        if len(args) != len(params):
            errors.append(
                "%s.args: %d argument(s) but target %s declares %d parameter(s)"
                % (edge_path, len(args), target, len(params))
            )
        for index, arg in enumerate(args):
            param_type = params[index].get("type") if index < len(params) else None
            get_value(arg, "%s.args[%d]" % (edge_path, index), param_type)

    type_unit = {"kind": "unit"}

    for instr_path, instruction in instruction_defs:
        kind = instruction["kind"]
        t = instruction.get("type")
        value_id = instruction.get("id")
        if kind == "const":
            if not _check_keys(instruction, ("kind", "id", "type", "value"), instr_path, errors):
                continue
            _const_value(instruction["value"], t, instr_path + ".value", errors)
        elif kind == "let":
            if not _check_keys(
                instruction, ("kind", "id", "name", "type", "value"), instr_path, errors
            ):
                continue
            if not _is_ident(instruction["name"]):
                errors.append("%s.name: expected identifier" % instr_path)
            ref = get_value(instruction["value"], instr_path + ".value")
            if ref is not None and t is not None and not types_equal(ref, t):
                errors.append("%s.type: let type does not match its value" % instr_path)
        elif kind == "binop":
            if not _check_keys(
                instruction,
                ("kind", "id", "op", "operands", "type"),
                instr_path,
                errors,
            ):
                continue
            op = instruction["op"]
            if op not in BINOP_OPS:
                errors.append("%s.op: value is not in the closed set" % instr_path)
                continue
            operands = instruction["operands"]
            if not isinstance(operands, list) or len(operands) != 2:
                errors.append("%s.operands: expected two values" % instr_path)
                continue
            left = get_value(operands[0], instr_path + ".operands[0]")
            right = get_value(operands[1], instr_path + ".operands[1]")
            if left is None or right is None or t is None:
                continue
            if not types_equal(left, right):
                errors.append("%s.operands: operand types differ" % instr_path)
                continue
            if op in ARITH_NUMERIC_OPS:
                if left.get("kind") not in ("i64", "f64") or not types_equal(t, left):
                    errors.append("%s.type: %s takes two equal i64 or f64 operands and yields that type" % (instr_path, op))
            elif op == "rem":
                if left.get("kind") != "i64" or t.get("kind") != "i64":
                    errors.append("%s.type: rem takes two i64 operands and yields i64" % instr_path)
            elif op in EQUALS_OPS:
                if left.get("kind") not in ("i64", "f64", "bool", "text") or t.get("kind") != "bool":
                    errors.append("%s.type: %s takes two equal scalar operands and yields bool" % (instr_path, op))
            elif op in ORDER_OPS:
                if left.get("kind") not in ("i64", "f64") or t.get("kind") != "bool":
                    errors.append("%s.type: %s takes two equal i64 or f64 operands and yields bool" % (instr_path, op))
            elif op in LOGICAL_OPS:
                if left.get("kind") != "bool" or t.get("kind") != "bool":
                    errors.append("%s.type: %s takes two bool operands and yields bool" % (instr_path, op))
        elif kind == "call":
            if not _check_keys(
                instruction,
                ("kind", "id", "callee", "arguments", "type"),
                instr_path,
                errors,
            ):
                continue
            callee = instruction["callee"]
            args = instruction["arguments"]
            if not isinstance(args, list):
                errors.append("%s.arguments: expected array" % instr_path)
                continue
            if isinstance(callee, str) and FUNCTION_ID_RE.match(callee):
                header = context["headers"].get(callee)
                if header is None:
                    errors.append("%s.callee: unresolved function %s" % (instr_path, callee))
                    continue
                if header["generic_params"]:
                    errors.append(
                        "%s.callee: generic function %s must be called through a specialization identity"
                        % (instr_path, callee)
                    )
                    continue
                if header["signature"] is None:
                    continue
                params, result = header["signature"]
                if len(args) != len(params):
                    errors.append("%s.arguments: arity does not match callee signature" % instr_path)
                for index, arg in enumerate(args):
                    expected = params[index] if index < len(params) else None
                    get_value(arg, "%s.arguments[%d]" % (instr_path, index), expected)
                if t is not None and not types_equal(t, result):
                    errors.append("%s.type: call type does not match callee result" % instr_path)
            elif isinstance(callee, str) and callee in context["specializations"]:
                spec = context["specializations"][callee]
                header = context["headers_by_symbol"].get(spec["symbol_id"])
                if header is None:
                    errors.append(
                        "%s.callee: specialization target %s is not a function" % (instr_path, spec["symbol_id"])
                    )
                    continue
                if not header["generic_params"]:
                    errors.append(
                        "%s.callee: specialization target function is not generic" % instr_path
                    )
                    continue
                if len(header["generic_params"]) != len(spec["type_args"]):
                    errors.append(
                        "%s: specialization type argument count does not match generic parameters"
                        % instr_path
                    )
                    continue
                mapping = dict(zip(header["generic_params"], spec["type_args"]))
                if header["signature"] is None:
                    continue
                params, result = header["signature"]
                inst_params = [substitute_type(p, mapping) for p in params]
                inst_result = substitute_type(result, mapping)
                if len(args) != len(inst_params):
                    errors.append("%s.arguments: arity does not match instantiated signature" % instr_path)
                for index, arg in enumerate(args):
                    expected = inst_params[index] if index < len(inst_params) else None
                    get_value(arg, "%s.arguments[%d]" % (instr_path, index), expected)
                if t is not None and not types_equal(t, inst_result):
                    errors.append(
                        "%s.type: call type does not match instantiated callee result" % instr_path
                    )
            else:
                errors.append("%s.callee: unknown function id or specialization identity" % instr_path)
        elif kind == "const_ref":
            if not _check_keys(instruction, ("kind", "id", "symbol", "type"), instr_path, errors):
                continue
            symbol = instruction["symbol"]
            if context["decl_symbols"].get(symbol) != "const":
                errors.append("%s.symbol: unresolved const declaration %r" % (instr_path, symbol))
            elif t is not None:
                decl = _find_decl(context, symbol)
                decl_type = decl.get("type") if isinstance(decl, dict) else None
                if (
                    decl_type is not None
                    and validate_type(decl_type, instr_path + ".symbol", errors, records)
                    is not None
                ):
                    if not types_equal(t, decl_type):
                        errors.append("%s.type: does not match const declaration type" % instr_path)
        elif kind == "unary":
            if not _check_keys(
                instruction, ("kind", "id", "op", "operand", "type"), instr_path, errors
            ):
                continue
            if instruction["op"] != "not":
                errors.append("%s.op: value is not in the closed set" % instr_path)
            get_value(instruction["operand"], instr_path + ".operand", {"kind": "bool"})
            if t is not None and t.get("kind") != "bool":
                errors.append("%s.type: unary not yields bool" % instr_path)
        elif kind == "tuple":
            if not _check_keys(instruction, ("kind", "id", "elements", "type"), instr_path, errors):
                continue
            elements = instruction["elements"]
            if not isinstance(elements, list):
                errors.append("%s.elements: expected array" % instr_path)
                continue
            if not isinstance(t, dict) or t.get("kind") != "tuple":
                errors.append("%s.type: tuple instruction requires a tuple type" % instr_path)
                continue
            expected_elements = t.get("elements", [])
            if len(elements) != len(expected_elements):
                errors.append("%s.elements: count does not match tuple type" % instr_path)
            for index, element in enumerate(elements):
                expected = expected_elements[index] if index < len(expected_elements) else None
                get_value(element, "%s.elements[%d]" % (instr_path, index), expected)
        elif kind == "record_literal":
            if not _check_keys(instruction, ("kind", "id", "fields", "type"), instr_path, errors):
                continue
            fields = instruction["fields"]
            if not isinstance(fields, list):
                errors.append("%s.fields: expected array" % instr_path)
                continue
            if not isinstance(t, dict) or t.get("kind") != "record":
                errors.append("%s.type: record_literal requires a record type" % instr_path)
                continue
            type_fields = t.get("fields", [])
            if len(fields) != len(type_fields):
                errors.append("%s.fields: count does not match record type fields" % instr_path)
            for index, field in enumerate(fields):
                fpath = "%s.fields[%d]" % (instr_path, index)
                if not _check_keys(field, ("name", "value"), fpath, errors):
                    continue
                type_field = type_fields[index] if index < len(type_fields) else None
                if type_field is not None and field["name"] != type_field.get("name"):
                    errors.append("%s.name: does not match record type field name" % fpath)
                expected = type_field.get("type") if type_field is not None else None
                get_value(field["value"], fpath + ".value", expected)
        elif kind == "variant":
            if not _check_keys(
                instruction,
                ("kind", "id", "enum", "variant", "payload", "type"),
                instr_path,
                errors,
            ):
                continue
            enum_name = instruction["enum"]
            variant_name = instruction["variant"]
            payload = instruction["payload"]
            if not isinstance(payload, list):
                errors.append("%s.payload: expected array" % instr_path)
                continue
            decl = context["enums_by_name"].get(enum_name)
            if decl is None:
                errors.append("%s.enum: unresolved enum %r" % (instr_path, enum_name))
                continue
            if not isinstance(t, dict) or t.get("kind") != "enum" or t.get("name") != enum_name:
                errors.append("%s.type: variant instruction requires the matching enum type" % instr_path)
                continue
            enum_params = [p["name"] for p in decl.get("generic_params", []) if isinstance(p, dict)]
            type_args = t.get("args", [])
            if len(enum_params) != len(type_args):
                errors.append("%s.type: enum type argument count does not match enum generic parameters" % instr_path)
                continue
            variant = None
            for candidate in decl.get("variants", []):
                if isinstance(candidate, dict) and candidate.get("name") == variant_name:
                    variant = candidate
                    break
            if variant is None:
                errors.append("%s.variant: unresolved variant %r" % (instr_path, variant_name))
                continue
            mapping = dict(zip(enum_params, type_args))
            variant_payload = [substitute_type(p, mapping) for p in variant.get("payload", [])]
            if len(payload) != len(variant_payload):
                errors.append("%s.payload: count does not match variant payload" % instr_path)
            for index, item in enumerate(payload):
                expected = variant_payload[index] if index < len(variant_payload) else None
                get_value(item, "%s.payload[%d]" % (instr_path, index), expected)
        elif kind == "field":
            if not _check_keys(instruction, ("kind", "id", "base", "field", "type"), instr_path, errors):
                continue
            base_type = get_value(instruction["base"], instr_path + ".base")
            if base_type is None:
                continue
            if base_type.get("kind") != "record":
                errors.append("%s.base: field access requires a record base" % instr_path)
                continue
            field_name = instruction["field"]
            matched = None
            for field in base_type.get("fields", []):
                if field.get("name") == field_name:
                    matched = field
                    break
            if matched is None:
                errors.append("%s.field: unknown record field %r" % (instr_path, field_name))
                continue
            if t is not None and not types_equal(t, matched.get("type")):
                errors.append("%s.type: does not match the selected field type" % instr_path)
        elif kind == "array_literal":
            if not _check_keys(
                instruction,
                ("kind", "id", "elements", "element_type", "size", "type"),
                instr_path,
                errors,
            ):
                continue
            elements = instruction["elements"]
            element_type = validate_type(
                instruction["element_type"], instr_path + ".element_type", errors, records
            )
            size = instruction["size"]
            if not isinstance(elements, list) or not elements:
                errors.append("%s.elements: expected non-empty array" % instr_path)
                continue
            if not _is_int(size) or size < 1 or size != len(elements):
                errors.append("%s.size: expected integer equal to the element count" % instr_path)
            if not isinstance(t, dict) or t.get("kind") != "array":
                errors.append("%s.type: array_literal requires an array type" % instr_path)
                continue
            if t.get("size") != size:
                errors.append("%s.type: array type size does not match literal size" % instr_path)
            if element_type is not None and not types_equal(t.get("element"), element_type):
                errors.append("%s.element_type: does not match array element type" % instr_path)
            for index, element in enumerate(elements):
                get_value(element, "%s.elements[%d]" % (instr_path, index), element_type)
        elif kind == "borrow":
            if not _check_keys(
                instruction, ("kind", "id", "region", "mutable", "value", "type"), instr_path, errors
            ):
                continue
            region = instruction["region"]
            mutable = instruction["mutable"]
            if not _is_ident(region):
                errors.append("%s.region: expected identifier" % instr_path)
            if not isinstance(mutable, bool):
                errors.append("%s.mutable: expected boolean" % instr_path)
            val_type = get_value(instruction["value"], instr_path + ".value")
            if not isinstance(t, dict) or t.get("kind") != "borrow":
                errors.append("%s.type: borrow instruction requires a borrow type" % instr_path)
                continue
            if t.get("region") != region or t.get("mutable") != mutable:
                errors.append("%s.type: borrow type does not match region and mutability" % instr_path)
            if val_type is not None and not types_equal(t.get("target"), val_type):
                errors.append("%s.type: borrow target does not match the borrowed value type" % instr_path)
        elif kind == "atomic":
            if not _check_keys(instruction, ("kind", "id", "value", "type"), instr_path, errors):
                continue
            val_type = get_value(instruction["value"], instr_path + ".value")
            if not isinstance(t, dict) or t.get("kind") != "atomic":
                errors.append("%s.type: atomic instruction requires an atomic type" % instr_path)
            elif val_type is not None and not types_equal(t.get("element"), val_type):
                errors.append("%s.type: atomic element does not match the wrapped value type" % instr_path)
        elif kind == "move":
            if not _check_keys(instruction, ("kind", "id", "value", "type"), instr_path, errors):
                continue
            ref = get_value(instruction["value"], instr_path + ".value")
            if ref is not None and t is not None and not types_equal(ref, t):
                errors.append("%s.type: move type does not match its value" % instr_path)
        elif kind in ("load_atomic", "store_atomic", "cas"):
            if kind == "load_atomic":
                keys = ("kind", "id", "tier", "place", "type")
            elif kind == "store_atomic":
                keys = ("kind", "id", "tier", "place", "value", "type")
            else:
                keys = ("kind", "id", "tier", "place", "expected", "desired", "type")
            if not _check_keys(instruction, keys, instr_path, errors):
                continue
            if instruction["tier"] not in TIERS:
                errors.append("%s.tier: value is not in the closed set" % instr_path)
            place_type = get_value(instruction["place"], instr_path + ".place")
            if place_type is None:
                continue
            if place_type.get("kind") != "atomic":
                errors.append("%s.place: atomic operation requires a place of atomic type" % instr_path)
                continue
            element = place_type.get("element")
            if kind == "load_atomic":
                if t is not None and not types_equal(t, element):
                    errors.append("%s.type: load_atomic result must be the atomic element type" % instr_path)
            elif kind == "store_atomic":
                get_value(instruction["value"], instr_path + ".value", element)
                if t is not None and t != type_unit:
                    errors.append("%s.type: store_atomic yields unit" % instr_path)
            else:
                get_value(instruction["expected"], instr_path + ".expected", element)
                get_value(instruction["desired"], instr_path + ".desired", element)
                if t is not None and t.get("kind") != "bool":
                    errors.append("%s.type: cas yields bool" % instr_path)
        elif kind == "dispatch":
            if not _check_keys(
                instruction,
                ("kind", "id", "callee", "arguments", "type"),
                instr_path,
                errors,
            ):
                continue
            callee = instruction["callee"]
            args = instruction["arguments"]
            if not isinstance(args, list):
                errors.append("%s.arguments: expected array" % instr_path)
                continue
            if not _is_ident(callee):
                errors.append("%s.callee: expected identifier" % instr_path)
                continue
            entry = context["exports_by_name"].get(callee)
            if entry is None or entry.get("kind") != "fn":
                errors.append("%s.callee: unresolved function export %r" % (instr_path, callee))
                continue
            export_sig = entry.get("signature")
            if not isinstance(export_sig, dict):
                continue
            params = export_sig.get("params")
            result = export_sig.get("result")
            if not isinstance(params, list) or not isinstance(result, dict):
                continue
            if len(args) != len(params):
                errors.append("%s.arguments: arity does not match export signature" % instr_path)
            for index, arg in enumerate(args):
                expected = params[index] if index < len(params) else None
                get_value(arg, "%s.arguments[%d]" % (instr_path, index), expected)
            if t is not None and not types_equal(t, result):
                errors.append("%s.type: dispatch type does not match export result" % instr_path)
        elif kind == "region_alloc":
            if not _check_keys(
                instruction, ("kind", "id", "region", "allocator", "type"), instr_path, errors
            ):
                continue
            region = instruction["region"]
            allocator = instruction["allocator"]
            if not _is_ident(region):
                errors.append("%s.region: expected identifier" % instr_path)
            if not _is_ident(allocator):
                errors.append("%s.allocator: expected identifier" % instr_path)
            if (region, allocator) not in region_alloc_regions:
                errors.append(
                    "%s: no region of kind region_alloc declares name %r and allocator %r"
                    % (instr_path, region, allocator)
                )
            if t is not None and t != type_unit:
                errors.append("%s.type: region_alloc yields unit" % instr_path)
        elif kind == "variant_payload":
            if not _check_optional_keys(
                instruction,
                ("kind", "id", "scrutinee", "variant", "index", "type"),
                ("name",),
                instr_path,
                errors,
            ):
                continue
            if "name" in instruction and not _is_ident(instruction["name"]):
                errors.append("%s.name: expected identifier" % instr_path)
            scrutinee = get_value(instruction["scrutinee"], instr_path + ".scrutinee")
            if scrutinee is None:
                continue
            if scrutinee.get("kind") != "enum":
                errors.append("%s.scrutinee: variant_payload requires an enum scrutinee" % instr_path)
                continue
            decl = context["enums_by_name"].get(scrutinee.get("name"))
            if decl is None:
                errors.append("%s.scrutinee: unresolved enum %r" % (instr_path, scrutinee.get("name")))
                continue
            enum_params = [p["name"] for p in decl.get("generic_params", []) if isinstance(p, dict)]
            type_args = scrutinee.get("args", [])
            if len(enum_params) != len(type_args):
                errors.append("%s.scrutinee: enum type arguments do not match generic parameters" % instr_path)
                continue
            variant = None
            for candidate in decl.get("variants", []):
                if isinstance(candidate, dict) and candidate.get("name") == instruction["variant"]:
                    variant = candidate
                    break
            if variant is None:
                errors.append("%s.variant: unresolved variant %r" % (instr_path, instruction["variant"]))
                continue
            index = instruction["index"]
            variant_payload = [substitute_type(p, dict(zip(enum_params, type_args))) for p in variant.get("payload", [])]
            if not _is_int(index) or index < 0 or index >= len(variant_payload):
                errors.append("%s.index: out of range for variant payload" % instr_path)
                continue
            if t is not None and not types_equal(t, variant_payload[index]):
                errors.append("%s.type: does not match the variant payload type" % instr_path)
        elif kind == "scrutinee_field":
            if not _check_keys(
                instruction,
                ("kind", "id", "scrutinee", "path", "type"),
                instr_path,
                errors,
            ):
                continue
            path_items = instruction["path"]
            if not isinstance(path_items, list) or not path_items:
                errors.append("%s.path: expected non-empty array" % instr_path)
                continue
            for index, item in enumerate(path_items):
                if not _is_ident(item):
                    errors.append("%s.path[%d]: expected identifier" % (instr_path, index))
            scrutinee_type = get_value(instruction["scrutinee"], instr_path + ".scrutinee")
            if scrutinee_type is None:
                continue
            current = scrutinee_type
            ok = True
            for index, item in enumerate(path_items):
                if not _is_ident(item):
                    ok = False
                    break
                if not isinstance(current, dict) or current.get("kind") != "record":
                    errors.append(
                        "%s.path[%d]: scrutinee_field path step requires a record value type"
                        % (instr_path, index)
                    )
                    ok = False
                    break
                matched = None
                for field in current.get("fields", []):
                    if isinstance(field, dict) and field.get("name") == item:
                        matched = field
                        break
                if matched is None:
                    errors.append(
                        "%s.path[%d]: field %r does not exist in the record value type"
                        % (instr_path, index, item)
                    )
                    ok = False
                    break
                current = matched.get("type")
            if ok and t is not None and not types_equal(t, current):
                errors.append(
                    "%s.type: does not match the type of the field selected by path" % instr_path
                )
        elif kind == "unsupported_construct":
            if not _check_keys(
                instruction, ("kind", "id", "construct", "source_text", "type"), instr_path, errors
            ):
                continue
            construct = instruction["construct"]
            source_text = instruction["source_text"]
            if construct not in UNSUPPORTED_CONSTRUCTS:
                errors.append(
                    "%s.construct: unsupported_construct is permitted only for load and unload"
                    % instr_path
                )
            elif not isinstance(source_text, str):
                errors.append("%s.source_text: expected canonical text" % instr_path)
            elif construct == "load":
                if not re.match(r'^load "[^"\n]+"$', source_text):
                    errors.append(r'%s.source_text: expected canonical text load "<path>"' % instr_path)
            else:
                if not re.match(r"^unload [A-Za-z_][A-Za-z0-9_]*$", source_text):
                    errors.append("%s.source_text: expected canonical text unload NAME" % instr_path)
            if t is not None and t != type_unit:
                errors.append("%s.type: unsupported_construct yields unit" % instr_path)

    # generic param binding rule for function types
    allowed_params = generic_param_names
    for value_id, value_type in value_types.items():
        used = set()
        collect_param_names(value_type, used)
        for name in sorted(used - allowed_params):
            errors.append(
                "%s: type references undeclared generic parameter %s" % (path, name)
            )

    # terminators
    entry_block = function["entry_block"]
    if not isinstance(entry_block, str) or not BLOCK_ID_RE.match(entry_block):
        errors.append("%s.entry_block: expected b<digits>" % path)
    elif entry_block not in blocks_by_id:
        errors.append("%s.entry_block: unresolved block %s" % (path, entry_block))
    elif block_params.get(entry_block):
        errors.append("%s.entry_block: entry block must not declare parameters" % path)

    expected_result = signature[1] if signature is not None else None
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
            get_value(terminator["value"], tpath + ".value", expected_result)
        elif kind == "br":
            if not _check_keys(terminator, ("kind", "target", "args"), tpath, errors):
                continue
            edge = {"target": terminator["target"], "args": terminator["args"]}
            check_edge(edge, tpath, None)
        elif kind == "cond_br":
            if not _check_keys(terminator, ("kind", "cond", "then", "else"), tpath, errors):
                continue
            get_value(terminator["cond"], tpath + ".cond", {"kind": "bool"})
            for field in ("then", "else"):
                check_edge(terminator[field], "%s.%s" % (tpath, field), None)
        elif kind == "switch":
            if not _check_optional_keys(
                terminator, ("kind", "scrutinee", "arms"), ("default",), tpath, errors
            ):
                continue
            scrutinee_path = tpath + ".scrutinee"
            scrutinee_type = get_value(terminator["scrutinee"], scrutinee_path)
            arms = terminator["arms"]
            if not isinstance(arms, list) or not arms:
                errors.append("%s.arms: expected non-empty array" % tpath)
                continue
            seen_variants = set()
            seen_values = set()
            catch_all = False
            catch_all_count = 0
            record_irrefutable_count = 0
            variant_payloads = {}
            enum_decl = None
            if scrutinee_type is not None and scrutinee_type.get("kind") == "enum":
                enum_decl = context["enums_by_name"].get(scrutinee_type.get("name"))
            for arm_index, arm in enumerate(arms):
                apath = "%s.arms[%d]" % (tpath, arm_index)
                if not isinstance(arm, dict):
                    errors.append("%s: expected object" % apath)
                    continue
                pattern_kind = arm.get("pattern_kind")
                if pattern_kind not in PATTERN_KINDS:
                    errors.append("%s.pattern_kind: value is not in the closed set" % apath)
                    continue
                if pattern_kind == "variant":
                    expected_keys = ("pattern_kind", "variant", "payload_count", "target", "args")
                elif pattern_kind == "wildcard":
                    expected_keys = ("pattern_kind", "target", "args")
                elif pattern_kind == "record":
                    expected_keys = ("pattern_kind", "record_name", "fields", "target", "args")
                else:
                    expected_keys = ("pattern_kind", "value", "target", "args")
                if not _check_keys(arm, expected_keys, apath, errors):
                    continue
                edge = {"target": arm["target"], "args": arm["args"]}
                check_edge(edge, apath, None)
                if pattern_kind == "variant":
                    if scrutinee_type is None:
                        continue
                    if scrutinee_type.get("kind") != "enum" or enum_decl is None:
                        errors.append("%s.variant: variant pattern requires an enum scrutinee" % apath)
                        continue
                    variant_name = arm["variant"]
                    if not _is_ident(variant_name):
                        errors.append("%s.variant: expected identifier" % apath)
                        continue
                    variant = None
                    for candidate in enum_decl.get("variants", []):
                        if isinstance(candidate, dict) and candidate.get("name") == variant_name:
                            variant = candidate
                            break
                    if variant is None:
                        errors.append("%s.variant: unresolved variant %r" % (apath, variant_name))
                        continue
                    if variant_name in seen_variants:
                        errors.append("%s.variant: duplicate arm for variant %s" % (apath, variant_name))
                    seen_variants.add(variant_name)
                    payload_count = arm["payload_count"]
                    if not _is_int(payload_count) or payload_count < 0:
                        errors.append("%s.payload_count: expected non-negative integer" % apath)
                    elif payload_count != len(variant.get("payload", [])):
                        errors.append("%s.payload_count: does not match variant payload arity" % apath)
                    variant_payloads[variant_name] = len(variant.get("payload", []))
                elif pattern_kind == "int":
                    if scrutinee_type is None:
                        continue
                    if scrutinee_type.get("kind") != "i64":
                        errors.append("%s: int pattern requires an i64 scrutinee" % apath)
                    value = arm["value"]
                    if not _is_int(value) or value < I64_MIN or value > I64_MAX:
                        errors.append("%s.value: expected i64 integer" % apath)
                    elif ("int", value) in seen_values:
                        errors.append("%s.value: duplicate int arm" % apath)
                    else:
                        seen_values.add(("int", value))
                elif pattern_kind == "text":
                    if scrutinee_type is None:
                        continue
                    if scrutinee_type.get("kind") != "text":
                        errors.append("%s: text pattern requires a text scrutinee" % apath)
                    value = arm["value"]
                    if not isinstance(value, str):
                        errors.append("%s.value: expected text string" % apath)
                    elif ("text", value) in seen_values:
                        errors.append("%s.value: duplicate text arm" % apath)
                    else:
                        seen_values.add(("text", value))
                elif pattern_kind == "bool":
                    if scrutinee_type is None:
                        continue
                    if scrutinee_type.get("kind") != "bool":
                        errors.append("%s: bool pattern requires a bool scrutinee" % apath)
                    value = arm["value"]
                    if not isinstance(value, bool):
                        errors.append("%s.value: expected bool" % apath)
                    elif ("bool", value) in seen_values:
                        errors.append("%s.value: duplicate bool arm" % apath)
                    else:
                        seen_values.add(("bool", value))
                elif pattern_kind == "ident":
                    if not _is_ident(arm["value"]):
                        errors.append("%s.value: expected identifier" % apath)
                    if catch_all_count >= 1:
                        errors.append(
                            "%s: at most one catch-all wildcard/ident arm is allowed" % apath
                        )
                    catch_all_count += 1
                    catch_all = True
                elif pattern_kind == "record":
                    record_name = arm["record_name"]
                    if not _is_ident(record_name):
                        errors.append("%s.record_name: expected identifier" % apath)
                    elif records is not None and record_name not in records:
                        errors.append(
                            "%s.record_name: unresolved record declaration %r" % (apath, record_name)
                        )
                    scrutinee_record = None
                    if scrutinee_type is not None:
                        if (
                            not isinstance(scrutinee_type, dict)
                            or scrutinee_type.get("kind") != "record"
                        ):
                            errors.append("%s: record pattern requires a record scrutinee" % apath)
                        else:
                            scrutinee_record = scrutinee_type
                    record_irrefutable = True
                    arm_fields = arm["fields"]
                    if not isinstance(arm_fields, list) or not arm_fields:
                        errors.append("%s.fields: expected non-empty array" % apath)
                        record_irrefutable = False
                    else:
                        seen_fields = set()
                        for field_index, field in enumerate(arm_fields):
                            fpath = "%s.fields[%d]" % (apath, field_index)
                            if not _check_keys(field, ("name", "pattern"), fpath, errors):
                                record_irrefutable = False
                                continue
                            field_name = field["name"]
                            if not _is_ident(field_name):
                                errors.append("%s.name: expected identifier" % fpath)
                                record_irrefutable = False
                                continue
                            if field_name in seen_fields:
                                errors.append(
                                    "%s.name: duplicate field pattern %s" % (fpath, field_name)
                                )
                                record_irrefutable = False
                                continue
                            seen_fields.add(field_name)
                            field_type = None
                            if isinstance(scrutinee_record, dict):
                                for candidate in scrutinee_record.get("fields", []):
                                    if (
                                        isinstance(candidate, dict)
                                        and candidate.get("name") == field_name
                                    ):
                                        field_type = candidate.get("type")
                                        break
                                if field_type is None:
                                    errors.append(
                                        "%s.name: field %r does not exist in the scrutinee record type"
                                        % (fpath, field_name)
                                    )
                            sub = validate_pattern(
                                field["pattern"],
                                field_type,
                                fpath + ".pattern",
                                errors,
                                records,
                                context["enums_by_name"],
                            )
                            if sub is not True:
                                record_irrefutable = False
                    if record_irrefutable:
                        record_irrefutable_count += 1
                        if record_irrefutable_count > 1:
                            errors.append(
                                "%s: at most one irrefutable record arm is allowed" % apath
                            )
                        catch_all = True
                else:  # wildcard
                    if catch_all_count >= 1:
                        errors.append(
                            "%s: at most one catch-all wildcard/ident arm is allowed" % apath
                        )
                    catch_all_count += 1
                    catch_all = True
            has_default = "default" in terminator
            if has_default:
                check_edge(terminator["default"], tpath + ".default", None)
                if catch_all:
                    errors.append(
                        "%s.default: default must be absent when a catch-all arm is present" % tpath
                    )
            exhaustive = False
            if scrutinee_type is not None:
                if scrutinee_type.get("kind") == "enum" and enum_decl is not None:
                    all_variants = {
                        v.get("name")
                        for v in enum_decl.get("variants", [])
                        if isinstance(v, dict)
                    }
                    exhaustive = bool(all_variants) and seen_variants == all_variants
                elif scrutinee_type.get("kind") == "bool":
                    exhaustive = seen_values >= {("bool", True), ("bool", False)}
                elif catch_all:
                    exhaustive = True
            if catch_all:
                exhaustive = True
            if exhaustive and has_default:
                errors.append(
                    "%s.default: default must be absent when the match is exhaustive" % tpath
                )
            if not exhaustive and not has_default:
                errors.append(
                    "%s.default: default is required when the match is not exhaustive" % tpath
                )
        else:  # unreachable
            if not _check_keys(terminator, ("kind",), tpath, errors):
                continue


def _find_decl(context, symbol):
    for decl in context.get("decls_by_symbol", {}).values():
        if isinstance(decl, dict) and decl.get("symbol_id") == symbol:
            return decl
    return None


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
            "file is not in canonical JCS form; expected %d canonical bytes" % len(canonical)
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
    if expected.get("canonicalization_version") != CANONICAL_FORM_VERSION:
        print("ERROR: expected-tir-hashes.json has an unsupported canonicalization version", file=sys.stderr)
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


def _sample_types():
    return {
        "i64": {"kind": "i64"},
        "bool": {"kind": "bool"},
        "unit": {"kind": "unit"},
        "f64": {"kind": "f64"},
        "text": {"kind": "text"},
        "bytes": {"kind": "bytes"},
        "allocator": {"kind": "allocator"},
        "record": {
            "kind": "record",
            "fields": [{"name": "x", "type": {"kind": "i64"}}],
        },
        "enum": {"kind": "enum", "name": "Color", "args": []},
        "tuple": {"kind": "tuple", "elements": [{"kind": "i64"}, {"kind": "bool"}]},
        "array": {"kind": "array", "element": {"kind": "i64"}, "size": 2},
        "slice": {"kind": "slice", "element": {"kind": "i64"}},
        "linear": {"kind": "linear", "element": {"kind": "i64"}},
        "atomic": {"kind": "atomic", "element": {"kind": "i64"}},
        "borrow": {
            "kind": "borrow",
            "region": "r_a",
            "mutable": False,
            "target": {"kind": "i64"},
        },
        "fn": {
            "kind": "fn",
            "params": [{"kind": "i64"}],
            "result": {"kind": "i64"},
        },
        "param": {"kind": "param", "name": "T"},
    }


def _sample_document(fixture="self-test"):
    t = _sample_types()
    return {
        "tir_schema_version": TIR_SCHEMA_VERSION,
        "canonical_form_version": CANONICAL_FORM_VERSION,
        "source_revision": "fixture:%s" % fixture,
        "module": {
            "module_id": "m.self.test",
            "generation_id": "gen-0000",
            "module_name": "self_test",
            "aliasing": "tree_borrows",
            "export_table": {"schema_version": TIR_SCHEMA_VERSION, "exports": []},
            "declarations": [
                {
                    "kind": "fn",
                    "symbol_id": "sym.self.main",
                    "name": "main",
                    "function_id": "f0",
                }
            ],
            "metadata": {
                "compile_time_budgets": {
                    "recursion_depth": {"limit": 128, "source": "default"},
                    "type_length": {"limit": 1048576, "source": "default"},
                    "const_eval_fuel": {"limit": 1000000, "source": "default"},
                },
                "monomorphization_caps": {
                    "instantiation_depth": {"limit": 128, "source": "default"},
                    "specializations_per_item": {"limit": 1024, "source": "default"},
                    "code_size_bytes": {"limit": 67108864, "source": "default"},
                    "build_time_seconds": {"limit": 300, "source": "default"},
                },
                "specializations": [],
            },
            "functions": [
                {
                    "id": "f0",
                    "symbol_id": "sym.self.main",
                    "display_name": "main",
                    "visibility": "public",
                    "signature": {"params": [t["i64"]], "result": t["i64"]},
                    "arguments": [{"id": "v0", "name": "p0", "type": t["i64"]}],
                    "entry_block": "b0",
                    "regions": [
                        {
                            "id": "r0",
                            "kind": "function_body",
                            "blocks": [
                                {
                                    "id": "b0",
                                    "params": [],
                                    "instructions": [
                                        {
                                            "kind": "const",
                                            "id": "v1",
                                            "type": t["i64"],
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
                    "effects": [],
                    "generic_params": [],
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
    expect(
        "jcs-utf16-surrogate-order",
        canonical_json({"\uffff": 1, "\U0001f600": 2})
        == '{"\U0001f600":2,"\uffff":1}'.encode("utf-8"),
    )
    expect(
        "jcs-string-escapes",
        canonical_json({"s": 'q"b\\c\n\u0001\u00e9'})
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
        + b"\x00\x00\x00\x050.0.5"
        + b"\x00\x00\x00\x050.0.5"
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
    expect("hash-digest-value", record["digest"] == hashlib.sha256(manual).hexdigest())
    changed = _sample_document()
    changed["tir_schema_version"] = "0.0.1"
    expect("hash-version-bound", tir_hash_record(changed)["digest"] != record["digest"])
    changed = _sample_document()
    changed["source_revision"] = "fixture:self-test-2"
    expect("hash-source-revision-bound", tir_hash_record(changed)["digest"] != record["digest"])
    try:
        tir_hash_record(sample, "md5")
        expect("hash-unknown-algorithm-rejected", False)
    except CanonicalizationError:
        expect("hash-unknown-algorithm-rejected", True)

    # Case 5: structural validation of the closed-world schema v0.0.2.
    expect("validate-sample-ok", validate_document(_sample_document()) == [])

    def mutation(name, mutate, expect_rejected=True):
        doc = _sample_document()
        mutate(doc)
        rejected = bool(validate_document(doc))
        expect(name, rejected if expect_rejected else not rejected)

    mutation(
        "validate-coverage-closed-set",
        lambda d: d["module"]["functions"][0]["coverage"].__setitem__("effects", "probably"),
    )
    mutation(
        "validate-closed-world",
        lambda d: d["module"]["functions"][0].__setitem__("unknown_field", 1),
    )
    mutation("validate-required-version", lambda d: d.__delitem__("tir_schema_version"))
    mutation(
        "validate-version-0.0.1-rejected",
        lambda d: d.__setitem__("tir_schema_version", "0.0.1"),
    )
    mutation(
        "validate-canonical-form-version-0.0.1-rejected",
        lambda d: d.__setitem__("canonical_form_version", "0.0.1"),
    )
    mutation(
        "validate-block-reference",
        lambda d: d["module"]["functions"][0].__setitem__("entry_block", "b9"),
    )
    mutation(
        "validate-coverage-presence",
        lambda d: d["module"]["functions"][0]["regions"][0].__delitem__("coverage"),
    )
    mutation(
        "validate-metadata-presence",
        lambda d: d["module"].__delitem__("metadata"),
    )
    mutation(
        "validate-metadata-budget-field",
        lambda d: d["module"]["metadata"]["compile_time_budgets"].__delitem__("const_eval_fuel"),
    )
    mutation(
        "validate-metadata-source-closed-set",
        lambda d: d["module"]["metadata"]["monomorphization_caps"]["build_time_seconds"].__setitem__(
            "source", "unknown"
        ),
    )
    mutation(
        "validate-metadata-build-time-seconds-source-required",
        lambda d: d["module"]["metadata"]["monomorphization_caps"]["build_time_seconds"].__delitem__(
            "source"
        ),
    )
    mutation(
        "validate-type-kind-closed-set",
        lambda d: d["module"]["functions"][0]["signature"]["result"].__setitem__("kind", "i32"),
    )
    mutation(
        "validate-op-closed-set",
        lambda d: d["module"]["functions"][0]["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "binop",
                "id": "v9",
                "op": "pow",
                "operands": ["v0", "v0"],
                "type": {"kind": "i64"},
            }
        ),
    )
    mutation(
        "validate-f64-number-rejected",
        lambda d: d["module"]["functions"][0]["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "const",
                "id": "v9",
                "type": {"kind": "f64"},
                "value": 1.5,
            }
        ),
    )
    mutation(
        "validate-unsupported-construct-allowlist",
        lambda d: d["module"]["functions"][0]["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "unsupported_construct",
                "id": "v9",
                "construct": "macro",
                "source_text": "macro m",
                "type": {"kind": "unit"},
            }
        ),
    )
    mutation(
        "validate-specializations-sorted",
        lambda d: d["module"]["metadata"].__setitem__(
            "specializations",
            [
                {
                    "identity": "sym.b[f64]",
                    "symbol_id": "sym.b",
                    "type_args": [{"kind": "f64"}],
                },
                {
                    "identity": "sym.a[i64]",
                    "symbol_id": "sym.a",
                    "type_args": [{"kind": "i64"}],
                },
            ],
        ),
    )
    mutation(
        "validate-identity-format",
        lambda d: d["module"]["metadata"].__setitem__(
            "specializations",
            [
                {
                    "identity": "sym.self.main()",
                    "symbol_id": "sym.self.main",
                    "type_args": [{"kind": "i64"}],
                }
            ],
        ),
    )

    def add_join_block(d):
        blocks = d["module"]["functions"][0]["regions"][0]["blocks"]
        blocks.append(
            {
                "id": "b1",
                "params": [{"id": "v7", "type": {"kind": "i64"}}],
                "instructions": [],
                "terminator": {"kind": "return", "value": "v7"},
            }
        )
        blocks[0]["terminator"] = {
            "kind": "br",
            "target": "b1",
            "args": ["v0"],
        }

    mutation("validate-edge-args-match-params", add_join_block, expect_rejected=False)

    def bad_edge_args(d):
        add_join_block(d)
        blocks = d["module"]["functions"][0]["regions"][0]["blocks"]
        blocks[0]["terminator"]["args"] = []

    mutation("validate-edge-args-count-mismatch", bad_edge_args)

    def bad_edge_type(d):
        add_join_block(d)
        blocks = d["module"]["functions"][0]["regions"][0]["blocks"]
        blocks[1]["params"][0]["type"] = {"kind": "bool"}
        blocks[0]["terminator"]["args"] = ["v1"]

    mutation("validate-edge-args-type-mismatch", bad_edge_type)

    def non_exhaustive_switch(d):
        fn = d["module"]["functions"][0]
        fn["signature"]["result"] = {"kind": "enum", "name": "Color", "args": []}
        fn["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "variant",
                "id": "v2",
                "enum": "Color",
                "variant": "red",
                "payload": [],
                "type": {"kind": "enum", "name": "Color", "args": []},
            }
        )
        fn["regions"][0]["blocks"][0]["terminator"] = {
            "kind": "switch",
            "scrutinee": "v2",
            "arms": [
                {
                    "pattern_kind": "variant",
                    "variant": "red",
                    "payload_count": 0,
                    "target": "b1",
                    "args": [],
                }
            ],
        }
        fn["regions"][0]["blocks"].append(
            {
                "id": "b1",
                "instructions": [],
                "terminator": {"kind": "return", "value": "v2"},
            }
        )

    mutation("validate-switch-default-required", non_exhaustive_switch)

    def exhaustive_switch_with_default(d):
        non_exhaustive_switch(d)
        term = d["module"]["functions"][0]["regions"][0]["blocks"][0]["terminator"]
        term["default"] = {"target": "b1", "args": []}

    mutation("validate-switch-default-absent-when-exhaustive", exhaustive_switch_with_default)

    # Case 5b: schema 0.0.3 additions - argument names, record aliases,
    # scrutinee_field and record switch patterns.
    mutation(
        "validate-argument-name-required",
        lambda d: d["module"]["functions"][0]["arguments"][0].__delitem__("name"),
    )

    def duplicate_argument_name(d):
        fn = d["module"]["functions"][0]
        fn["signature"]["params"].append({"kind": "i64"})
        fn["arguments"].append({"id": "v6", "name": "p0", "type": {"kind": "i64"}})

    mutation("validate-argument-name-unique", duplicate_argument_name)

    alias_box_type = {
        "kind": "record",
        "name": "Box",
        "args": [{"kind": "i64"}],
        "fields": [{"name": "item", "type": {"kind": "i64"}}],
    }
    box_decl = {
        "kind": "record",
        "symbol_id": "sym.record.box",
        "name": "Box",
        "generic_params": [{"name": "T"}],
        "fields": [{"name": "item", "type": {"kind": "param", "name": "T"}}],
    }

    def with_box_alias(d):
        d["module"]["declarations"].append(box_decl)
        fn = d["module"]["functions"][0]
        fn["signature"]["params"][0] = alias_box_type
        fn["arguments"][0]["type"] = alias_box_type

    mutation("validate-record-alias-roundtrip", with_box_alias, expect_rejected=False)

    def with_box_alias_no_args(d):
        d["module"]["declarations"].append(box_decl)
        fn = d["module"]["functions"][0]
        half = dict(alias_box_type)
        half.pop("args")
        fn["signature"]["params"][0] = half
        fn["arguments"][0]["type"] = half

    mutation("validate-record-alias-name-without-args-rejected", with_box_alias_no_args)

    def with_box_alias_wrong_fields(d):
        d["module"]["declarations"].append(box_decl)
        fn = d["module"]["functions"][0]
        wrong = {
            "kind": "record",
            "name": "Box",
            "args": [{"kind": "i64"}],
            "fields": [{"name": "item", "type": {"kind": "bool"}}],
        }
        fn["signature"]["params"][0] = wrong
        fn["arguments"][0]["type"] = wrong

    mutation("validate-record-alias-fields-mismatch-rejected", with_box_alias_wrong_fields)
    expect("render-type-record-alias", render_type(alias_box_type) == "Box<i64>")

    card_decl = {
        "kind": "record",
        "symbol_id": "sym.record.card",
        "name": "card",
        "generic_params": [],
        "fields": [
            {"name": "num", "type": {"kind": "i64"}},
            {"name": "tag", "type": {"kind": "bool"}},
        ],
    }
    card_type = {
        "kind": "record",
        "fields": [
            {"name": "num", "type": {"kind": "i64"}},
            {"name": "tag", "type": {"kind": "bool"}},
        ],
    }

    def record_scrutinee_doc():
        d = _sample_document()
        d["module"]["declarations"].append(card_decl)
        fn = d["module"]["functions"][0]
        fn["signature"]["params"][0] = card_type
        fn["arguments"][0]["type"] = card_type
        return d

    def with_scrutinee_field(d=None):
        d = record_scrutinee_doc() if d is None else d
        fn = d["module"]["functions"][0]
        fn["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "scrutinee_field",
                "id": "v2",
                "scrutinee": "v0",
                "path": ["num"],
                "type": {"kind": "i64"},
            }
        )
        fn["regions"][0]["blocks"][0]["terminator"] = {"kind": "return", "value": "v2"}
        return d

    expect(
        "validate-scrutinee-field-valid",
        validate_document(with_scrutinee_field()) == [],
    )

    def bad_scrutinee_field():
        d = record_scrutinee_doc()
        fn = d["module"]["functions"][0]
        fn["regions"][0]["blocks"][0]["instructions"].append(
            {
                "kind": "scrutinee_field",
                "id": "v2",
                "scrutinee": "v0",
                "path": ["missing"],
                "type": {"kind": "i64"},
            }
        )
        fn["regions"][0]["blocks"][0]["terminator"] = {"kind": "return", "value": "v2"}
        return d

    expect(
        "validate-scrutinee-field-bad-path-rejected",
        bool(validate_document(bad_scrutinee_field())),
    )

    def record_pattern_doc(fields, extra_arms=None, with_default=False):
        d = record_scrutinee_doc()
        fn = d["module"]["functions"][0]
        blocks = fn["regions"][0]["blocks"]
        blocks.append(
            {
                "id": "b1",
                "instructions": [],
                "terminator": {"kind": "return", "value": "v1"},
            }
        )
        term = {
            "kind": "switch",
            "scrutinee": "v0",
            "arms": [
                {
                    "pattern_kind": "record",
                    "record_name": "card",
                    "fields": fields,
                    "target": "b1",
                    "args": [],
                }
            ],
        }
        for arm in extra_arms or []:
            term["arms"].append(arm)
        if with_default:
            term["default"] = {"target": "b1", "args": []}
        blocks[0]["terminator"] = term
        return d

    irrefutable_fields = [
        {"name": "num", "pattern": {"kind": "ident", "name": "k"}},
        {"name": "tag", "pattern": {"kind": "wildcard"}},
    ]
    refutable_fields = [
        {"name": "num", "pattern": {"kind": "int", "value": 1}},
        {"name": "tag", "pattern": {"kind": "wildcard"}},
    ]
    wildcard_arm = {"pattern_kind": "wildcard", "target": "b1", "args": []}
    ident_arm = {
        "pattern_kind": "ident",
        "value": "other",
        "target": "b1",
        "args": [],
    }
    expect(
        "validate-record-pattern-irrefutable-single-arm",
        validate_document(record_pattern_doc(irrefutable_fields)) == [],
    )
    expect(
        "validate-record-pattern-irrefutable-followed-by-wildcard",
        validate_document(record_pattern_doc(irrefutable_fields, extra_arms=[wildcard_arm])) == [],
    )
    expect(
        "validate-record-pattern-irrefutable-followed-by-ident",
        validate_document(record_pattern_doc(irrefutable_fields, extra_arms=[ident_arm])) == [],
    )
    expect(
        "validate-switch-two-catch-all-wildcard-ident-rejected",
        bool(
            validate_document(
                record_pattern_doc(irrefutable_fields, extra_arms=[wildcard_arm, ident_arm])
            )
        ),
    )
    record_irrefutable_arm = {
        "pattern_kind": "record",
        "record_name": "card",
        "fields": irrefutable_fields,
        "target": "b1",
        "args": [],
    }
    expect(
        "validate-record-pattern-two-irrefutable-record-arms-rejected",
        bool(
            validate_document(
                record_pattern_doc(irrefutable_fields, extra_arms=[record_irrefutable_arm])
            )
        ),
    )
    expect(
        "validate-record-pattern-refutable-default-required",
        bool(validate_document(record_pattern_doc(refutable_fields))),
    )
    expect(
        "validate-record-pattern-refutable-with-default",
        validate_document(record_pattern_doc(refutable_fields, with_default=True)) == [],
    )

    # Case 5c: schema 0.0.4 additions - trait method parameter names,
    # argument modifiers and impl method generic parameter scope.
    def trait_impl_doc():
        d = _sample_document()
        t = _sample_types()
        d["module"]["declarations"] = [
            {
                "kind": "trait",
                "symbol_id": "sym.trait.stamp",
                "name": "stamp",
                "generic_params": [{"name": "t"}],
                "methods": [
                    {
                        "name": "stamp",
                        "signature": {
                            "params": [
                                {"name": "item", "type": {"kind": "param", "name": "t"}}
                            ],
                            "result": t["text"],
                        },
                        "effects": [],
                    }
                ],
            },
            {
                "kind": "impl",
                "symbol_id": "sym.impl.stamp_t",
                "name": "stamp_t",
                "generic_params": [{"name": "t"}],
                "trait_name": "stamp",
                "for_type": {"kind": "param", "name": "t"},
                "methods": ["f0"],
            },
            {
                "kind": "fn",
                "symbol_id": "sym.self.main",
                "name": "stamp",
                "function_id": "f0",
            },
        ]
        fn = d["module"]["functions"][0]
        fn["display_name"] = "stamp"
        fn["signature"] = {
            "params": [{"kind": "param", "name": "t"}],
            "result": t["text"],
        }
        fn["arguments"] = [
            {"id": "v0", "name": "item", "type": {"kind": "param", "name": "t"}}
        ]
        fn["regions"][0]["blocks"][0]["instructions"] = [
            {"kind": "const", "id": "v1", "type": t["text"], "value": "stamped"}
        ]
        return d

    expect("validate-trait-signature-named-param", validate_document(trait_impl_doc()) == [])

    def trait_sig_missing_name():
        d = trait_impl_doc()
        del d["module"]["declarations"][0]["methods"][0]["signature"]["params"][0]["name"]
        return validate_document(d)

    expect("validate-trait-signature-param-name-required", bool(trait_sig_missing_name()))

    def trait_sig_duplicate_name():
        d = trait_impl_doc()
        params = d["module"]["declarations"][0]["methods"][0]["signature"]["params"]
        params.append({"name": "item", "type": {"kind": "param", "name": "t"}})
        return validate_document(d)

    expect("validate-trait-signature-param-name-unique", bool(trait_sig_duplicate_name()))

    for modifier in ("move", "allocator", "grant"):
        mutation(
            "validate-argument-modifier-%s" % modifier,
            lambda d, m=modifier: d["module"]["functions"][0]["arguments"][0].__setitem__(
                "modifier", m
            ),
            expect_rejected=False,
        )
    mutation(
        "validate-argument-modifier-closed-set",
        lambda d: d["module"]["functions"][0]["arguments"][0].__setitem__("modifier", "borrow"),
    )

    def impl_own_generic_doc():
        d = trait_impl_doc()
        fn = d["module"]["functions"][0]
        fn["generic_params"] = [{"name": "u"}]
        fn["signature"]["params"].append({"kind": "param", "name": "u"})
        fn["arguments"].append({"id": "v6", "name": "extra", "type": {"kind": "param", "name": "u"}})
        fn["regions"][0]["blocks"][0]["terminator"] = {"kind": "return", "value": "v1"}
        return d

    expect(
        "validate-impl-method-own-generic-param-distinct",
        validate_document(impl_own_generic_doc()) == [],
    )

    def impl_duplicate_generic_param():
        d = impl_own_generic_doc()
        fn = d["module"]["functions"][0]
        fn["generic_params"] = [{"name": "t"}]
        fn["signature"]["params"] = [{"kind": "param", "name": "t"}]
        fn["arguments"] = [
            {"id": "v0", "name": "item", "type": {"kind": "param", "name": "t"}}
        ]
        return validate_document(d)

    expect("validate-impl-method-generic-param-duplicate", bool(impl_duplicate_generic_param()))

    def impl_scope_not_leaked():
        d = trait_impl_doc()
        d["module"]["declarations"] = [
            decl for decl in d["module"]["declarations"] if decl["kind"] != "impl"
        ]
        return validate_document(d)

    expect("validate-impl-method-generic-scope-not-leaked", bool(impl_scope_not_leaked()))

    # Case 6: type substitution and specialization identity rendering.
    t = _sample_types()
    expect(
        "render-type-scalar",
        render_type(t["i64"]) == "i64" and render_type(t["param"]) == "T",
    )
    expect(
        "render-type-compound",
        render_type(t["tuple"]) == "(i64,bool)"
        and render_type(t["array"]) == "[i64;2]"
        and render_type(t["atomic"]) == "atomic<i64>"
        and render_type(t["borrow"]) == "&r_a i64",
    )
    expect(
        "substitute-param",
        substitute_type(
            {"kind": "enum", "name": "Box", "args": [{"kind": "param", "name": "T"}]},
            {"T": {"kind": "i64"}},
        )
        == {"kind": "enum", "name": "Box", "args": [{"kind": "i64"}]},
    )
    expect(
        "const-value-rules",
        validate_document(
            _mutate_const_value(_sample_document(), "f64", "1.25")
        ) == []
        and bool(
            validate_document(
                _mutate_const_value(_sample_document(), "f64", "1e3")
            )
        ),
    )

    print("self-test: %d passed, %d failed" % (passed, len(failures)))
    for failure in failures:
        print("FAIL %s" % failure)
    return 0 if not failures else 1


def _mutate_const_value(document, kind, value):
    function = document["module"]["functions"][0]
    function["signature"]["result"] = {"kind": kind}
    instruction = function["regions"][0]["blocks"][0]["instructions"][0]
    instruction["type"] = {"kind": kind}
    instruction["value"] = value
    return document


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
