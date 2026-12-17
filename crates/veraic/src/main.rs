//! veraic: command-line front end of VERAI 5.1 (Annex H.1).
//!
//! Commands so far (stage 0):
//!
//! - `veraic parse FILE`: lexes and parses FILE as a program (A.1 to A.6). Prints nothing when it
//!   parses.
//! - `veraic fmt FILE`: writes FILE formatted to standard output, with every comment kept between
//!   the same two tokens (the printer of verai-syntax). The file itself is not changed.
//! - `veraic doc-check [SPEC_DIR]`: checks that the tables the crates mirror equal the specification
//!   (Appendix A and F.5 at stage 0) and that every reference in it resolves (D23, RV-16). SPEC_DIR
//!   is docs/spec/verai-5.1 by default. Each problem is printed as `FILE:LINE: message`.
//!
//! Diagnostics go to standard error, one per line, as `FILE:LINE:COLUMN: error E-103: message`,
//! with their notes on the lines that follow. The exit status is the one of the grammar
//! recognisers (tools/grammar_check.py): 0 when the command succeeds, 1 when the program has an
//! error (for `doc-check`, when the specification and the code disagree), 2 when the command is used
//! wrongly (unknown command, wrong number of arguments, a file that cannot be read as UTF-8 text, or
//! a command of a later stage).

mod doc_check;

use std::path::Path;
use std::process::ExitCode;
use verai_syntax::{Diag, FileId, Span, format_source, parse_source};

const USAGE: &str =
    "usage: veraic parse FILE\n       veraic fmt FILE\n       veraic doc-check [SPEC_DIR]";

/// The commands of H.1 that later stages implement.
const LATER: [&str; 4] = ["check", "run", "vc", "tclp-serve"];

/// Where `doc-check` reads the specification when no directory is given.
const SPEC_DIR: &str = "docs/spec/verai-5.1";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run(&args)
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

fn doc_check(dir: &str) -> ExitCode {
    match doc_check::check(Path::new(dir)) {
        Err(e) => misuse(&e),
        Ok(problems) if problems.is_empty() => {
            println!(
                "doc-check: the mirrors of Appendix A and F.5 equal {dir}, and every reference in \
                 it resolves"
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
