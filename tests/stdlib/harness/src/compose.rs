//! Compose a module source with a driver snippet before its final `end`.

pub fn compose_module(module_source_text: &str, driver_snippet: &str) -> Result<String, String> {
    let mut line_start = 0usize;
    let mut last_end_start: Option<usize> = None;
    for raw_line in module_source_text.split('\n') {
        if raw_line.trim() == "end" {
            last_end_start = Some(line_start);
        }
        line_start += raw_line.len() + 1;
    }
    let end_start =
        last_end_start.ok_or_else(|| "module source has no final `end` line".to_string())?;
    let snippet = driver_snippet.trim();
    let mut out = String::with_capacity(module_source_text.len() + snippet.len() + 1);
    out.push_str(&module_source_text[..end_start]);
    if !snippet.is_empty() {
        out.push_str(snippet);
        out.push('\n');
    }
    out.push_str(&module_source_text[end_start..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_driver_before_last_end() {
        let module = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn a () -> Int effects none do\n    ret 1\n  end\nend\n";
        let driver =
            "\nexport version 1 fn fixture_check () -> Int effects none do\n  ret 0\nend\n\n";
        let out = compose_module(module, driver).unwrap();
        assert!(out.starts_with(module.split("end\n").next().unwrap()));
        let driver_pos = out.find("fixture_check").unwrap();
        let last_end = out.rfind("\nend").unwrap();
        assert!(driver_pos < last_end);
        assert!(out.ends_with("end\n"));
        assert_eq!(out.matches("\nend\n").count(), 1);
    }

    #[test]
    fn rejects_module_without_end() {
        let err = compose_module("module m id \"x.y\" do\n", "").unwrap_err();
        assert_eq!(err, "module source has no final `end` line");
    }
}
