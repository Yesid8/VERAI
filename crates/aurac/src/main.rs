//! aurac: the command line of AURA 3.3 (Annex H.1).
//!
//! - `aurac check FILE... [--profile s|e]`: checks the program that the files make together. The
//!   profile is `s` unless another is written; Stage E does not exist yet.
//! - `aurac fmt FILE`: writes FILE formatted to standard output. Comments are not kept yet, and a
//!   line on standard error gives how many were left out.
//! - `aurac doc-check [SPEC_DIR]`: checks that the code and the specification agree. SPEC_DIR is
//!   docs/spec/aura-3.3 by default.
//!
//! Diagnostics go to standard error, as `FILE:LINE:COLUMN: error UI-603: message` with their notes on
//! the lines that follow. The exit status is 0 when the program is accepted or the command succeeds, 1
//! when the program is rejected or the specification and the code disagree, 2 when the command is used
//! wrongly or needs what does not exist yet.

use aurac::{Source, check, doc_check, render};
use std::path::Path;
use std::process::ExitCode;
use verai_syntax::FileId;

const USAGE: &str = "usage: aurac check FILE... [--profile s|e]
       aurac fmt FILE
       aurac doc-check [SPEC_DIR]";

/// The commands of H.1 that later milestones bring.
const LATER: [&str; 6] = [
    "build",
    "stories",
    "tests",
    "report",
    "mutate",
    "tclp-serve",
];

/// Where `doc-check` reads the specification when no directory is given.
const SPEC_DIR: &str = "docs/spec/aura-3.3";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A tree of the depth that A.6 accepts needs a large stack to be dropped too.
    verai_syntax::parser::on_deep_stack(|| run(&args))
}

fn misuse(msg: &str) -> ExitCode {
    eprintln!("aurac: {msg}\n{USAGE}");
    ExitCode::from(2)
}

fn run(args: &[String]) -> ExitCode {
    let Some((command, rest)) = args.split_first() else {
        return misuse("no command given");
    };
    match command.as_str() {
        "--help" | "-h" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "check" => check_files(rest),
        "fmt" => match rest {
            [path] => fmt(path),
            _ => misuse("`fmt` takes one file"),
        },
        "doc-check" => match rest {
            [] => docs(SPEC_DIR),
            [dir] => docs(dir),
            _ => misuse("`doc-check` takes one directory"),
        },
        c if LATER.contains(&c) => misuse(&format!(
            "`{c}` comes with a later milestone of AURA (Annex I)"
        )),
        c => misuse(&format!("unknown command `{c}`")),
    }
}

fn read(path: &str) -> Result<Source, ExitCode> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Source {
            path: path.to_string(),
            text,
        }),
        Err(e) => Err(misuse(&format!("cannot read {path}: {e}"))),
    }
}

fn check_files(args: &[String]) -> ExitCode {
    let mut files = Vec::new();
    let mut profile = "s";
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--profile" {
            match args.next().map(String::as_str) {
                Some(p @ ("s" | "e")) => profile = p,
                _ => return misuse("`--profile` takes `s` or `e`"),
            }
        } else if a.starts_with('-') {
            return misuse(&format!("unknown option `{a}`"));
        } else {
            match read(a) {
                Ok(f) => files.push(f),
                Err(status) => return status,
            }
        }
    }
    if files.is_empty() {
        return misuse("`check` needs a file");
    }
    if profile == "e" {
        eprintln!("aurac: Stage E does not exist yet: nothing was checked");
        return ExitCode::from(2);
    }
    let diags = check(&files);
    for d in &diags {
        eprintln!("{}", render(&files, d));
    }
    let errors = diags.iter().filter(|d| d.is_error()).count();
    if errors > 0 {
        eprintln!("aurac: rejected, with {errors} error{}", plural(errors));
        return ExitCode::from(1);
    }
    println!(
        "aurac: no error in what is checked so far. Not checked yet: {}",
        aurac::NOT_YET
    );
    ExitCode::SUCCESS
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn fmt(path: &str) -> ExitCode {
    let file = match read(path) {
        Ok(f) => f,
        Err(status) => return status,
    };
    match aura_syntax::parse(FileId(0), &file.text) {
        Ok(p) => {
            print!("{}", aura_syntax::print(&p));
            let lost = comments(&file.text);
            if lost > 0 {
                let s = plural(lost);
                eprintln!("aurac: `fmt` does not keep comments yet: {lost} comment{s} left out");
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            let files = [file];
            diags
                .iter()
                .for_each(|d| eprintln!("{}", render(&files, d)));
            ExitCode::from(1)
        }
    }
}

/// The number of comments of a text that parses: `--` in it, outside of the tokens.
fn comments(text: &str) -> usize {
    let mut from = 0;
    let mut n = 0;
    for t in aura_syntax::lexer::lex(FileId(0), text).unwrap_or_default() {
        let gap = text.get(from..t.span.start()).unwrap_or_default();
        n += gap.lines().filter(|l| l.contains("--")).count();
        from = t.span.end();
    }
    n
}

fn docs(dir: &str) -> ExitCode {
    match doc_check::check(Path::new(dir)) {
        Err(e) => misuse(&e),
        Ok(problems) if problems.is_empty() => {
            println!("doc-check: {}", doc_check::CHECKED);
            ExitCode::SUCCESS
        }
        Ok(problems) => {
            for p in &problems {
                eprintln!("{}:{}: {}", p.file, p.line, p.msg);
            }
            eprintln!("doc-check: {} problems", problems.len());
            ExitCode::from(1)
        }
    }
}
