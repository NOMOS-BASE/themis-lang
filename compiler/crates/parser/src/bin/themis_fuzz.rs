// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Bounded deterministic fuzz harness for `themis-lexer` + `themis-parser`
//! (VT-05). Mutates the C2 goldens of the 96 full + 12 pilot tasks and the 4
//! C2 samples, parses every input in-process and counts crashes, hangs and
//! latency.
//!
//! Usage: `themis-fuzz --seed <u64> --seconds <u64> [--max-inputs <u64>]
//! [--fail-dir DIR]`. Prints a one-line summary on a clean run; writes the
//! triggering input under `--fail-dir` and exits 3 on a panic/hang. A stack
//! overflow aborts the process; for inputs that could recurse deeply the
//! current input is written to `<fail-dir>/current.bin` before parsing.

use std::env;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use themis_parser::{parse_json, parse_module, Json};

const HELP: &str =
    "usage: themis-fuzz --seed <u64> --seconds <u64> [--max-inputs <u64>] [--fail-dir DIR]";
const TIMEOUT: Duration = Duration::from_secs(1);
const STACK_BYTES: usize = 32 * 1024 * 1024;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn task_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {}", dir.display(), e))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with('T') && name.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

/// `golden.C2` of a task JSON: string = one module, object with `files` = one
/// module per key (sorted).
fn c2_modules(path: &Path) -> Vec<Vec<u8>> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read {}: {}", path.display(), e));
    let json =
        parse_json(&text).unwrap_or_else(|e| panic!("invalid JSON {}: {}", path.display(), e));
    let c2 = json
        .get("golden")
        .and_then(|golden| golden.get("C2"))
        .unwrap_or_else(|| panic!("{} has no golden.C2", path.display()));
    match c2 {
        Json::Str(source) => vec![source.as_bytes().to_vec()],
        Json::Obj(_) => {
            let files = c2
                .get("files")
                .and_then(Json::as_obj)
                .unwrap_or_else(|| panic!("{} golden.C2 has no files object", path.display()));
            let mut entries: Vec<(String, String)> = files
                .iter()
                .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_string()))
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            entries
                .into_iter()
                .map(|(_, source)| source.into_bytes())
                .collect()
        }
        _ => panic!("unexpected golden.C2 shape in {}", path.display()),
    }
}

fn load_corpus() -> (Vec<Vec<u8>>, usize, usize, usize) {
    let root = repo_root();
    let tasks = root.join("experiments/grammar-v1/tasks");
    let mut corpus = Vec::new();
    let mut full_tasks = 0;
    for path in task_files(&tasks.join("full")) {
        corpus.extend(c2_modules(&path));
        full_tasks += 1;
    }
    let mut pilot_tasks = 0;
    for path in task_files(&tasks.join("pilot")) {
        corpus.extend(c2_modules(&path));
        pilot_tasks += 1;
    }
    let samples_path = root.join("experiments/grammar-v1/tools/samples.json");
    let samples_json = parse_json(&fs::read_to_string(&samples_path).unwrap()).unwrap();
    let samples = samples_json.get("C2").and_then(Json::as_array).unwrap();
    for sample in samples {
        corpus.push(
            sample
                .as_str()
                .expect("sample is a string")
                .as_bytes()
                .to_vec(),
        );
    }
    (corpus, full_tasks, pilot_tasks, samples.len())
}

/// SplitMix64: small deterministic PRNG, no dependencies.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

const PUNCT_OUTSIDE: [u8; 8] = [b';', b'\\', b'`', b'#', b'@', b'$', b'~', b'%'];
const EMOJI: &[u8] = "\u{1F600}".as_bytes();
const INVALID_UTF8: [&[u8]; 4] = [&[0xFF], &[0x80], &[0xC3, 0x28], &[0xED, 0xA0, 0x80]];

fn insert_at(buf: &mut Vec<u8>, pos: usize, bytes: &[u8]) {
    let pos = pos.min(buf.len());
    buf.splice(pos..pos, bytes.iter().copied());
}

fn mutate(rng: &mut Rng, base: &[u8]) -> (u8, Vec<u8>) {
    let mode = (rng.next() % 16) as u8;
    let mut buf = base.to_vec();
    match mode {
        0 => {
            if !buf.is_empty() {
                let i = rng.below(buf.len());
                buf[i] ^= 1 << (rng.next() % 8);
            }
        }
        1 => {
            let i = rng.below(buf.len() + 1);
            insert_at(&mut buf, i, &[(32 + rng.next() % 95) as u8]);
        }
        2 => {
            if !buf.is_empty() {
                let i = rng.below(buf.len());
                let len = 1 + rng.below(16);
                let end = (i + len).min(buf.len());
                buf.drain(i..end);
            }
        }
        3 => {
            let i = rng.below(buf.len() + 1);
            let p = PUNCT_OUTSIDE[rng.below(PUNCT_OUTSIDE.len())];
            insert_at(&mut buf, i, &[p]);
        }
        4 => {
            let i = rng.below(buf.len() + 1);
            insert_at(&mut buf, i, EMOJI);
        }
        5 => {
            let i = rng.below(buf.len() + 1);
            let bytes = INVALID_UTF8[rng.below(INVALID_UTF8.len())];
            insert_at(&mut buf, i, bytes);
        }
        6 => {
            let n = rng.below(buf.len() + 1);
            buf.truncate(n);
        }
        7 => {
            if !buf.is_empty() {
                let text = String::from_utf8_lossy(&buf).to_string();
                let lines: Vec<&str> = text.lines().collect();
                let i = rng.below(lines.len());
                let j = (i + 1 + rng.below(4)).min(lines.len());
                let chunk = lines[i..j].join("\n");
                let at = rng.below(buf.len() + 1);
                insert_at(&mut buf, at, chunk.as_bytes());
            }
        }
        8 => {
            let i = rng.below(buf.len() + 1);
            let long = vec![b'a'; 10001 + rng.below(64)];
            insert_at(&mut buf, i, &long);
        }
        9 => {
            let i = rng.below(buf.len() + 1);
            let payload: Vec<u8> = match rng.below(3) {
                0 => b"(".repeat(10_000),
                1 => b"if true then ".repeat(10_000),
                _ => b"do\n".repeat(10_000),
            };
            insert_at(&mut buf, i, &payload);
        }
        10 => buf = Vec::new(),
        11 => {
            let len = rng.below(4097);
            buf = (0..len).map(|_| rng.next() as u8).collect();
        }
        12 => {
            if buf.len() > 1 {
                let n = buf.len();
                for _ in 0..(1 + rng.below(8)) {
                    let i = rng.below(n);
                    let j = rng.below(n);
                    buf.swap(i, j);
                }
            }
        }
        13 => {
            if !buf.is_empty() {
                let i = rng.below(buf.len());
                let byte = buf[i];
                let count = 1 + rng.below(64);
                insert_at(&mut buf, i, &vec![byte; count]);
            }
        }
        14 => {
            let i = rng.below(buf.len() + 1);
            let byte = [0u8, 0x01, 0x7f][rng.below(3)];
            insert_at(&mut buf, i, &[byte]);
        }
        _ => {
            let rounds = 2 + rng.below(6);
            for _ in 0..rounds {
                let at = rng.below(buf.len() + 1);
                match rng.below(3) {
                    0 => insert_at(
                        &mut buf,
                        at,
                        &[PUNCT_OUTSIDE[rng.below(PUNCT_OUTSIDE.len())]],
                    ),
                    1 => insert_at(&mut buf, at, EMOJI),
                    _ => {
                        if !buf.is_empty() {
                            let i = rng.below(buf.len());
                            buf[i] = rng.next() as u8;
                        }
                    }
                }
            }
        }
    }
    (mode, buf)
}

enum ParseOutcome {
    Done { ok: bool, latency_us: u128 },
    Panic(String),
    Hang,
}

fn parse_bounded(input: &[u8]) -> ParseOutcome {
    let (tx, rx) = mpsc::channel::<Result<(bool, u128), String>>();
    let owned = input.to_vec();
    let spawned = thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let start = Instant::now();
            let input = owned;
            let result = panic::catch_unwind(AssertUnwindSafe(|| parse_module(&input, "fuzz")));
            let elapsed_us = start.elapsed().as_micros();
            let _ = tx.send(match result {
                Ok(parsed) => Ok((parsed.ok, elapsed_us)),
                Err(payload) => Err(payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "non-string panic payload".to_string())),
            });
        });
    if let Err(error) = spawned {
        return ParseOutcome::Panic(format!("cannot spawn parse thread: {}", error));
    }
    match rx.recv_timeout(TIMEOUT) {
        Ok(Ok((ok, latency_us))) => ParseOutcome::Done { ok, latency_us },
        Ok(Err(message)) => ParseOutcome::Panic(message),
        Err(_) => ParseOutcome::Hang,
    }
}

/// Inputs that could recurse deeply get written before parsing so a stack
/// overflow abort still leaves the exact trigger on disk.
fn risky(input: &[u8]) -> bool {
    input.len() > 16_384 || input.iter().filter(|&&byte| byte == b'(').count() > 512
}

fn write_failure(dir: &Path, name: &str, input: &[u8], detail: &str) {
    if let Err(error) = fs::create_dir_all(dir) {
        eprintln!(
            "themis-fuzz: cannot create fail dir {}: {}",
            dir.display(),
            error
        );
        return;
    }
    let path = dir.join(format!("{}.bin", name));
    let _ = fs::write(&path, input);
    let _ = fs::write(
        dir.join(format!("{}.txt", name)),
        format!("{} bytes={} detail={}\n", name, input.len(), detail),
    );
    println!("themis-fuzz: failure input written to {}", path.display());
}

fn main() {
    let mut seed: Option<u64> = None;
    let mut seconds: Option<u64> = None;
    let mut max_inputs: Option<u64> = None;
    let mut fail_dir = PathBuf::from("tests/grammar/fuzz/failures");
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{}", HELP);
                return;
            }
            "--seed" => seed = args.next().and_then(|value| value.parse().ok()),
            "--seconds" => seconds = args.next().and_then(|value| value.parse().ok()),
            "--max-inputs" => max_inputs = args.next().and_then(|value| value.parse().ok()),
            "--fail-dir" => fail_dir = args.next().map(PathBuf::from).unwrap_or(fail_dir),
            other => {
                eprintln!("themis-fuzz: unknown argument {} (or missing value)", other);
                eprintln!("{}", HELP);
                exit(2);
            }
        }
    }
    let (Some(seed), Some(seconds)) = (seed, seconds) else {
        eprintln!("{}", HELP);
        exit(2);
    };
    let max_inputs = max_inputs.unwrap_or(u64::MAX);

    // Panics are caught and counted; silence the default hook so the run
    // summary stays readable.
    panic::set_hook(Box::new(|_| {}));

    let (corpus, full_tasks, pilot_tasks, samples) = load_corpus();
    let corpus_bytes: usize = corpus.iter().map(|source| source.len()).sum();
    println!(
        "corpus full_tasks={} pilot_tasks={} samples={} modules={} bytes={}",
        full_tasks,
        pilot_tasks,
        samples,
        corpus.len(),
        corpus_bytes
    );

    let start = Instant::now();
    let mut inputs: u64 = 0;
    let mut crashes: u64 = 0;
    let mut hangs: u64 = 0;
    let mut parsed_ok: u64 = 0;
    let mut max_latency_us: u128 = 0;
    let mut rng = Rng(seed ^ 0xD1B5_4A32_D192_ED03);

    let handle = |name: String,
                  input: Vec<u8>,
                  inputs: &mut u64,
                  crashes: &mut u64,
                  hangs: &mut u64,
                  parsed_ok: &mut u64,
                  max_latency_us: &mut u128| {
        *inputs += 1;
        if risky(&input) {
            let _ = fs::create_dir_all(&fail_dir);
            let _ = fs::write(fail_dir.join("current.bin"), &input);
            let _ = fs::write(
                fail_dir.join("current.meta"),
                format!(
                    "seed={} input_index={} name={} bytes={}\n",
                    seed,
                    inputs,
                    name,
                    input.len()
                ),
            );
        }
        match parse_bounded(&input) {
            ParseOutcome::Done { ok, latency_us } => {
                if ok {
                    *parsed_ok += 1;
                }
                if latency_us > *max_latency_us {
                    *max_latency_us = latency_us;
                }
            }
            ParseOutcome::Panic(message) => {
                *crashes += 1;
                write_failure(&fail_dir, &name, &input, &format!("panic {}", message));
                println!(
                    "themis-fuzz seed={} inputs={} crashes={} hangs={} (panic: {})",
                    seed, *inputs, *crashes, *hangs, message
                );
                exit(3);
            }
            ParseOutcome::Hang => {
                *hangs += 1;
                write_failure(&fail_dir, &name, &input, &format!("hang > {:?}", TIMEOUT));
                println!(
                    "themis-fuzz seed={} inputs={} crashes={} hangs={} (hang > {:?})",
                    seed, *inputs, *crashes, *hangs, TIMEOUT
                );
                exit(3);
            }
        }
    };

    // Deterministic prelude: raw corpus, then one of each special case.
    for (index, source) in corpus.iter().enumerate() {
        handle(
            format!("raw-{}", index),
            source.clone(),
            &mut inputs,
            &mut crashes,
            &mut hangs,
            &mut parsed_ok,
            &mut max_latency_us,
        );
    }
    let base = corpus[0].clone();
    let mut prelude: Vec<(String, Vec<u8>)> = vec![
        ("empty".to_string(), Vec::new()),
        ("long-ident".to_string(), {
            let mut out = base.clone();
            let at = out.len().min(64);
            insert_at(&mut out, at, &vec![b'a'; 10_001]);
            out
        }),
        ("deep-do".to_string(), b"do\n".repeat(10_000)),
        ("deep-paren".to_string(), b"(".repeat(10_000)),
        (
            "invalid-utf8".to_string(),
            vec![0xFF, 0x80, 0xC3, 0x28, b'm', b'o', b'd', 0xED, 0xA0, 0x80],
        ),
        ("emoji".to_string(), "\u{1F600}".as_bytes().to_vec()),
        ("random-bytes-1337".to_string(), {
            let mut small = Rng(1337);
            (0..1024).map(|_| small.next() as u8).collect()
        }),
    ];
    prelude.reverse();
    while let Some((name, input)) = prelude.pop() {
        handle(
            name,
            input,
            &mut inputs,
            &mut crashes,
            &mut hangs,
            &mut parsed_ok,
            &mut max_latency_us,
        );
    }

    loop {
        let elapsed = start.elapsed();
        if elapsed >= Duration::from_secs(seconds) || inputs >= max_inputs {
            break;
        }
        let (mode, input) = {
            let index = rng.below(corpus.len());
            mutate(&mut rng, &corpus[index])
        };
        handle(
            format!("{}-{}m{}", seed, inputs, mode),
            input,
            &mut inputs,
            &mut crashes,
            &mut hangs,
            &mut parsed_ok,
            &mut max_latency_us,
        );
        if inputs % 5000 == 0 {
            println!("progress seed={} inputs={}", seed, inputs);
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
    }

    println!(
        "themis-fuzz summary seed={} inputs={} parsed_ok={} crashes={} hangs={} max_latency_us={} elapsed_ms={}",
        seed,
        inputs,
        parsed_ok,
        crashes,
        hangs,
        max_latency_us,
        start.elapsed().as_millis()
    );
}
