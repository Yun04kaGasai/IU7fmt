//! # iu7fmt
//!
//! Rust command-line formatter for the IU7 C coursework style.
//!
//! The reference CodeChecker reports style problems; clang-format creates a
//! first candidate and the gap-repair pass uses reference diagnostics to refine it.
//! Before writing, the tool checks the original and candidate C tokens, directive
//! bodies, and preprocessed token streams. No identifiers, types or control flow
//! are deliberately rewritten.
//!
//! ## Usage
//!
//! ```text
//! iu7fmt check main.c
//! iu7fmt diff main.c
//! iu7fmt fix --backup main.c
//! ```
//!
//! ## Validation pipeline
//!
//! 1. Discover files and validate their original source with CodeChecker.
//! 2. Format the source, then accept only repairs that reduce diagnostics.
//! 3. Validate token and preprocessor equivalence.
//! 4. Report, preview, or atomically replace the file.
//!
//! This binary crate is documented with private items so the implementation
//! can be browsed locally using `cargo doc --no-deps --document-private-items`.
//! The verification is conservative, but does not prove program equivalence
//! across every compiler or build configuration.

use regex::Regex;
use std::{
    collections::BTreeSet,
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempDir};

/// Embedded clang-format profile; independent of a caller's `.clang-format` file.
const STYLE: &str = include_str!("../iu7.clang-format");
/// Maximum accepted input size in bytes, limiting work on unexpectedly large files.
const MAX_SOURCE: u64 = 2 * 1024 * 1024;
/// Version embedded from the package manifest.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Recoverable CLI errors carry a message intended for the terminal.
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
/// Operation selected by the CLI. Only [`Mode::Fix`] writes source files.
enum Mode {
    /// Validate the original source without proposing edits.
    Check,
    /// Print a unified diff of verified corrections without writing.
    Diff,
    /// Atomically apply verified corrections.
    Fix,
}
/// Parsed arguments; include directories are resolved before any processing.
struct Options {
    /// Operation to perform for each discovered file.
    mode: Mode,
    /// Explicit files or directory roots supplied by the caller.
    paths: Vec<PathBuf>,
    /// Additional include directories, shared by CodeChecker and Clang.
    includes: Vec<PathBuf>,
    /// Keep a separate original copy when writing in fix mode.
    backup: bool,
}
/// Locally built reference CodeChecker, its rule file and standard-header stubs.
struct Oracle {
    /// Directory containing `CodeChecker/` and `std_headers/`.
    root: PathBuf,
}
#[derive(Debug)]
/// A located style violation from CodeChecker or the supplementary course checks.
struct Diagnostic {
    /// One-based source line.
    line: usize,
    /// One-based source column from the reporting checker.
    column: usize,
    /// Original diagnostic text, including the expected value when available.
    message: String,
}
/// Results for one target translation unit, separating style from parse failures.
struct Report {
    /// Located style violations; whitespace-only ones may be repairable.
    issues: Vec<Diagnostic>,
    /// Unlocated messages or parser errors that make automated correction unsafe.
    other: Vec<String>,
}

/// Print command syntax, available options, and the exit-status contract.
fn usage() {
    println!(
        "iu7fmt {VERSION} — стиль C для ИУ7\n\
        iu7fmt check [путь ...]   проверить (без записи)\n\
        iu7fmt diff  [путь ...]   показать предлагаемые изменения\n\
        iu7fmt fix   [путь ...]   безопасно исправить файлы на месте\n\
        -I <каталог>              дополнительные заголовки (повторяемый)\n\
        --backup                  хранить исходник в .iu7fmt.bak (только fix)\n\
        doctor                    проверить зависимости\n\
        --help, --version\n\
        Пути: .c, .h или каталоги. Без путей — текущий каталог.\n\
        Коды: 0 — всё в порядке, 1 — замечания, 2 — ошибка/отказ безопасности."
    );
}

/// Parse command-line arguments without interpreting filenames as shell commands.
///
/// Returns `None` after printing help or version information. The `--` delimiter
/// allows literal paths beginning with a hyphen.
///
/// # Errors
/// Invalid modes, flags, backup usage, or unresolved include paths.
fn args() -> Result<Option<Options>> {
    let mut it = env::args_os().skip(1);
    let Some(mode) = it.next() else {
        usage();
        return Ok(None);
    };
    let mode = match mode.to_str() {
        Some("check" | "--check") => Mode::Check,
        Some("diff" | "--diff") => Mode::Diff,
        Some("fix" | "--fix") => Mode::Fix,
        Some("--help" | "-h" | "help") => {
            usage();
            return Ok(None);
        }
        Some("--version") => {
            println!("iu7fmt {VERSION}");
            return Ok(None);
        }
        _ => return Err("ожидается check, diff или fix".into()),
    };
    let mut opts = Options {
        mode,
        paths: vec![],
        includes: vec![],
        backup: false,
    };
    let mut literal = false;
    while let Some(arg) = it.next() {
        match (literal, arg.to_str()) {
            (false, Some("--")) => literal = true,
            (false, Some("-I" | "--include")) => opts
                .includes
                .push(PathBuf::from(it.next().ok_or("после -I нужен каталог")?)),
            (false, Some("--backup")) => opts.backup = true,
            (false, Some(s)) if s.starts_with("-I") && s.len() > 2 => {
                opts.includes.push(s[2..].into())
            }
            (false, Some(s)) if s.starts_with('-') => {
                return Err(format!("неизвестный параметр {s}"))
            }
            _ => opts.paths.push(arg.into()),
        }
    }
    if opts.paths.is_empty() {
        opts.paths.push(".".into());
    }
    if opts.backup && opts.mode != Mode::Fix {
        return Err("--backup используется только с fix".into());
    }
    opts.includes = opts
        .includes
        .iter()
        .map(|p| {
            p.canonicalize()
                .map_err(|e| format!("{}: {e}", p.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(opts))
}

/// Recognize supported C translation units and headers by extension.
fn source_file(p: &Path) -> bool {
    matches!(p.extension().and_then(|x| x.to_str()), Some("c" | "h"))
}
/// Recursively discover unique C source paths in deterministic order.
///
/// Symlinks and common generated/vendor directories are intentionally skipped.
///
/// # Errors
/// A supplied path cannot be read or canonicalized.
fn collect(p: &Path, result: &mut BTreeSet<PathBuf>) -> Result<()> {
    let meta = fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_file() {
        if source_file(p) {
            result.insert(p.canonicalize().map_err(|e| e.to_string())?);
        }
    } else if meta.is_dir() {
        for entry in fs::read_dir(p).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.')
                || matches!(
                    name.to_str(),
                    Some(
                        "target"
                            | "build"
                            | "vendor"
                            | "node_modules"
                            | "cmake-build-debug"
                            | "cmake-build-release"
                    )
                )
            {
                continue;
            }
            collect(&entry.path(), result)?;
        }
    }
    Ok(())
}

/// Execute a child process with a portable deadline and concurrent pipe draining.
///
/// On timeout the direct child is killed and reaped. Both output streams are
/// drained on separate threads so a full pipe cannot block the timeout loop.
/// The command is always invoked directly, never through a shell.
fn run_command(cmd: &mut Command, data: Option<&str>, seconds: u64) -> Result<Output> {
    cmd.stdin(if data.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("не удалось запустить {:?}: {e}", cmd.get_program()))?;
    let mut stdout = child.stdout.take().ok_or("missing stdout")?;
    let mut stderr = child.stderr.take().ok_or("missing stderr")?;
    let out_reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let err_reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        stderr.read_to_end(&mut bytes).map(|_| bytes)
    });
    let writer = data.map(|data| {
        let mut input = child.stdin.take().expect("piped stdin");
        let bytes = data.as_bytes().to_vec();
        std::thread::spawn(move || input.write_all(&bytes))
    });
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{:?}: превышен тайм-аут {seconds} с",
                    cmd.get_program()
                ));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    };
    if let Some(writer) = writer {
        let written = writer.join().map_err(|_| "stdin thread failed")?;
        if status.success() {
            written.map_err(|e| e.to_string())?;
        }
    }
    let stdout = out_reader
        .join()
        .map_err(|_| "stdout thread failed")?
        .map_err(|e| e.to_string())?;
    let stderr = err_reader
        .join()
        .map_err(|_| "stderr thread failed")?
        .map_err(|e| e.to_string())?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Locate a locally installed executable, including platform-specific LLVM
/// locations and versioned distribution package commands.
fn llvm_tool(name: &str, variable: &str) -> Result<PathBuf> {
    if let Some(path) = env::var_os(variable) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return env::current_dir()
                .map(|cwd| cwd.join(path))
                .map_err(|e| e.to_string());
        }
        return Err(format!("{variable}: executable not found"));
    }
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|v| env::split_paths(&v).collect())
        .unwrap_or_default();
    if cfg!(target_os = "macos") {
        dirs.insert(0, PathBuf::from("/opt/homebrew/opt/llvm/bin"));
        dirs.insert(0, PathBuf::from("/usr/local/opt/llvm/bin"));
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(root) = env::var_os(var) {
                dirs.insert(0, PathBuf::from(root).join("LLVM/bin"));
            }
        }
    }
    let mut names = vec![name.to_string()];
    for version in (19..=26).rev() {
        names.push(format!("{name}-{version}"));
    }
    for n in names {
        for dir in &dirs {
            if dir.as_os_str().is_empty() {
                continue;
            }
            let file = dir.join(if cfg!(windows) {
                format!("{n}.exe")
            } else {
                n.clone()
            });
            if file.is_file() {
                // Preserve argv[0]: compiler launchers such as ccache use their symlink name.
                return env::current_dir()
                    .map(|cwd| cwd.join(file))
                    .map_err(|e| e.to_string());
            }
        }
    }
    Err(format!(
        "не найден {name}; установи LLVM/clang-format или укажи {variable}"
    ))
}

/// Default per-user data directory for a local copy of CodeChecker.
fn user_checker_root() -> Option<PathBuf> {
    if cfg!(windows) {
        return env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("IU7fmt/codechecker"));
    }
    let home = env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|p| p.join("Library/Application Support/IU7fmt/codechecker"));
    }
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|p| p.join(".local/share")))
        .map(|p| p.join("iu7fmt/codechecker"))
}

/// Run an LLVM tool with source text on stdin (without platform-specific timeout utilities).
fn cmd_input(program: &str, argv: &[String], data: &str, cwd: &Path) -> Result<Output> {
    let variable = if program == "clang" {
        "IU7_CLANG"
    } else {
        "IU7_CLANG_FORMAT"
    };
    let mut cmd = Command::new(llvm_tool(program, variable)?);
    cmd.args(argv).current_dir(cwd);
    run_command(&mut cmd, Some(data), 20)
}

/// Print runtime dependencies and the selected local reference-checker root.
fn doctor() -> u8 {
    let mut ok = true;
    for (name, var) in [("clang", "IU7_CLANG"), ("clang-format", "IU7_CLANG_FORMAT")] {
        match llvm_tool(name, var).and_then(|path| {
            let mut cmd = Command::new(&path);
            cmd.arg("--version");
            let output = run_command(&mut cmd, None, 5)?;
            if output.status.success() {
                let version = String::from_utf8_lossy(&output.stdout);
                println!(
                    "OK {name}: {} ({})",
                    path.display(),
                    version.lines().next().unwrap_or("")
                );
                Ok(())
            } else {
                Err(format!("{name} failed: {}", output.status))
            }
        }) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("MISSING {name}: {e}");
                ok = false;
            }
        }
    }
    match Oracle::locate().and_then(|oracle| {
        let mut cmd = Command::new(oracle.root.join("CodeChecker/CodeChecker.exe"));
        cmd.arg("--version");
        let output = run_command(&mut cmd, None, 5)?;
        if output.status.success() {
            println!("OK CodeChecker: {}", oracle.root.display());
            Ok(())
        } else {
            Err("CodeChecker --version failed".into())
        }
    }) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("MISSING CodeChecker: {e}");
            ok = false;
        }
    }
    if ok {
        0
    } else {
        2
    }
}

impl Oracle {
    /// Resolve the bundled reference implementation or an explicitly configured root.
    ///
    /// # Errors
    /// The executable, rule file or system-header stubs are missing.
    fn locate() -> Result<Self> {
        let required = [
            "CodeChecker/CodeChecker.exe",
            "CodeChecker/Rules.txt",
            "std_headers",
        ];
        let mut candidates = vec![];
        if let Some(path) = env::var_os("IU7_CODECHECKER_ROOT") {
            candidates.push(PathBuf::from(path));
        } else {
            if let Some(root) = user_checker_root() {
                candidates.push(root);
            }
            if let Ok(exe) = env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("codechecker"));
                }
            }
            if !cfg!(windows) {
                candidates.extend([
                    PathBuf::from("/usr/local/share/iu7fmt/codechecker"),
                    PathBuf::from("/usr/share/iu7fmt/codechecker"),
                ]);
            }
            // Developer builds may use the locally prepared vendor directory.
            candidates
                .push(Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/CodeChecker-master"));
        }
        for root in candidates {
            if required.iter().all(|file| root.join(file).exists()) {
                return Ok(Self {
                    root: root.canonicalize().map_err(|e| e.to_string())?,
                });
            }
        }
        Err("не найден CodeChecker; запусти setup-checker.py с оригинальным ZIP или укажи IU7_CODECHECKER_ROOT".into())
    }
    /// Check one source file using the original CodeChecker rule set.
    ///
    /// `path` may be a temporary candidate; `original` supplies its real include
    /// context. Included-header warnings are not duplicated as target warnings.
    /// The reference checker can emit a parser error even with status zero, so
    /// unrecognized output is recorded separately from style diagnostics.
    ///
    /// # Errors
    /// CodeChecker fails to start, crashes, or exceeds its timeout.
    fn check(&self, path: &Path, original: &Path, includes: &[PathBuf]) -> Result<Report> {
        let parent = original.parent().ok_or("нет родительского каталога")?;
        let mut cmd = Command::new(self.root.join("CodeChecker/CodeChecker.exe"));
        cmd.arg("--rules")
            .arg(self.root.join("CodeChecker/Rules.txt"))
            .arg("--system-include")
            .arg(self.root.join("std_headers"))
            .arg("--include")
            .arg(parent);
        for p in includes {
            cmd.arg("--include").arg(p);
        }
        cmd.arg(path).current_dir(parent);
        let out = run_command(&mut cmd, None, 15)?;
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err(format!(
                "CodeChecker завершился аварийно/по тайм-ауту: {}",
                out.status
            ));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut report = Report {
            issues: vec![],
            other: vec![],
        };
        let re = Regex::new(r"^(.+)\((\d+),(\d+)\): (.*)$").unwrap();
        for line in stdout.lines().filter(|x| !x.trim().is_empty()) {
            if let Some(cap) = re.captures(line) {
                let file = Path::new(&cap[1]);
                // Included headers are checked separately when in the requested file set.
                if file == path || file.canonicalize().ok().as_deref() == Some(path) {
                    let msg = cap[4].to_string();
                    if !msg.starts_with("Incorrect")
                        && msg != "Mixed spaces and tabs is not allowed"
                    {
                        report.other.push(msg);
                    } else {
                        report.issues.push(Diagnostic {
                            line: cap[2].parse().unwrap_or(1),
                            column: cap[3].parse().unwrap_or(1),
                            message: msg,
                        });
                    }
                }
            } else {
                report.other.push(line.to_string());
            }
        }
        if !out.stderr.is_empty() {
            report
                .other
                .push(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        if !out.status.success() && stdout.trim().is_empty() {
            report
                .other
                .push("CodeChecker вернул ошибку без подробностей".into());
        }
        Ok(report)
    }
}

#[derive(Clone, Copy, Debug)]
/// A borrowed source lexeme with byte offsets into the original UTF-8 string.
struct Token<'a> {
    /// Inclusive start offset, in bytes.
    start: usize,
    /// Exclusive end offset, in bytes.
    end: usize,
    /// Exact spelling; whitespace between tokens is not included.
    text: &'a str,
}
/// Identify bytes that can continue an identifier or preprocessing number.
fn ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 128
}
/// Conservatively tokenize C source for equivalence checks and gap corrections.
///
/// Preserves comments, string/character literals (including encoding prefixes),
/// preprocessing numbers and multi-character punctuators. This is not a full C
/// parser; the original CodeChecker and Clang provide independent validation.
fn lex(s: &str) -> Vec<Token<'_>> {
    let b = s.as_bytes();
    let mut pos = 0;
    let mut out = Vec::new();
    const PUNCT: &[&str] = &[
        "%:%:", ">>=", "<<=", "...", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&",
        "||", "*=", "/=", "%=", "+=", "-=", "&=", "^=", "|=", "##", "<:", ":>", "<%", "%>", "%:",
    ];
    while pos < b.len() {
        if b[pos].is_ascii_whitespace() {
            pos += 1;
            continue;
        }
        let start = pos;
        if b[pos..].starts_with(b"//") {
            pos += 2;
            while pos < b.len() && b[pos] != b'\n' {
                pos += 1;
            }
        } else if b[pos..].starts_with(b"/*") {
            pos += 2;
            while pos + 1 < b.len() && !b[pos..].starts_with(b"*/") {
                pos += 1;
            }
            pos = (pos + 2).min(b.len());
        } else {
            // C encoding prefixes are part of the literal, not separate identifiers.
            let prefix = ["u8", "L", "u", "U", ""].into_iter().find(|p| {
                b[pos..].starts_with(p.as_bytes())
                    && b.get(pos + p.len())
                        .is_some_and(|&c| c == b'\'' || c == b'"')
            });
            if let Some(prefix) = prefix {
                pos += prefix.len();
                let quote = b[pos];
                pos += 1;
                while pos < b.len() {
                    let c = b[pos];
                    pos += 1;
                    if c == b'\\' {
                        pos = (pos + 1).min(b.len());
                    } else if c == quote {
                        break;
                    }
                }
            } else if b[pos].is_ascii_digit()
                || (b[pos] == b'.' && b.get(pos + 1).is_some_and(u8::is_ascii_digit))
            {
                pos += 1;
                while pos < b.len()
                    && (ident(b[pos])
                        || b[pos] == b'.'
                        || (matches!(b[pos], b'+' | b'-')
                            && matches!(b[pos - 1], b'e' | b'E' | b'p' | b'P')))
                {
                    pos += 1;
                }
            } else if ident(b[pos]) {
                pos += 1;
                while pos < b.len() && ident(b[pos]) {
                    pos += 1;
                }
            } else if let Some(p) = PUNCT.iter().find(|p| b[pos..].starts_with(p.as_bytes())) {
                pos += p.len();
            } else {
                pos += 1;
            }
        }
        // Line-comment trailing whitespace is not source content (except for backslash-newline).
        out.push(Token {
            start,
            end: pos,
            text: &s[start..pos],
        });
    }
    out
}
/// Create a lexical signature independent of inter-token whitespace.
///
/// Trailing horizontal whitespace on ordinary line comments is ignored, but
/// literal spellings and possible backslash-newline continuations are preserved.
fn sig(s: &str) -> Vec<&str> {
    lex(s)
        .into_iter()
        .map(|t| {
            if t.text.starts_with("//") {
                let trim = t.text.trim_end_matches([' ', '\t', '\r']);
                if !trim.ends_with('\\') {
                    trim
                } else {
                    t.text
                }
            } else {
                t.text
            }
        })
        .collect()
}
/// Extract complete physical preprocessor-directive bodies in source order.
///
/// The leading indentation is ignored; the body and continuation lines are
/// kept exact so function-like macro adjacency and token pasting are protected.
fn directives(s: &str) -> Vec<String> {
    // Require exact directive body and physical continuation lines, excluding indentation
    // before #. This guards function-like macro definition adjacency and token pasting.
    let mut result = Vec::new();
    let mut lines = s.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let trim = line.trim_start_matches([' ', '\t']);
        if trim.starts_with('#') || trim.starts_with("%:") {
            let mut d = trim.to_string();
            while d.trim_end_matches(['\n', '\r']).ends_with('\\') {
                let Some(next) = lines.next() else {
                    break;
                };
                // check only the current physical line to avoid looping on the earlier backslash
                d.push_str(next);
                if !next.trim_end_matches(['\n', '\r']).ends_with('\\') {
                    break;
                }
            }
            result.push(d);
        }
    }
    result
}
/// Require unchanged lexical meaning and exact preprocessor-directive bodies.
///
/// # Errors
/// The candidate differs in tokens, literals, comments or directive content.
fn preserve(original: &str, candidate: &str) -> Result<()> {
    if sig(original) != sig(candidate) {
        return Err("изменились C-токены, строковые литералы или комментарии".into());
    }
    if directives(original) != directives(candidate) {
        return Err("изменился текст директивы препроцессора".into());
    }
    Ok(())
}
/// Obtain the preprocessed C99 translation unit with the original include context.
///
/// Both versions are passed through standard input with identical arguments, so
/// only their contents differ. Line markers are suppressed using `-P`.
///
/// # Errors
/// Clang fails, emits invalid UTF-8 or cannot resolve a required header.
fn preprocessed(s: &str, path: &Path, includes: &[PathBuf]) -> Result<String> {
    let cwd = path.parent().ok_or("missing parent")?;
    let mut argv = vec![
        "-E".into(),
        "-P".into(),
        "-x".into(),
        "c".into(),
        "-std=c99".into(),
        "-I".into(),
        cwd.to_string_lossy().into_owned(),
    ];
    for p in includes {
        argv.extend(["-I".into(), p.to_string_lossy().into_owned()]);
    }
    argv.push("-".into());
    let out = cmd_input("clang", &argv, s, cwd)?;
    if !out.status.success() {
        return Err(format!(
            "clang -E не смог проверить исходник: {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(3)
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    String::from_utf8(out.stdout).map_err(|_| "вывод препроцессора не UTF-8".into())
}
/// Require both raw-token and preprocessed-token equivalence before writing.
///
/// This catches ordinary accidental edits as well as whitespace-sensitive macro
/// stringification and changes to `__LINE__`. It is a conservative guard for this
/// preprocessing configuration, not a proof of equivalence for all builds.
///
/// # Errors
/// Either equivalence check fails or preprocessing cannot complete.
fn behavior_guard(a: &str, b: &str, path: &Path, includes: &[PathBuf]) -> Result<()> {
    preserve(a, b)?;
    let left = preprocessed(a, path, includes)?;
    let right = preprocessed(b, path, includes)?;
    if sig(&left) != sig(&right) {
        return Err("результат препроцессора изменился (например, #, __LINE__ или макрос)".into());
    }
    Ok(())
}
/// Produce the first formatting candidate using the embedded IU7 profile.
///
/// The original file is not opened for writing. Incomplete formatting is treated
/// as an error, and the result is validated before it can become a correction.
///
/// # Errors
/// clang-format fails to start, cannot format the input or returns invalid UTF-8.
fn clang_format(s: &str, path: &Path) -> Result<String> {
    let argv = vec![
        format!("--style={STYLE}"),
        format!("--assume-filename={}", path.display()),
        "--fail-on-incomplete-format".into(),
    ];
    let out = cmd_input(
        "clang-format",
        &argv,
        s,
        path.parent().ok_or("missing parent")?,
    )?;
    if !out.status.success() {
        return Err(format!(
            "clang-format: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

/// Collect supplemental course-style diagnostics not covered by the rule archive.
///
/// Checks line length, trailing whitespace, tab indentation, directive placement
/// and obvious unbounded-loop syntax. The latter is reported for manual review.
fn extra(s: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, line) in s.lines().enumerate() {
        let line_num = i + 1;
        let mut emit = |col, msg: &str| {
            out.push(Diagnostic {
                line: line_num,
                column: col,
                message: msg.into(),
            })
        };
        if line.chars().count() > 80 {
            emit(81, "[курс] строка длиннее 80 символов");
        }
        if line.ends_with([' ', '\t']) {
            emit(line.len(), "[курс] пробелы в конце строки");
        }
        let indent = line
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .collect::<String>();
        if indent.contains('\t') {
            emit(1, "[курс] отступ табуляцией, нужны 4 пробела");
        }
        if !indent.is_empty() && line.trim_start().starts_with('#') {
            emit(1, "[курс] директива не с первого столбца");
        }
    }
    // Flag explicitly forbidden infinite-loop syntax, ignoring strings and comments.
    let tokens = lex(s);
    let code: Vec<_> = tokens
        .iter()
        .filter(|t| !t.text.starts_with("//") && !t.text.starts_with("/*"))
        .collect();
    for w in code.windows(4) {
        let t = [w[0].text, w[1].text, w[2].text, w[3].text];
        if matches!(
            &t,
            ["while", "(", "1" | "true", ")"] | ["for", "(", ";", ";"]
        ) {
            let before = &s[..w[0].start];
            out.push(Diagnostic {
                line: before.bytes().filter(|&x| x == b'\n').count() + 1,
                column: before.rsplit('\n').next().unwrap_or("").len() + 1,
                message: "[курс] цикл без явного условия выхода (проверить вручную)".into(),
            });
        }
    }
    out
}

// The official checker emits an exact source position and expected whitespace.
// Only modify gaps, never lexemes, and verify any repairs against the checker again.
/// Attempt a single whitespace-only correction using CodeChecker's exact diagnostic.
///
/// Only gaps adjacent to the reported token are modified. Semantic diagnostics,
/// preprocessor lines, ambiguous positions and unsafe joins return `None`.
/// The candidate must still pass lexical preservation and a fresh oracle check.
fn gap_repair(s: &str, issue: &Diagnostic) -> Option<String> {
    if issue.line == 0 || issue.column == 0 {
        return None;
    }
    let line_start = if issue.line == 1 {
        0
    } else {
        s.match_indices('\n').nth(issue.line - 2)?.0 + 1
    };
    let at = line_start + issue.column - 1;
    let tokens = lex(s);
    let idx = tokens.iter().position(|t| t.start == at)?;
    let t = tokens[idx];
    // Don't repair preprocessor lines; their whitespace may change macro meaning.
    let line = &s[line_start
        ..s[line_start..]
            .find('\n')
            .map_or(s.len(), |i| line_start + i)];
    if line.trim_start().starts_with('#') || line.trim_end().ends_with('\\') {
        return None;
    }
    let msg = &issue.message;
    let indent = Regex::new(r"^Incorrect indent, \(\d+, but expeted (\d+)\)").unwrap();
    let spacing = Regex::new(
        r"^Incorrect (spaces|lines) count (before|after) lexema \(\d+, but expected (\d+)\)",
    )
    .unwrap();
    let (a, b, sub) = if let Some(c) = indent.captures(msg) {
        if !s[line_start..t.start]
            .bytes()
            .all(|b| b == b' ' || b == b'\t')
        {
            return None;
        }
        (
            line_start,
            t.start,
            " ".repeat(c[1].parse::<usize>().ok()?.min(256)),
        )
    } else {
        let c = spacing.captures(msg)?;
        let after = &c[2] == "after";
        let n = c[3].parse::<usize>().ok()?.min(256);
        let (a, b) = if after {
            (t.end, tokens.get(idx + 1)?.start)
        } else {
            (tokens.get(idx.checked_sub(1)?)?.end, t.start)
        };
        let gap = s.get(a..b)?;
        if !gap.bytes().all(|b| b.is_ascii_whitespace()) {
            return None;
        }
        if &c[1] == "spaces" {
            if gap.contains('\n') {
                return None;
            } // indentation handled separately
            (a, b, " ".repeat(n))
        } else {
            if n == 0 {
                return None;
            } // do not join lines, particularly // comments
            if gap.contains('\n') && gap.bytes().filter(|&x| x == b'\n').count() == n {
                return None;
            }
            let col = line.bytes().take_while(|&b| b == b' ').count();
            (a, b, format!("{}{}", "\n".repeat(n), " ".repeat(col)))
        }
    };
    if s.get(a..b)? == sub {
        return None;
    }
    let mut result = s.to_string();
    result.replace_range(a..b, &sub);
    if preserve(s, &result).is_ok() {
        Some(result)
    } else {
        None
    }
}

/// Print located diagnostics and distinguish parser failures from style issues.
fn display(path: &Path, issues: &[Diagnostic], other: &[String]) {
    for i in issues {
        println!("{}:{}:{}: {}", path.display(), i.line, i.column, i.message);
    }
    for msg in other {
        eprintln!(
            "{}: CodeChecker не смог подтвердить разбор: {}",
            path.display(),
            msg
        );
    }
}
/// Materialize a candidate in a temporary directory and validate it.
///
/// Original include paths are retained for header resolution. The temporary
/// filename is deliberately reused by successive repair attempts.
///
/// # Errors
/// Temporary file creation or reference checking fails.
fn report_for(
    oracle: &Oracle,
    text: &str,
    orig: &Path,
    includes: &[PathBuf],
    tmp: &TempDir,
) -> Result<(Report, PathBuf)> {
    let path = tmp.path().join(orig.file_name().ok_or("filename missing")?);
    fs::write(&path, text).map_err(|e| e.to_string())?;
    let mut report = oracle.check(&path, orig, includes)?;
    report.issues.extend(extra(text));
    Ok((report, path))
}
/// Replace a previously validated source file using a same-directory temporary file.
///
/// Preserves permissions and refuses changed originals or symbolic links. An
/// optional backup is created with `create_new` so it cannot overwrite an older
/// backup. The completed candidate is then persisted by an atomic rename.
///
/// # Errors
/// The source changed after it was read, the backup already exists, or file I/O fails.
fn atomic_replace(path: &Path, original: &str, candidate: &str, backup: bool) -> Result<()> {
    if fs::symlink_metadata(path)
        .map_err(|e| e.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err("не заменяю символическую ссылку".into());
    }
    if fs::read(path).map_err(|e| e.to_string())? != original.as_bytes() {
        return Err("файл изменился после чтения, ничего не записано".into());
    }
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if backup {
        let name = format!("{}.iu7fmt.bak", path.file_name().unwrap().to_string_lossy());
        let target = path.with_file_name(name);
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&target)
            .map_err(|e| format!("{}: {e}", target.display()))?;
        f.set_permissions(meta.permissions())
            .map_err(|e| e.to_string())?;
        f.write_all(original.as_bytes())
            .map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    let mut f =
        NamedTempFile::new_in(path.parent().ok_or("missing parent")?).map_err(|e| e.to_string())?;
    f.as_file()
        .set_permissions(meta.permissions())
        .map_err(|e| e.to_string())?;
    f.write_all(candidate.as_bytes())
        .map_err(|e| e.to_string())?;
    f.as_file().sync_all().map_err(|e| e.to_string())?;
    f.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}
/// Execute the selected operation for one source file.
///
/// Check mode reports the original; diff/fix first generate a candidate, refine
/// it only when the number of diagnosed violations decreases, and apply both
/// equivalence checks. Remaining non-repairable diagnostics produce exit code 1.
///
/// # Errors
/// The source cannot be read, a required tool fails, or a safety check refuses
/// automatic correction. The original source is left untouched for that file.
fn process(path: &Path, opts: &Options, oracle: &Oracle) -> Result<u8> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > MAX_SOURCE {
        return Err("файл больше 2 МиБ".into());
    }
    let original = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut before = oracle.check(path, path, &opts.includes)?;
    before.issues.extend(extra(&original));
    if opts.mode == Mode::Check {
        display(path, &before.issues, &before.other);
        return Ok(if !before.other.is_empty() {
            2
        } else if !before.issues.is_empty() {
            1
        } else {
            0
        });
    }
    if !before.other.is_empty() {
        display(path, &before.issues, &before.other);
        return Err("не форматирую исходник с непроверенным разбором".into());
    }
    if before.issues.is_empty() {
        return Ok(0);
    }
    let mut candidate = clang_format(&original, path)?;
    preserve(&original, &candidate)?;
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let (mut verified, mut temp) = report_for(oracle, &candidate, path, &opts.includes, &tmp)?;
    // Iteratively accept only a strict decrease in reported problems; never guess semantic edits.
    for _ in 0..16 {
        if !verified.other.is_empty() {
            break;
        }
        let mut accepted = None;
        for issue in &verified.issues {
            if let Some(next) = gap_repair(&candidate, issue) {
                let (report, p) = report_for(oracle, &next, path, &opts.includes, &tmp)?;
                if report.other.is_empty() && report.issues.len() < verified.issues.len() {
                    accepted = Some((next, report, p));
                    break;
                }
            }
        }
        if let Some((next, r, p)) = accepted {
            candidate = next;
            verified = r;
            temp = p;
        } else {
            break;
        }
    }
    // Re-create the last accepted candidate; rejected trial writes reused the same temporary path.
    fs::write(&temp, &candidate).map_err(|e| e.to_string())?;
    if !verified.other.is_empty() {
        display(path, &verified.issues, &verified.other);
        return Err("CodeChecker не смог разобрать результат; исходник не изменён".into());
    }
    if verified.issues.len() > before.issues.len() {
        return Err("форматирование увеличило число нарушений; исходник не изменён".into());
    }
    if candidate != original {
        behavior_guard(&original, &candidate, path, &opts.includes)?;
        if opts.mode == Mode::Fix {
            atomic_replace(path, &original, &candidate, opts.backup)?;
            println!(
                "исправлен: {} ({} → {})",
                path.display(),
                before.issues.len(),
                verified.issues.len()
            );
        } else {
            // Unified diff is generated in-process, including on Windows.
            let label = path.to_string_lossy();
            let formatted_label = format!("{label} (iu7fmt)");
            let diff = similar::TextDiff::from_lines(&original, &candidate);
            print!("{}", diff.unified_diff().header(&label, &formatted_label));
        }
    }
    display(path, &verified.issues, &verified.other);
    Ok(u8::from(
        !verified.issues.is_empty() || opts.mode == Mode::Diff && candidate != original,
    ))
}
/// CLI entry point: process each file and return the most severe exit status.
fn main() {
    if env::args_os()
        .nth(1)
        .is_some_and(|x| x == "doctor" || x == "--doctor")
    {
        std::process::exit(doctor().into());
    }
    let result = (|| -> Result<u8> {
        let Some(opts) = args()? else {
            return Ok(0);
        };
        let oracle = Oracle::locate()?;
        let mut paths = BTreeSet::new();
        for p in &opts.paths {
            collect(p, &mut paths)?;
        }
        if paths.is_empty() {
            return Err("не найдено файлов .c/.h".into());
        }
        let mut status = 0;
        for p in &paths {
            match process(p, &opts, &oracle) {
                Ok(rc) => status = status.max(rc),
                Err(e) => {
                    eprintln!("{}: {e}", p.display());
                    status = 2;
                }
            }
        }
        eprintln!(
            "Проверено файлов: {}. {}",
            paths.len(),
            match status {
                0 => "OK",
                1 => "Есть изменения/замечания",
                _ => "Есть ошибки или отказ безопасности",
            }
        );
        Ok(status)
    })();
    std::process::exit(match result {
        Ok(rc) => rc as i32,
        Err(e) => {
            eprintln!("iu7fmt: {e}");
            2
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_guard() {
        assert!(preserve("int x=1;", "int x = 1;\n").is_ok());
        assert!(preserve("int x=1;", "int x = 2;").is_err());
        assert!(preserve("char *x=\"a b\";", "char *x = \"ab\";").is_err());
        assert!(preserve("int x = a + +b;", "int x = a++b;").is_err());
        assert!(preserve("#define F(x) x\n", " #define F (x) x\n").is_err());
        assert!(preserve("#define X a \\\n b\n", " #define X a \\\n b\n").is_ok());
        assert!(preserve("const char *s = u8\"s\";", "const char *s = u8 \"s\";").is_err());
    }
    #[test]
    fn diagnostics_ignore_strings() {
        assert!(extra("char *s = \"while (1)\";\n// for (;;)\n").is_empty());
        assert_eq!(extra("while (1) {}\n").len(), 1);
    }
    #[test]
    fn repair_spacing() {
        let a = "int x=1;\n";
        let d = Diagnostic {
            line: 1,
            column: 6,
            message: "Incorrect spaces count before lexema (0, but expected 1)".into(),
        };
        assert_eq!(gap_repair(a, &d).unwrap(), "int x =1;\n");
    }
}
