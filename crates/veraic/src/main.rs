//! veraic: command-line front end of VERAI 5.1 (Annex H.1).
//!
//! Commands so far (stages 0 to 2):
//!
//! - `veraic parse FILE`: lexes and parses FILE as a program (A.1 to A.6). Prints nothing when it
//!   parses.
//! - `veraic fmt FILE`: writes FILE formatted to standard output, with every comment kept between
//!   the same two tokens (the printer of verai-syntax). The file itself is not changed.
//! - `veraic check FILE...`: elaborates and checks the program that the prelude and the files make
//!   (H.4), in mode NoRefinements: contracts are read and not proved. Prints only warnings when it
//!   accepts the program.
//! - `veraic run --unchecked FILE...`: checks the program in the same way, and runs its `main` if it is
//!   accepted (P.5).
//! - `veraic doc-check [SPEC_DIR]`: checks that the tables the crates mirror equal the specification
//!   (Appendices A, B and P, and F.5) and that every reference in it resolves (D23, RV-16). SPEC_DIR
//!   is docs/spec/verai-5.1 by default. Each problem is printed as `FILE:LINE: message`.
//!
//! Diagnostics go to standard error, one per line, as `FILE:LINE:COLUMN: error E-103: message`,
//! with their notes on the lines that follow. The exit status is the one of the grammar
//! recognisers (tools/grammar_check.py): 0 when the command succeeds, 1 when the program has an
//! error (for `doc-check`, when the specification and the code disagree; for `run`, also when the run
//! ends with a trap, gets stuck or needs too much memory), 2 when the command is used wrongly (unknown
//! command, wrong number of arguments, a file that cannot be read as UTF-8 text) or needs what a later
//! stage brings.

mod doc_check;

use std::path::Path;
use std::process::ExitCode;
use verai_elab::{Accepted, FIRST_FILE, Problem};
use verai_eval::{Computer, Host, Machine, NoHost, Outcome};
use verai_syntax::{Diag, FileId, Span, format_source, parse_source};

const USAGE: &str = "usage: veraic parse FILE
       veraic fmt FILE
       veraic check FILE...
       veraic run --unchecked FILE...
       veraic doc-check [SPEC_DIR]";

/// The commands of H.1 that later stages implement.
const LATER: [&str; 2] = ["vc", "tclp-serve"];

/// Where `doc-check` reads the specification when no directory is given.
const SPEC_DIR: &str = "docs/spec/verai-5.1";

fn main() -> ExitCode {
    // The types of a program can be thousands of levels deep, once its aliases are expanded, and the stack
    // that the system gives is too small to drop them.
    let command = || run(&std::env::args().skip(1).collect::<Vec<String>>());
    let big = std::thread::Builder::new().stack_size(verai_elab::STACK_SIZE);
    let thread = big.spawn(command).map(std::thread::JoinHandle::join);
    match thread {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => ExitCode::from(101),
        Err(_) => command(),
    }
}

fn misuse(msg: &str) -> ExitCode {
    eprintln!("veraic: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn run(args: &[String]) -> ExitCode {
    let (command, path) = match args {
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [command] if command == "doc-check" => return doc_check(SPEC_DIR),
        [command, dir] if command == "doc-check" => return doc_check(dir),
        [command, rest @ ..] if command == "run" => return run_files(rest),
        [command, rest @ ..] if command == "check" => return check_files(rest),
        [command, path] => (command.as_str(), path.as_str()),
        [] => return misuse("no command given"),
        [command, ..] if LATER.contains(&command.as_str()) => {
            return misuse(&format!("`{command}` comes with a later stage of VERAI"));
        }
        _ => return misuse("expected a command and one file"),
    };
    if LATER.contains(&command) {
        return misuse(&format!("`{command}` comes with a later stage of VERAI"));
    }
    if command != "parse" && command != "fmt" {
        return misuse(&format!("unknown command `{command}`"));
    }
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) => return misuse(&format!("cannot read {path}: {e}")),
    };
    let result = if command == "parse" {
        parse_source(FileId(0), &src).map(|_| None)
    } else {
        format_source(FileId(0), &src).map(Some)
    };
    match result {
        Ok(formatted) => {
            if let Some(text) = formatted {
                print!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            for d in &diags {
                eprintln!("{}", render(path, &src, d));
            }
            ExitCode::from(1)
        }
    }
}

/// The files of a program, by path and text.
struct Sources {
    paths: Vec<String>,
    texts: Vec<String>,
}

impl Sources {
    fn read(paths: Vec<String>) -> Result<Sources, ExitCode> {
        let mut texts = Vec::new();
        for path in &paths {
            match std::fs::read_to_string(path) {
                Ok(src) => texts.push(src),
                Err(e) => return Err(misuse(&format!("cannot read {path}: {e}"))),
            }
        }
        Ok(Sources { paths, texts })
    }

    /// The path and the text that a span is of.
    fn of(&self, span: Span) -> (&str, &str) {
        let n = span.file().0.checked_sub(FIRST_FILE.0);
        let n = n
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(usize::MAX);
        match (self.paths.get(n), self.texts.get(n)) {
            (Some(path), Some(text)) => (path, text),
            _ => ("prelude.verai", verai_elab::PRELUDE),
        }
    }

    fn say(&self, d: &Diag) {
        let (path, text) = self.of(d.span());
        eprintln!("{}", render(path, text, d));
    }

    fn say_plain(&self, span: Span, msg: &str) {
        let (path, text) = self.of(span);
        eprintln!("{}: {msg}", position(path, text, span));
    }

    /// Checks the program and writes every diagnostic. The error is the exit status.
    fn check(&self, host_prelude: &str) -> Result<Accepted, ExitCode> {
        let files: Vec<&str> = self.texts.iter().map(String::as_str).collect();
        let problems = match verai_elab::check(host_prelude, &files) {
            Ok(accepted) => {
                accepted.warnings.iter().for_each(|d| self.say(d));
                return Ok(accepted);
            }
            Err(problems) => problems,
        };
        let mut status = 2;
        for p in &problems {
            match p {
                Problem::Diag(d) => {
                    status = 1;
                    self.say(d);
                }
                Problem::NotYet { span, msg } => {
                    self.say_plain(*span, &format!("not supported yet: {msg}"));
                }
            }
        }
        Err(ExitCode::from(status))
    }
}

/// `veraic check FILE...`
fn check_files(args: &[String]) -> ExitCode {
    if let Some(flag) = args.iter().find(|a| a.starts_with('-')) {
        return misuse(&format!("unknown option `{flag}`"));
    }
    if args.is_empty() {
        return misuse("`check` needs a file");
    }
    let checked = Sources::read(args.to_vec()).and_then(|s| s.check(NoHost.prelude_extension()));
    match checked {
        Ok(_) => ExitCode::SUCCESS,
        Err(status) => status,
    }
}

/// `veraic run --unchecked FILE...`
fn run_files(args: &[String]) -> ExitCode {
    let mut paths: Vec<String> = Vec::new();
    let mut unchecked = false;
    for a in args {
        match a.as_str() {
            "--unchecked" => unchecked = true,
            flag if flag.starts_with('-') => return misuse(&format!("unknown option `{flag}`")),
            _ => paths.push(a.clone()),
        }
    }
    if paths.is_empty() {
        return misuse("`run` needs a file");
    }
    if !unchecked {
        return misuse(
            "`run` without `--unchecked` comes with a later stage of VERAI: it proves the contracts \
             first",
        );
    }
    let mut host = NoHost;
    let sources = match Sources::read(paths) {
        Ok(sources) => sources,
        Err(status) => return status,
    };
    let accepted = match sources.check(host.prelude_extension()) {
        Ok(accepted) => accepted,
        Err(status) => return status,
    };
    let mut world = Computer::default();
    // The program that runs is the one that was checked (F-09).
    let (program, digest) = (&accepted.program, accepted.checked.digest);
    let ran = Machine::new(program, digest, &mut host, &mut world).and_then(|mut m| m.main());
    match ran {
        Ok(Outcome::Done(_)) => return ExitCode::SUCCESS,
        Ok(Outcome::Trap(d)) | Err(d) => sources.say(&d),
        Ok(Outcome::Stuck { span, msg }) => {
            sources.say_plain(span, &format!("the run is stuck: {msg}"));
        }
        Ok(Outcome::Exhausted { span, msg }) => {
            sources.say_plain(span, &format!("the run was stopped: {msg}"));
        }
        // Only a host parks a run, and this command has none.
        Ok(Outcome::Parked(_)) => eprintln!("veraic: the run was suspended"),
    }
    ExitCode::from(1)
}

fn doc_check(dir: &str) -> ExitCode {
    match doc_check::check(Path::new(dir)) {
        Err(e) => misuse(&e),
        Ok(problems) if problems.is_empty() => {
            println!(
                "doc-check: the mirrors of Appendices A, B and P and of F.5 equal {dir}, every reference in it \
                 resolves, and every entry of SOUNDNESS.md names a regression that exists"
            );
            ExitCode::SUCCESS
        }
        Ok(problems) => {
            for p in &problems {
                eprintln!("{dir}/{}:{}: {}", p.file, p.line, p.msg);
            }
            eprintln!("doc-check: {} problems", problems.len());
            ExitCode::from(1)
        }
    }
}

/// `path:line:column: severity code: message`, then one line per note. Lines and columns count
/// from 1; a column counts characters.
fn render(path: &str, src: &str, d: &Diag) -> String {
    let mut out = format!(
        "{}: {} {}: {}",
        position(path, src, d.span()),
        d.severity().as_str(),
        d.code(),
        d.msg()
    );
    for note in d.notes() {
        match note.span {
            Some(span) => out.push_str(&format!(
                "\n  note: {}: {}",
                position(path, src, span),
                note.msg
            )),
            None => out.push_str(&format!("\n  note: {}", note.msg)),
        }
    }
    out
}

fn position(path: &str, src: &str, span: Span) -> String {
    let start = span.start().min(src.len());
    let before = &src[..start];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rfind('\n')
        .map_or(before, |i| &before[i + 1..])
        .chars()
        .count()
        + 1;
    format!("{path}:{line}:{column}")
}
