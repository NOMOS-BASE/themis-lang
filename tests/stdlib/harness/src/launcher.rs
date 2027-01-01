//! Build the host runtime archive, generated C launcher, link and run it.

use std::fs;
use std::io::Read;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const CLANG: &str = "/usr/bin/clang";
pub const TARGET_TRIPLE: &str = "arm64-apple-macosx14.0.0";
pub const FIXTURE_ARGV: [&str; 2] = ["stdlib-fixture", "themis-fixture-arg"];
pub const FIXTURE_ENV_KEY: &str = "THEMIS_STDLIB_FIXTURE";
pub const FIXTURE_ENV_VALUE: &str = "fixture-value";

pub fn fixture_command(cmd: &Path, work_dir: &Path) -> Command {
    let mut command = Command::new(cmd);
    command.current_dir(work_dir);
    // argv[0] is set explicitly so the child sees exactly two arguments
    // ("stdlib-fixture", "themis-fixture-arg") in main(argc, argv).
    command.arg0(FIXTURE_ARGV[0]);
    command.arg(FIXTURE_ARGV[1]);
    command.env(FIXTURE_ENV_KEY, FIXTURE_ENV_VALUE);
    command
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub native_symbol: String,
    pub export_name: String,
    pub allocator_param: bool,
}

#[derive(Debug, Clone)]
pub struct ProcessObservation {
    pub stdout: String,
    pub stderr: String,
    pub exited: bool,
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    pub shell_status: i64,
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

pub fn rustc_path() -> String {
    if let Ok(rustc) = std::env::var("RUSTC") {
        if !rustc.is_empty() && is_executable(Path::new(&rustc)) {
            return rustc;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let candidate = Path::new(&home).join(".cargo/bin/rustc");
        if candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }
    "rustc".to_string()
}

pub fn build_host_runtime_archive(archive_path: &Path, runtime_src: &Path) -> Result<(), String> {
    let rustc = rustc_path();
    let output = Command::new(&rustc)
        .arg("--crate-name")
        .arg("themis_host_runtime")
        .arg("--edition")
        .arg("2021")
        .arg("--crate-type")
        .arg("staticlib")
        .arg("-C")
        .arg("opt-level=0")
        .arg("-o")
        .arg(archive_path)
        .arg(runtime_src)
        .output()
        .map_err(|error| format!("cannot run {}: {}", rustc, error))?;
    if !output.status.success() {
        return Err(format!(
            "rustc failed building host runtime archive: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    if !archive_path.exists() {
        return Err(format!(
            "host runtime archive {} was not created",
            archive_path.display()
        ));
    }
    Ok(())
}

pub fn generate_launcher_c(meta_bytes: &[u8], entries: &[Entry]) -> String {
    let mut out = String::new();
    out.push_str("#include <stdio.h>\n#include <stdint.h>\n\n");
    out.push_str("extern int themis_rt_init(long, long);\n");
    out.push_str("extern int themis_rt_fini(long);\n");
    out.push_str("extern int themis_rt_process_init(long, long);\n");
    for entry in entries {
        if entry.allocator_param {
            out.push_str(&format!("extern long {}(long);\n", entry.native_symbol));
        } else {
            out.push_str(&format!("extern long {}(void);\n", entry.native_symbol));
        }
    }
    out.push_str("\nstatic const unsigned char themis_meta[] = {\n");
    for chunk in meta_bytes.chunks(12) {
        out.push_str("  ");
        for byte in chunk {
            out.push_str(&format!("0x{:02x}, ", byte));
        }
        out.push('\n');
    }
    out.push_str("};\n\n");
    out.push_str("int main(int argc, char **argv) {\n");
    out.push_str(
        "  if (themis_rt_init((long)(intptr_t)themis_meta, (long)sizeof themis_meta) != 0) {\n",
    );
    out.push_str("    fprintf(stderr, \"themis-runtime-check: init failed\\n\");\n");
    out.push_str("    return 125;\n");
    out.push_str("  }\n");
    out.push_str("  if (themis_rt_process_init((long)argc, (long)argv) != 0) {\n");
    out.push_str("    fprintf(stderr, \"themis-runtime-check: init failed\\n\");\n");
    out.push_str("    return 125;\n");
    out.push_str("  }\n");
    for (index, entry) in entries.iter().enumerate() {
        let call = if entry.allocator_param {
            format!("{}(0)", entry.native_symbol)
        } else {
            format!("{}()", entry.native_symbol)
        };
        out.push_str(&format!("  long r{} = {};\n", index, call));
        out.push_str(&format!(
            "  printf(\"themis-result: %ld\\n\", r{});\n",
            index
        ));
        out.push_str("  fflush(stdout);\n");
    }
    out.push_str("  return themis_rt_fini(0);\n");
    out.push_str("}\n");
    out
}

pub fn link_launcher(
    work_dir: &Path,
    c_path: &Path,
    object_path: &Path,
    archive_path: &Path,
    out_bin: &Path,
) -> Result<(), String> {
    let _ = work_dir;
    let output = Command::new(CLANG)
        .arg("-target")
        .arg(TARGET_TRIPLE)
        .arg("-O0")
        .arg(c_path)
        .arg(object_path)
        .arg(archive_path)
        // The host-runtime TLS provider (ABI 0.5.0) links Security.framework
        // SecureTransport and CoreFoundation; a static archive does not
        // propagate its link directive to clang.
        .arg("-framework")
        .arg("Security")
        .arg("-framework")
        .arg("CoreFoundation")
        .arg("-o")
        .arg(out_bin)
        .output()
        .map_err(|error| format!("cannot run clang: {}", error))?;
    if !output.status.success() {
        return Err(format!(
            "clang link failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

pub fn run_with_timeout(
    cmd: &Path,
    work_dir: &Path,
    timeout_secs: u64,
) -> Result<ProcessObservation, String> {
    let mut child = fixture_command(cmd, work_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot spawn {}: {}", cmd.display(), error))?;
    let stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| "missing child stdout pipe".to_string())?;
    let stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| "missing child stderr pipe".to_string())?;
    let stdout_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut pipe = stdout_pipe;
        let _ = pipe.read_to_end(&mut buf);
        buf
    });
    let stderr_thread = thread::spawn(move || {
        let mut buf = Vec::new();
        let mut pipe = stderr_pipe;
        let _ = pipe.read_to_end(&mut buf);
        buf
    });

    let start = Instant::now();
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(done)) => {
                status = Some(done);
                break;
            }
            Ok(None) => {
                if start.elapsed() >= Duration::from_secs(timeout_secs) {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("cannot wait for child: {}", error));
            }
        }
    }
    let stdout_bytes = stdout_thread.join().unwrap_or_default();
    let stderr_bytes = stderr_thread.join().unwrap_or_default();
    if timed_out {
        return Err(format!(
            "process timed out after {} seconds; stderr: {}",
            timeout_secs,
            String::from_utf8_lossy(&stderr_bytes).trim()
        ));
    }
    let status = status.ok_or_else(|| "process has no exit status".to_string())?;
    let exit_code = status.code();
    let signal = status.signal();
    let exited = exit_code.is_some();
    let shell_status = match exit_code {
        Some(code) => code as i64,
        None => 128 + signal.unwrap_or(0) as i64,
    };
    Ok(ProcessObservation {
        stdout: String::from_utf8_lossy(&stdout_bytes).to_string(),
        stderr: String::from_utf8_lossy(&stderr_bytes).to_string(),
        exited,
        exit_code,
        signal,
        shell_status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_launcher_contains_wire_calls() {
        let entries = vec![Entry {
            native_symbol: "themis_std_x2ecore_x2etypes__probe_x5fcall".to_string(),
            export_name: "probe_call".to_string(),
            allocator_param: false,
        }];
        let c = generate_launcher_c(b"{}", &entries);
        assert!(c.contains("extern long themis_std_x2ecore_x2etypes__probe_x5fcall(void);"));
        assert!(c.contains("printf(\"themis-result: %ld\\n\", r0);"));
        assert!(c.contains("return themis_rt_fini(0);"));
        assert!(c.contains("int main(int argc, char **argv) {"));
        assert!(c.contains("extern int themis_rt_process_init(long, long);"));
        assert!(c.contains("themis_rt_process_init((long)argc, (long)argv) != 0"));
        assert!(c.contains("return 125;"));
    }

    #[test]
    fn generated_launcher_with_entry_allocator_passes_default_heap_handle() {
        let entries = vec![Entry {
            native_symbol: "themis_std_x2ecore_x2etypes__fixture_x5falloc".to_string(),
            export_name: "fixture_alloc".to_string(),
            allocator_param: true,
        }];
        let c = generate_launcher_c(b"{}", &entries);
        assert!(c.contains("extern long themis_std_x2ecore_x2etypes__fixture_x5falloc(long);"));
        assert!(!c.contains("themis_std_x2ecore_x2etypes__fixture_x5falloc(void);"));
        assert!(c.contains("long r0 = themis_std_x2ecore_x2etypes__fixture_x5falloc(0);"));
        assert!(c.contains("printf(\"themis-result: %ld\\n\", r0);"));
    }

    #[test]
    fn fixture_command_sets_argv_env_and_work_dir() {
        let command = fixture_command(Path::new("/bin/true"), Path::new("/tmp/fixture-work"));
        let args: Vec<&std::ffi::OsStr> = command.get_args().collect();
        assert_eq!(args, vec![std::ffi::OsStr::new("themis-fixture-arg")]);
        assert!(command.get_envs().any(|(key, value)| {
            key == FIXTURE_ENV_KEY && value == Some(std::ffi::OsStr::new(FIXTURE_ENV_VALUE))
        }));
        assert_eq!(
            command.get_current_dir(),
            Some(Path::new("/tmp/fixture-work"))
        );
    }

    #[test]
    fn run_with_timeout_passes_fixture_environment() {
        let work_dir =
            std::env::temp_dir().join(format!("stdlib-launcher-probe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&work_dir);
        fs::create_dir_all(&work_dir).expect("create probe dir");
        let probe_c = work_dir.join("probe.c");
        let probe_bin = work_dir.join("probe");
        fs::write(
            &probe_c,
            "#include <stdio.h>\n#include <stdlib.h>\n#include <unistd.h>\nint main(int argc, char **argv) {\n  char cwd[4096];\n  printf(\"argc=%d\\n\", argc);\n  printf(\"arg0=%s\\n\", argv[0]);\n  printf(\"arg1=%s\\n\", argc > 1 ? argv[1] : \"\");\n  printf(\"env=%s\\n\", getenv(\"THEMIS_STDLIB_FIXTURE\") ? getenv(\"THEMIS_STDLIB_FIXTURE\") : \"\");\n  printf(\"cwd=%s\\n\", getcwd(cwd, sizeof cwd) ? cwd : \"\");\n  return 0;\n}\n",
        )
        .expect("write probe source");
        let compile = Command::new(CLANG)
            .arg(&probe_c)
            .arg("-o")
            .arg(&probe_bin)
            .output()
            .expect("run clang");
        assert!(
            compile.status.success(),
            "clang failed: {}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let observation = run_with_timeout(&probe_bin, &work_dir, 5).expect("run probe");
        let canonical = fs::canonicalize(&work_dir).expect("canonicalize work dir");
        let _ = fs::remove_dir_all(&work_dir);
        let lines: Vec<&str> = observation.stdout.lines().collect();
        assert_eq!(lines.len(), 5, "stdout={:?}", observation.stdout);
        // A real C main sees exactly two arguments like the fixture launcher.
        assert_eq!(lines[0], "argc=2");
        assert_eq!(lines[1], "arg0=stdlib-fixture");
        assert_eq!(lines[2], "arg1=themis-fixture-arg");
        assert_eq!(lines[3], "env=fixture-value");
        assert_eq!(lines[4], format!("cwd={}", canonical.display()));
    }
}
