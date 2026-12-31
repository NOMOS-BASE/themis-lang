//! ABI 3.3 symbol naming and byte-wise escaping, implemented independently.

pub fn escape_segment(segment: &str) -> Result<String, String> {
    if segment.is_empty() {
        return Err("empty identifier segment".to_string());
    }
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(byte as char);
        } else {
            out.push_str(&format!("_x{:02x}", byte));
        }
    }
    Ok(out)
}

fn joined(prefix: &str, a: &str, b: &str) -> Result<String, String> {
    Ok(format!(
        "{}{}__{}",
        prefix,
        escape_segment(a)?,
        escape_segment(b)?
    ))
}

pub fn export_symbol(module_id: &str, export_name: &str, kind: &str) -> Result<String, String> {
    match kind {
        "fn" if export_name == "themis_main" => Ok("themis_main".to_string()),
        "fn" | "const" => joined("themis_", module_id, export_name),
        "capability" => Ok(String::new()),
        other => Err(format!("unsupported export kind {}", other)),
    }
}

pub fn export_visibility(kind: &str) -> Result<&'static str, String> {
    match kind {
        "capability" => Ok("none"),
        "fn" | "const" => Ok("global"),
        other => Err(format!("unsupported export kind {}", other)),
    }
}

pub fn slot_symbol(module_id: &str, export_name: &str) -> Result<String, String> {
    joined("themis_slot_", module_id, export_name)
}

pub fn meta_symbol(module_id: &str) -> Result<String, String> {
    Ok(format!("themis_meta_{}", escape_segment(module_id)?))
}

pub fn provenance_symbol(module_id: &str) -> Result<String, String> {
    Ok(format!("themis_pv_{}", escape_segment(module_id)?))
}

pub fn private_fn_symbol(module_id: &str, symbol_id: &str) -> Result<String, String> {
    joined("themis_fn_", module_id, symbol_id)
}

pub fn public_fn_symbol(module_id: &str, display_name: &str) -> Result<String, String> {
    joined("themis_", module_id, display_name)
}

pub fn macho_external_symbol(native_symbol: &str) -> String {
    format!("_{}", native_symbol)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_examples() {
        assert_eq!(
            export_symbol("pkg.c1", "run_one", "fn").unwrap(),
            "themis_pkg_x2ec1__run_x5fone"
        );
        assert_eq!(
            export_symbol("pkg.c1", "main", "fn").unwrap(),
            "themis_pkg_x2ec1__main"
        );
        assert_eq!(
            private_fn_symbol("pkg.c1", "pkg.c1/fn#2").unwrap(),
            "themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232"
        );
        assert_eq!(
            slot_symbol("pkg.c1", "run").unwrap(),
            "themis_slot_pkg_x2ec1__run"
        );
        assert_eq!(meta_symbol("pkg.c1").unwrap(), "themis_meta_pkg_x2ec1");
        assert_eq!(provenance_symbol("pkg.c1").unwrap(), "themis_pv_pkg_x2ec1");
        assert_eq!(
            escape_segment("std.core.types").unwrap(),
            "std_x2ecore_x2etypes"
        );
        assert_eq!(
            export_symbol("m.x", "themis_main", "fn").unwrap(),
            "themis_main"
        );
        assert_eq!(export_symbol("m.x", "cap", "capability").unwrap(), "");
        assert_eq!(macho_external_symbol("themis_main"), "_themis_main");
    }

    #[test]
    fn utf8_bytes_escape_one_group_per_byte() {
        assert_eq!(escape_segment("\u{00e9}").unwrap(), "_xc3_xa9");
        assert_eq!(escape_segment("a_b").unwrap(), "a_x5fb");
    }

    #[test]
    fn empty_segment_is_error() {
        assert!(escape_segment("").is_err());
        assert!(meta_symbol("").is_err());
        assert!(slot_symbol("pkg.c1", "").is_err());
    }
}
