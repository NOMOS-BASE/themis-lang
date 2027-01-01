#!/usr/bin/env python3
"""Projection from a canonical TIR 0.0.9 document (DB-0.1 subset) to a
THEMIS-BYTECODE-001 container in the JSON framing projection of spec 2.

Only the closed DB-1.0 execution subset of the reference TIR evaluator is
projected: DB-0.1 (const/let/binop(add, sub, mul, eq, lt)/call, return and
cond_br) plus the TIR 0.0.9 WP-27 constructs `const` text/bytes,
`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and
`call_indirect`. Anything else raises UnsupportedProjection instead of being
approximated. `byte_text` and the other 0.0.8 text/bytes primitives remain
outside DB-1.0.
"""

from __future__ import annotations

import json

SUPPORTED_BINOPS = ("add", "sub", "mul", "eq", "lt")
SUPPORTED_TYPES = ("i64", "bool", "unit", "text", "bytes", "fn")
OBLIGATIONS = ("ownership", "lifetime", "effect", "capability")
MAGIC = "THEMISVM"
FORMAT_VERSION = "0.0.2"
SCHEMA_VERSION = "0.0.2"
REQUIRED_TAG = 0x0001
CODE_TAG = 0x0002
REQUIRED_BIT = 1


class UnsupportedProjection(Exception):
    """The TIR document is outside the closed DB-0.1 bytecode projection."""


def canonical_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("ascii")


def type_kind(ty) -> str:
    kind = ty.get("kind") if isinstance(ty, dict) else None
    if kind not in SUPPORTED_TYPES:
        raise UnsupportedProjection("type kind %r is outside DB-0.1" % (kind,))
    return kind


def convert_instruction(instruction) -> dict:
    kind = instruction.get("kind")
    ident = instruction.get("id")
    if not isinstance(ident, str) or not ident:
        raise UnsupportedProjection("instruction without id")
    if kind == "const":
        ty = type_kind(instruction.get("type"))
        raw = instruction.get("value")
        if ty == "i64":
            if not isinstance(raw, int) or isinstance(raw, bool):
                raise UnsupportedProjection("const i64 needs an integer literal")
            literal = raw
        elif ty == "bool":
            if not isinstance(raw, bool):
                raise UnsupportedProjection("const bool needs a boolean literal")
            literal = raw
        elif ty == "text":
            if not isinstance(raw, str):
                raise UnsupportedProjection("const text needs a text literal")
            literal = raw
        elif ty == "bytes":
            if not isinstance(raw, str) or len(raw) % 2 != 0 or any(
                ch not in "0123456789abcdef" for ch in raw
            ):
                raise UnsupportedProjection("const bytes needs a lowercase hex literal")
            literal = raw
        elif ty == "unit":
            literal = "unit"
        else:
            raise UnsupportedProjection("const of type %r is outside DB-1.0" % (ty,))
        return {"op": "const", "id": ident, "type": ty, "literal": literal}
    if kind == "let":
        value = instruction.get("value")
        if not isinstance(value, str):
            raise UnsupportedProjection("let without value id")
        return {"op": "let", "id": ident, "value": value}
    if kind == "binop":
        op = instruction.get("op")
        if op not in SUPPORTED_BINOPS:
            raise UnsupportedProjection("binop %r is outside DB-0.1" % (op,))
        operands = instruction.get("operands")
        if not isinstance(operands, list) or len(operands) != 2:
            raise UnsupportedProjection("binop needs two operands")
        return {"op": "binop", "id": ident, "binop": op, "lhs": operands[0], "rhs": operands[1]}
    if kind == "call":
        callee = instruction.get("callee")
        arguments = instruction.get("arguments")
        if not isinstance(callee, str) or not isinstance(arguments, list):
            raise UnsupportedProjection("call needs callee and arguments")
        return {"op": "call", "id": ident, "callee": callee, "args": list(arguments)}
    if kind == "bytes_from_text":
        text = instruction.get("text")
        if not isinstance(text, str):
            raise UnsupportedProjection("bytes_from_text needs a text operand")
        return {"op": "bytes_from_text", "id": ident, "text": text}
    if kind == "text_from_bytes":
        raw = instruction.get("bytes")
        if not isinstance(raw, str):
            raise UnsupportedProjection("text_from_bytes needs a bytes operand")
        return {"op": "text_from_bytes", "id": ident, "bytes": raw}
    if kind == "bytes_eq":
        op = instruction.get("op")
        operands = instruction.get("operands")
        if op not in ("eq", "ne") or not isinstance(operands, list) or len(operands) != 2:
            raise UnsupportedProjection("bytes_eq needs op eq|ne and two operands")
        return {
            "op": "bytes_eq",
            "id": ident,
            "cmp": op,
            "lhs": operands[0],
            "rhs": operands[1],
        }
    if kind == "fn_ref":
        symbol = instruction.get("symbol")
        if not isinstance(symbol, str):
            raise UnsupportedProjection("fn_ref needs a function id symbol")
        return {"op": "fn_ref", "id": ident, "symbol": symbol}
    if kind == "call_indirect":
        callee = instruction.get("callee")
        arguments = instruction.get("arguments")
        if not isinstance(callee, str) or not isinstance(arguments, list):
            raise UnsupportedProjection("call_indirect needs callee and arguments")
        return {"op": "call_indirect", "id": ident, "callee": callee, "args": list(arguments)}
    raise UnsupportedProjection("instruction kind %r is outside DB-1.0" % (kind,))


def convert_terminator(terminator) -> dict:
    kind = terminator.get("kind")
    if kind == "return":
        value = terminator.get("value")
        if not isinstance(value, str):
            raise UnsupportedProjection("return without value id")
        return {"op": "return", "value": value}
    if kind == "cond_br":
        cond = terminator.get("cond")
        then_edge = terminator.get("then") or {}
        else_edge = terminator.get("else") or {}
        if then_edge.get("args") or else_edge.get("args"):
            raise UnsupportedProjection("block arguments are outside DB-0.1")
        return {
            "op": "cond_br",
            "cond": cond,
            "if": then_edge.get("target"),
            "else": else_edge.get("target"),
        }
    raise UnsupportedProjection("terminator kind %r is outside DB-0.1" % (kind,))


def dummy_const(prefix: str, result_kind: str) -> dict:
    if result_kind == "bool":
        return {"op": "const", "id": prefix, "type": "bool", "literal": False}
    if result_kind == "unit":
        return {"op": "const", "id": prefix, "type": "unit", "literal": "unit"}
    if result_kind == "text":
        return {"op": "const", "id": prefix, "type": "text", "literal": ""}
    if result_kind == "bytes":
        return {"op": "const", "id": prefix, "type": "bytes", "literal": ""}
    if result_kind == "fn":
        raise UnsupportedProjection("a cond_br function result of fn type is outside DB-1.0")
    return {"op": "const", "id": prefix, "type": "i64", "literal": 0}


def convert_function(function) -> tuple[dict, dict]:
    ident = function.get("id")
    if not isinstance(ident, str):
        raise UnsupportedProjection("function without id")
    if function.get("generic_params"):
        raise UnsupportedProjection("generic function %s is outside DB-0.1" % ident)
    if function.get("low_level") is True:
        raise UnsupportedProjection("low-level function %s is outside DB-0.1" % ident)
    signature = function.get("signature") or {}
    result_kind = type_kind(signature.get("result"))
    arguments = function.get("arguments") or []
    params = []
    for argument in arguments:
        params.append({"id": argument.get("id"), "type": type_kind(argument.get("type"))})
    regions = function.get("regions") or []
    # DB-1.0 admits allocating conversions in a function whose single region is
    # a region_alloc or arena region; the allocator/region identifiers are
    # recorded metadata with no observable DB-1.0 effect (pure copy semantics,
    # no region marker or br is required).
    if len(regions) != 1 or regions[0].get("kind") not in (
        "function_body",
        "region_alloc",
        "arena",
    ):
        raise UnsupportedProjection(
            "function %s needs one function_body, region_alloc or arena region" % ident
        )
    blocks = {}
    order = []
    for block in regions[0].get("blocks") or []:
        if block.get("params"):
            raise UnsupportedProjection("block parameters are outside DB-0.1")
        if block.get("id") in blocks:
            raise UnsupportedProjection("duplicate block id")
        blocks[block.get("id")] = block
        order.append(block.get("id"))
    entry = function.get("entry_block")
    if entry not in blocks:
        raise UnsupportedProjection("entry block missing")

    def body_from_block(block_id: str, allow_branch: bool) -> dict:
        block = blocks[block_id]
        items = [convert_instruction(instruction) for instruction in block.get("instructions") or []]
        terminator = block.get("terminator") or {}
        kind = terminator.get("kind")
        if kind == "return":
            term = convert_terminator(terminator)
            return {"items": items, "term": term}
        if kind == "cond_br" and allow_branch:
            cond = terminator.get("cond")
            then_target = (terminator.get("then") or {}).get("target")
            else_target = (terminator.get("else") or {}).get("target")
            for edge in (terminator.get("then") or {}, terminator.get("else") or {}):
                if edge.get("args"):
                    raise UnsupportedProjection("block arguments are outside DB-0.1")
            if then_target not in blocks or else_target not in blocks:
                raise UnsupportedProjection("cond_br target missing")
            then_body = body_from_block(then_target, False)
            else_body = body_from_block(else_target, False)
            items.append(
                {
                    "op": "if",
                    "label": block_id,
                    "cond": cond,
                    "then": then_body,
                    "else": else_body,
                }
            )
            # The VM requires a top-level terminator. Both arms return, so this
            # terminator is unreachable; it only satisfies load-time validation.
            dummy_id = "__qa_unreachable_term"
            items.append(dummy_const(dummy_id, result_kind))
            return {"items": items, "term": {"op": "return", "value": dummy_id}}
        raise UnsupportedProjection("terminator %r is outside DB-0.1" % (kind,))

    body = body_from_block(entry, True)
    decl = {"function_id": ident, "params": params, "result": result_kind}
    code = {"function_id": ident, "body": body}
    return decl, code


def project_document(document, tir_hash: dict) -> dict:
    """Return the container object (JSON framing projection of spec 2)."""
    module = document.get("module")
    if not isinstance(module, dict):
        raise UnsupportedProjection("document has no module")
    functions = module.get("functions")
    if not isinstance(functions, list) or not functions:
        raise UnsupportedProjection("module has no functions")
    decls = []
    bodies = []
    facts = []
    exports = []
    for function in functions:
        decl, code = convert_function(function)
        decls.append(decl)
        bodies.append(code)
        exports.append({"symbol": decl["function_id"], "function_id": decl["function_id"]})
        for obligation in OBLIGATIONS:
            facts.append(
                {
                    "obligation": obligation,
                    "subject": decl["function_id"],
                    "fragment": "in",
                    "analysis": "complete",
                    "coverage": "absent",
                }
            )
    module_payload = {
        "kind": "module",
        "module_id": module.get("module_id"),
        "generation_id": module.get("generation_id"),
        "exports": exports,
        "functions": decls,
        "facts": facts,
    }
    code_payload = {"kind": "code", "functions": bodies}
    module_bytes = canonical_bytes(module_payload)
    code_bytes = canonical_bytes(code_payload)
    return {
        "magic": MAGIC,
        "format_version": FORMAT_VERSION,
        "schema_version": SCHEMA_VERSION,
        "header": {
            "module_id": module.get("module_id"),
            "generation_id": module.get("generation_id"),
            "tir_hash": {
                "canonicalization_version": tir_hash.get("canonicalization_version"),
                "hash_algorithm": tir_hash.get("hash_algorithm"),
                "digest": tir_hash.get("digest"),
            },
            "provenance": {"compiler_version": "0.0.1"},
        },
        "sections": [
            {
                "tag": REQUIRED_TAG,
                "flags": REQUIRED_BIT,
                "length": len(module_bytes),
                "payload_hex": module_bytes.hex(),
            },
            {
                "tag": CODE_TAG,
                "flags": 0,
                "length": len(code_bytes),
                "payload_hex": code_bytes.hex(),
            },
        ],
    }


def container_bytes(container) -> bytes:
    return canonical_bytes(container)
