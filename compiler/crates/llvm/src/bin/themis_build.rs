#![forbid(unsafe_code)]

use std::path::PathBuf;

use themis_llvm::build::{
    build_library_with_opt, build_with_opt, load_source_document, load_tir_document,
    verify_opt_level, BuildRequest,
};

const USAGE: &str = "usage: themis-build [--lib] <source.themis> -o <exe|object.o> [--tir <tir.json>] [--span-table <json>] [--source-root <dir>] [--opt O0|O1|O2] [--host-bindings <FILE>]";

fn usage() -> i32 {
    eprintln!("{}", USAGE);
    2
}

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let mut source: Option<PathBuf> = None;
    let mut tir: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut span_table: Option<PathBuf> = None;
    let mut source_root: Option<PathBuf> = None;
    let mut host_bindings: Option<PathBuf> = None;
    let mut lib = false;
    let mut opt = "O0".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lib" => lib = true,
            "-o" => match args.next() {
                Some(value) => output = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--tir" => match args.next() {
                Some(value) => tir = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--span-table" => match args.next() {
                Some(value) => span_table = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--source-root" => match args.next() {
                Some(value) => source_root = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--opt" => match args.next() {
                Some(value) => opt = value,
                None => return usage(),
            },
            "--host-bindings" => match args.next() {
                Some(value) => host_bindings = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "-h" | "--help" => {
                println!("{}", USAGE);
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("themis-build: unknown option {}", other);
                eprintln!("{}", USAGE);
                return 2;
            }
            other => {
                if source.is_some() {
                    eprintln!("themis-build: exactly one source path is allowed");
                    return 2;
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    if source.is_some() && tir.is_some() {
        eprintln!("themis-build: source and --tir are mutually exclusive");
        return 2;
    }
    if source.is_none() && tir.is_none() {
        eprintln!("themis-build: a source file or --tir is required");
        eprintln!("{}", USAGE);
        return 2;
    }
    let Some(output) = output else {
        eprintln!("themis-build: -o <exe> is required");
        return 2;
    };
    let level = opt.trim_start_matches('-').to_string();
    if let Err(error) = verify_opt_level(&level) {
        eprintln!("themis-build: {}", error);
        return 1;
    }
    let host_bindings = match &host_bindings {
        Some(path) => match themis_llvm::host_bindings::load_host_bindings(path) {
            Ok(bindings) => bindings,
            Err(error) => {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        },
        None => Vec::new(),
    };

    let external_table = match &span_table {
        Some(path) => match std::fs::read(path)
            .ok()
            .and_then(|bytes| themis_tir::parse_json_strict(&bytes).ok())
        {
            Some(value) => Some(value),
            None => {
                eprintln!(
                    "themis-build: BUILD-E-INPUT: cannot read span table {}",
                    path.display()
                );
                return 1;
            }
        },
        None => None,
    };

    let (document, derived_table) = match (&source, &tir) {
        (Some(path), None) => {
            let root = source_root.unwrap_or_else(|| PathBuf::from("."));
            match load_source_document(path, &root, external_table.clone()) {
                Ok((document, table)) => (document, table),
                Err(error) => {
                    eprintln!("themis-build: {}", error);
                    return 1;
                }
            }
        }
        (None, Some(path)) => match load_tir_document(path) {
            Ok(document) => (document, external_table.clone()),
            Err(error) => {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        },
        _ => return usage(),
    };

    let request = BuildRequest {
        document,
        span_table: derived_table,
        output,
        driver_version: themis_llvm::PASS_VERSION.to_string(),
        host_bindings,
    };
    let result = if lib {
        build_library_with_opt(request, &level)
    } else {
        build_with_opt(request, &level)
    };
    match result {
        Ok(artifacts) => {
            if lib {
                println!(
                    "themis-build: ok object={} provenance={} source_map={} span_table={}",
                    artifacts.object_path.display(),
                    artifacts.provenance_path.display(),
                    artifacts.source_map_path.display(),
                    artifacts.span_table_path.display()
                );
            } else {
                println!(
                    "themis-build: ok exe={} provenance={} source_map={} span_table={}",
                    artifacts.exe.display(),
                    artifacts.provenance_path.display(),
                    artifacts.source_map_path.display(),
                    artifacts.span_table_path.display()
                );
            }
            0
        }
        Err(error) => {
            eprintln!("themis-build: {}", error);
            1
        }
    }
}
