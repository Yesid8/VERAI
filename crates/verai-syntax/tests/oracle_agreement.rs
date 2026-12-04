//! The parser and the recogniser written from the specification
//! (docs/spec/verai-5.1/tools/grammar_check.py) give the same verdict on the same texts: every text
//! that the recogniser checks (the blocks of Appendix E, all of them as one program, P.1 and its
//! variants), and every text obtained from one of those by deleting a single token. On the texts
//! themselves both must accept; on the deletions, what one accepts the other must accept, and
//! what one rejects the other must reject.
//!
//! The recogniser is run with the Python interpreter named by `VERAI_PYTHON`, or else `python3` or
//! `python`. Without one, the test reports that it was skipped, unless `VERAI_REQUIRE_ORACLE` is
//! set, as it is in CI, in which case it fails.

mod common;

use common::{Case, Kind, spec_cases, spec_dir};
use std::io::Write;
use std::process::{Command, Stdio};
use verai_syntax::{FileId, TokenKind, lex, parse_fragment, parse_source};

/// Reads one case per line, `kind<TAB>hex of the UTF-8 text`, and prints one verdict per line:
/// `1`, `0 <message>` for a SyntaxError, or `X <exception>` if the recogniser itself failed.
/// Texts at the places where the recogniser once read more than A.1 to A.6 allow, and their
/// neighbours: `_` is the wildcard and not an identifier (A.1), a multishot row parameter needs
/// `row` (A.2), and the multiplicity of a continuation is `1` or `w` (A.3).
fn targeted() -> Vec<Case> {
    let program = [
        "def f(_: Unit) : Int = 1",
        "def f() : Int = _",
        "def f(x: List _) : Int = 1",
        "type T _ = A",
        "def f[_](x: Int) : Int = x",
        "def f() : Int = let _ = 1 in 2",
        "def f() : Int = let _:0 = g() in 2",
        "def f() : Int = match x with | _ => 1 | Cons(_, _) => 2 end",
        "def f() : Int = handler E { | return(_) => 1 }",
        "def f[multishot r](x: Int) : Int = x",
        "def f[multishot row r](x: Int) : Int = x",
        "def f[row multishot r](x: Int) : Int = x",
        "def f(k: Cont[0](Int, Int, <>)) : Int = 1",
        "def f(k: Cont[1](Int, Int, <>)) : Int = 1",
        "def f(k: Cont[w](Int, Int, <>)) : Int = 1",
        "def f(k: Cont[2](Int, Int, <>)) : Int = 1",
    ];
    program
        .iter()
        .enumerate()
        .map(|(n, src)| Case {
            name: format!("targeted text {n}"),
            kind: Kind::Program,
            src: src.to_string(),
        })
        .collect()
}

const DRIVER: &str = r#"
import sys
sys.path.insert(0, sys.argv[1])
import grammar_check as g
out = []
for line in sys.stdin.buffer.read().decode("utf-8").splitlines():
    kind, hx = line.split("\t")
    src = bytes.fromhex(hx).decode("utf-8")
    try:
        (g.parse_program if kind == "decl" else g.parse_expr)(src)
        out.append("1")
    except SyntaxError as e:
        out.append("0 " + str(e).replace("\n", " "))
    except Exception as e:
        out.append("X " + repr(e).replace("\n", " "))
sys.stdout.write("\n".join(out) + "\n")
"#;

fn python() -> Option<String> {
    let candidates: Vec<String> = match std::env::var("VERAI_PYTHON") {
        Ok(p) if !p.is_empty() => vec![p],
        _ => vec!["python3".into(), "python".into()],
    };
    candidates.into_iter().find(|c| {
        Command::new(c)
            .args(["-I", "-c", "import sys; assert sys.version_info >= (3, 8)"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The recogniser's verdicts on `cases`, in order.
fn recogniser(py: &str, cases: &[Case]) -> Vec<Result<(), String>> {
    let tools = spec_dir().join("tools");
    let mut child = Command::new(py)
        .arg("-I")
        .arg("-c")
        .arg(DRIVER)
        .arg(&tools)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot start the Python interpreter");
    let input: String = cases
        .iter()
        .map(|c| format!("{}\t{}\n", c.kind.recogniser_name(), hex(&c.src)))
        .collect();
    let mut stdin = child.stdin.take().expect("stdin");
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child
        .wait_with_output()
        .expect("the recogniser did not finish");
    writer
        .join()
        .expect("writer thread")
        .expect("cannot write to the recogniser");
    assert!(
        out.status.success(),
        "the recogniser driver failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).expect("the recogniser's output is UTF-8");
    let verdicts: Vec<Result<(), String>> = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .map(|l| match l {
            "1" => Ok(()),
            _ if l.starts_with("0 ") => Err(l[2..].to_string()),
            _ => panic!("the recogniser crashed: {l}"),
        })
        .collect();
    assert_eq!(verdicts.len(), cases.len(), "one verdict per case");
    verdicts
}

/// The parser's verdict on one case: `Err` holds the first diagnostic.
fn parser(case: &Case) -> Result<(), String> {
    let r = match case.kind {
        Kind::Program => parse_source(FileId(0), &case.src).map(|_| ()),
        Kind::Expr => parse_fragment(FileId(0), &case.src, |p| p.parse_expr()).map(|_| ()),
    };
    r.map_err(|d| d.first().map(|d| d.to_string()).unwrap_or_default())
}

/// Every text obtained from `case` by deleting one token. The token is replaced by a space, so
/// that its neighbours cannot fuse into a different token.
fn deletions(case: &Case) -> Vec<Case> {
    let lexed = lex(FileId(0), &case.src);
    assert!(lexed.diags.is_empty(), "{} does not lex", case.name);
    lexed
        .tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| !matches!(t.kind, TokenKind::Eof))
        .map(|(i, t)| {
            let (a, b) = (t.span.start(), t.span.end());
            Case {
                name: format!("{} without token {i} ({})", case.name, t.kind),
                kind: case.kind,
                src: format!("{} {}", &case.src[..a], &case.src[b..]),
            }
        })
        .collect()
}

#[test]
fn the_parser_and_the_recogniser_agree() {
    let Some(py) = python() else {
        assert!(
            std::env::var_os("VERAI_REQUIRE_ORACLE").is_none(),
            "VERAI_REQUIRE_ORACLE is set but no Python 3 interpreter was found \
             (set VERAI_PYTHON to one)"
        );
        eprintln!("SKIPPED: no Python 3 interpreter; set VERAI_PYTHON to run the recogniser");
        return;
    };

    let originals = spec_cases();
    let mut cases = originals.clone();
    for case in &originals {
        // The deletions of the concatenation repeat those of its blocks.
        if !case.name.contains("as one program") {
            cases.extend(deletions(case));
        }
    }
    cases.extend(targeted());
    let oracle = recogniser(&py, &cases);

    let mut disagreements = Vec::new();
    let (mut accepted, mut rejected) = (0, 0);
    for (case, theirs) in cases.iter().zip(&oracle) {
        let ours = parser(case);
        match (&ours, theirs) {
            (Ok(()), Ok(())) => accepted += 1,
            (Err(_), Err(_)) => rejected += 1,
            _ => disagreements.push(format!(
                "{}\n  parser:     {:?}\n  recogniser: {:?}\n  text: {:?}",
                case.name, ours, theirs, case.src
            )),
        }
    }
    for case in &originals {
        assert!(parser(case).is_ok(), "{} does not parse", case.name);
    }
    assert!(
        disagreements.is_empty(),
        "{} of {} texts get different verdicts:\n\n{}",
        disagreements.len(),
        cases.len(),
        disagreements
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    eprintln!(
        "agreement on {} texts: {accepted} accepted by both, {rejected} rejected by both",
        cases.len()
    );
    assert!(
        rejected > 1000,
        "the deletions should give many rejected texts"
    );
}
