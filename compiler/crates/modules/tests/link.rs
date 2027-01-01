// SPDX-License-Identifier: Apache-2.0

//! Library-level tests for the workspace module graph and AST link.

use std::fs;
use std::path::PathBuf;

use themis_modules::{canonical_plan, link_workspace};

fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "themis-modules-{}-{}",
        std::process::id(),
        name
    ));
    let _ = fs::remove_dir_all(&root);
    for (relative, contents) in files {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(&path, contents).expect("write fixture");
    }
    root
}

fn source_module(name: &str, id: &str, imports: &[(&str, &str)], body: &str) -> String {
    let mut text = format!(
        "module {} id \"{}\" generation 1 aliasing tree_borrows do\n",
        name, id
    );
    for (target, alias) in imports {
        text.push_str(&format!("  import \"{}\" as {}\n", target, alias));
    }
    text.push_str(body);
    text.push_str("end\n");
    text
}

fn leaf(id: &str, value: &str) -> String {
    source_module(
        "leaf",
        id,
        &[],
        &format!(
            "  export version 1 fn value () -> Int effects none do\n    ret {}\n  end\n",
            value
        ),
    )
}

#[test]
fn order_and_merged_text_are_independent_of_import_order() {
    let mut texts = Vec::new();
    let mut plans = Vec::new();
    for (variant, imports) in [
        (
            "first",
            vec![("test.order.alpha", "alpha"), ("test.order.beta", "beta")],
        ),
        (
            "second",
            vec![("test.order.beta", "beta"), ("test.order.alpha", "alpha")],
        ),
    ] {
        let app = source_module(
            "app",
            "test.order.app",
            &imports,
            "  export version 1 fn themis_main () -> Int effects none do\n    ret alpha.value() add beta.value()\n  end\n",
        );
        let root = fixture(
            &format!("order-{}", variant),
            &[
                ("src/alpha.themis", &leaf("test.order.alpha", "3")),
                ("src/beta.themis", &leaf("test.order.beta", "4")),
                ("src/app.themis", &app),
            ],
        );
        let linked = link_workspace(&root, None).expect("link");
        assert_eq!(
            linked.order,
            vec!["test.order.alpha", "test.order.beta", "test.order.app"]
        );
        assert_eq!(linked.entry_id, "test.order.app");
        texts.push(themis_parser::canonical_text(&linked.merged));
        plans.push(canonical_plan(&linked));
        let _ = fs::remove_dir_all(&root);
    }
    assert_eq!(texts[0], texts[1], "merged text must not depend on import order");
    assert_eq!(plans[0], plans[1], "build plan must not depend on import order");
    // The entry keeps its identity; imported names are linked/mangled.
    let merged = &texts[0];
    assert!(merged.contains("fn themis_main"));
    // Imported declarations are linked under the deterministic per-module
    // prefix, so the merged text contains linked names, not the source IDs.
    assert!(merged.contains("__themis_lk"), "merged text: {}", merged);
}

#[test]
fn cycle_report_is_independent_of_import_declaration_order() {
    let mut actuals = Vec::new();
    for (variant, imports) in [
        (
            "first",
            vec![("test.cyc.b", "b"), ("test.cyc.c", "c")],
        ),
        (
            "second",
            vec![("test.cyc.c", "c"), ("test.cyc.b", "b")],
        ),
    ] {
        let app = source_module(
            "a",
            "test.cyc.a",
            &imports,
            "  export version 1 fn themis_main () -> Int effects none do\n    ret 0\n  end\n",
        );
        let b = source_module(
            "b",
            "test.cyc.b",
            &[("test.cyc.a", "a")],
            "  export version 1 fn f () -> Int effects none do\n    ret 0\n  end\n",
        );
        let c = source_module(
            "c",
            "test.cyc.c",
            &[("test.cyc.a", "a")],
            "  export version 1 fn g () -> Int effects none do\n    ret 0\n  end\n",
        );
        let root = fixture(
            &format!("cycle-{}", variant),
            &[
                ("src/a.themis", &app),
                ("src/b.themis", &b),
                ("src/c.themis", &c),
            ],
        );
        let diagnostics = match link_workspace(&root, None) {
            Ok(_) => panic!("a cycle must be rejected"),
            Err(diagnostics) => diagnostics,
        };
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "MOD-ERR-CYCLE");
        assert_eq!(
            diagnostics[0].actual,
            "import cycle: test.cyc.a -> test.cyc.b -> test.cyc.a"
        );
        actuals.push(diagnostics[0].actual.clone());
        let _ = fs::remove_dir_all(&root);
    }
    assert_eq!(actuals[0], actuals[1]);
}

#[test]
fn private_member_is_rejected_before_checking() {
    let lib = source_module(
        "lib",
        "test.priv.lib",
        &[],
        "  fn hidden () -> Int effects none do\n    ret 1\n  end\n  export version 1 fn shown () -> Int effects none do\n    ret 2\n  end\n",
    );
    let app = source_module(
        "app",
        "test.priv.app",
        &[("test.priv.lib", "lib")],
        "  export version 1 fn themis_main () -> Int effects none do\n    ret lib.hidden()\n  end\n",
    );
    let root = fixture(
        "private",
        &[("src/lib.themis", &lib), ("src/app.themis", &app)],
    );
    let diagnostics = match link_workspace(&root, None) {
        Ok(_) => panic!("private access must be rejected"),
        Err(diagnostics) => diagnostics,
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");
    assert_eq!(diagnostics[0].actual, "private declaration `lib.hidden`");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unreachable_module_is_not_compiled() {
    let lib = leaf("test.unreach.lib", "1");
    let app = source_module(
        "app",
        "test.unreach.app",
        &[("test.unreach.lib", "lib")],
        "  export version 1 fn themis_main () -> Int effects none do\n    ret lib.value()\n  end\n",
    );
    let unused = source_module(
        "unused",
        "test.unreach.unused",
        &[("test.unreach.absent", "absent")],
        "  export version 1 fn broken () -> Int effects none do\n    ret 0\n  end\n",
    );
    let root = fixture(
        "unreachable",
        &[
            ("src/lib.themis", &lib),
            ("src/app.themis", &app),
            ("src/unused.themis", &unused),
        ],
    );
    let linked = link_workspace(&root, None).expect("unreachable missing import is not an error");
    assert_eq!(linked.order, vec!["test.unreach.lib", "test.unreach.app"]);
    assert!(!linked.modules.contains_key("test.unreach.unused"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn manifest_modules_object_map_resolves_paths() {
    let manifest = r#"{
  "schema_version": "themis.package_manifest.v1.1",
  "name": "object_map",
  "version": "0.1.0",
  "modules": {
    "test.map.tool": "lib/tool.themis",
    "test.map.app": "main/app.themis"
  }
}
"#;
    let tool = leaf("test.map.tool", "21");
    let app = source_module(
        "app",
        "test.map.app",
        &[("test.map.tool", "tool")],
        "  export version 1 fn themis_main () -> Int effects none do\n    ret tool.value() add tool.value()\n  end\n",
    );
    let root = fixture(
        "manifest-map",
        &[
            ("themis.manifest.json", manifest),
            ("lib/tool.themis", &tool),
            ("main/app.themis", &app),
            // Unlisted files are not discovered in manifest mode.
            (
                "extra/ignored.themis",
                &source_module(
                    "ignored",
                    "test.map.ignored",
                    &[],
                    "  export version 1 fn themis_main () -> Int effects none do\n    ret 0\n  end\n",
                ),
            ),
        ],
    );
    let linked = link_workspace(&root, None).expect("manifest link");
    assert_eq!(linked.order, vec!["test.map.tool", "test.map.app"]);
    assert!(!linked.modules.contains_key("test.map.ignored"));
    assert_eq!(themis_parser::string_literal_value(&linked.merged.id.name), "test.map.app");
    let _ = fs::remove_dir_all(&root);
}
