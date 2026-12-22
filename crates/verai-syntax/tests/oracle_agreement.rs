//! The parser and the recogniser written from the specification
//! (docs/spec/verai-5.1/tools/grammar_check.py) give the same verdict on the same texts: every text
//! that the recogniser checks (the blocks of Appendix E, all of them as one program, P.1 and its
//! variants), every text obtained from one of those by deleting a single token, and texts aimed at
//! the places where the two could differ; and the corpus of stage 0 (testsuite/corpus,
//! testsuite/examples and the prelude: I.2, criterion 3), each file and every deletion of one token
//! from it. The verdict is: accepted, a syntax error, or E-107 at a
//! given token (A.6, "Nesting limit"); the two must agree on which, and on the token. Every text is
//! checked at the limit of A.6 and at small limits, where the texts of the specification are deep
//! enough for the depth to compete with syntax errors.
//!
//! The recogniser is run with the Python interpreter named by `VERAI_PYTHON`, or else `python3` or
//! `python`. Without one, the test reports that it was skipped, unless `VERAI_REQUIRE_ORACLE` is
//! set, as it is in CI, in which case it fails.

mod common;

use common::{
    Case, Kind, corpus_files, deletions, repo_dir, spec_cases, spec_cases_and_deletions, spec_dir,
};
use std::io::Write;
use std::process::{Command, Stdio};
use verai_syntax::{Code, FileId, MAX_NESTING, lex, parse_fragment, parse_source};

/// The small limits at which every text is also checked.
const SMALL_LIMITS: [usize; 5] = [1, 2, 3, 4, 6];

/// What one side said about a text.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
    Accepted,
    Syntax(String),
    /// E-107 at the token with this index (comments are not tokens).
    TooDeep(usize),
}

impl Verdict {
    fn class(&self) -> Verdict {
        match self {
            Verdict::Syntax(_) => Verdict::Syntax(String::new()),
            v => v.clone(),
        }
    }
}

/// Texts at the places where the recogniser once read more than A.1 to A.6 allow, and their
/// neighbours: `_` is the wildcard and not an identifier (A.1), a multishot row parameter needs
/// `row` (A.2), and the multiplicity of a continuation is `1` or `w` (A.3). Then texts where the
/// depth and a syntax error compete, or where a token commits to a production.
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
        // The depth against a syntax error, in both orders.
        "def f() : Int = (((x)))",
        "def f() : Int = (((x",
        "def f() : Int = ((( )",
        "def f() : Int = ((((",
        "def f() : Int = (( + x))",
        "def f() : Int = ((((x)))) +",
        "def f() : Int = Cons(1, Cons(1, Cons(",
        "def f() : Int = Cons(1, Cons(1, Cons)",
        "def f() : Int = Cons(1, Cons(1, Cons()))",
        "def f() : Int = let a = 1 in let b = 2 in let c = 3 in",
        "def f() : Int = let a = 1 in let b = 2 in let c = 3 in d",
        "def f() : Int = a + b + c + d",
        "def f() : Int = a + b + c +",
        "def f() : Int = a + b + + c",
        "def f() : Int = a * b + c * d - e",
        "def f() : Int = f(x)(y)[Int](z).w",
        "def f() : Int = - ! - x",
        "def f() : Int = do E.a do E.b do E.c ()",
        // The suffixes after an identifier are inside the argument of `do`; the others enclose it.
        "def f() : Int = do E.a f(4)",
        "def f() : Int = do E.a x.a",
        "def f() : Int = do E.a (r).body",
        "def f() : Int = do E.a do E.b f(x)(y)[Int].z",
        "def f() : Int = do E.a do E.b (f)(x)(y)[Int].z",
        "def f() : Int = do E.a f(",
        "def f() : Int = do E.a x.",
        "def f() : Int = do E.a Some(1)(2)",
        "def f() : Int = x; y; z; w",
        "def f() : Int = if a then b else if c then d else if e then f else g",
        "def f() : Int = fn(x: Int) => fn(y: Int) => fn(z: Int) => x",
        "def f() : Int = match match x with | _ => 1 end with | Some(Some(_)) => 1 end",
        "def f() : Int = { a = { b = { c = 1 } } }",
        "def f() : Int = handle handle x with h with h",
        "def f() : Int = resume k(resume k(resume k(1)))",
        "def f() : Int = put(new(get(x)), unfold g(h(i(1))))",
        "def f(x: List (List (Int))) : Int = 1",
        "def f(x: List (List (Int) : Int = 1",
        "def f(x: Ref Ref Int) : Int = 1",
        "def f(x: Ref (Ref (Ref Int))) : Int = 1",
        "def f(x: Hnd(E, Hnd(E, Int, Int, <>), Int, <>)) : Int = 1",
        "def f(x: (Int) -> (Int) -> (Int) -> Int) : Int = 1",
        "def f(x: (y: Int, z: (Int, (Int, Int))) -> Int) : Int = 1",
        "def f(x: (y: Int)) : Int = 1",
        "def f(x: {r: {s: {t: Int | t > 0} | true} | r = r}) : Int = 1",
        "def f(x: {a: Int, b: {c: Int, d: (Int, Int)}}) : Int = 1",
        // A `-` after a type commits to the unary arrow, a `.` after an expression to a field.
        "def f(x: Int - 1 -> Int) : Int = 1",
        "def f(x: Int - x) : Int = 1",
        "def f(x: List Int -w-> (Int) -> Int) : Int = 1",
        "def f() : Int = x.1",
        "def f() : Int = x.y.z.w",
        // Predicates and terms: the cover of `(`, the comparison, `==>`, `forall`, `if`.
        "def f(x: {v: Int | (v > 0)}) : Int = 1",
        "def f(x: {v: Int | ((v)) > 0}) : Int = 1",
        "def f(x: {v: Int | (v, v) = (v, v)}) : Int = 1",
        "def f(x: {v: Int | (v > 0) && ((v < 1) || !(v = 2))}) : Int = 1",
        "def f(x: {v: Int | a ==> b ==> c ==> d}) : Int = 1",
        "def f(x: {v: Int | forall i in [0, 3). forall j in [0, 3). i = j}) : Int = 1",
        "def f(x: {v: Int | if v > 0 then if v > 1 then 1 else 2 else 3 = v}) : Int = 1",
        "def f(x: {v: Int | g(h(-(-v)) * 2 + 1, C(D(1))) > ()}) : Int = 1",
        "def f(x: {v: Int | (v > 0}) : Int = 1",
        "def f(x: {v: Int | ((v + 1) * 2, v) = w}) : Int = 1",
        "def f(x: {v: Int | v + 1 +}) : Int = 1",
        "total def f(n: Int) : Int decreases ((n - 1) * 2) = n",
        "def f() : Int = match x with | Cons(Cons(Cons(a, b), c), d) => 1 | ((a, b), c) => 2 end",
        "def f() : Int = match x with | Cons(Cons(Cons( => 1 end",
        "def f() : Int = (a, (b, (c, (d, e))))",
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

/// Texts at the limit of A.6 and one level beyond it, and texts in which the level beyond is
/// followed by a syntax error or preceded by one.
fn at_the_limit() -> Vec<Case> {
    let n = MAX_NESTING;
    let program = |name: &str, src: String| Case {
        name: format!("{name} at the limit {n}"),
        kind: Kind::Program,
        src,
    };
    let mut out = Vec::new();
    for d in [n - 1, n, n + 1] {
        out.push(program(
            &format!("{d} parentheses"),
            format!("def f() : Int = {}x{}", "(".repeat(d), ")".repeat(d)),
        ));
        out.push(program(
            &format!("{d} lets"),
            format!("def f() : Int = {}x", "let a = 1 in ".repeat(d)),
        ));
        out.push(program(
            &format!("{d} additions"),
            format!("def f() : Int = x{}", " + 1".repeat(d)),
        ));
        out.push(program(
            &format!("{d} constructors"),
            format!(
                "def f() : Int = {}Nil{}",
                "Cons(1, ".repeat(d),
                ")".repeat(d)
            ),
        ));
        out.push(program(
            &format!("{d} predicate parentheses"),
            format!(
                "def f(x: {{v: Int | {}v > 0{}}}) : Int = 1",
                "(".repeat(d),
                ")".repeat(d)
            ),
        ));
        out.push(program(
            &format!("{d} type parentheses"),
            format!("def f(x: {}Int{}) : Int = 1", "(".repeat(d), ")".repeat(d)),
        ));
        out.push(program(
            &format!("{d} patterns"),
            format!(
                "def f() : Int = match x with | {}a{} => 1 end",
                "Some(".repeat(d),
                ")".repeat(d)
            ),
        ));
    }
    out.push(program(
        "too deep, then a syntax error",
        format!("def f() : Int = {}x + + ", "(".repeat(n + 5)),
    ));
    out.push(program(
        "a syntax error, then too deep",
        format!("def f() : Int = (+ {}x", "(".repeat(n + 5)),
    ));
    out
}

const DRIVER: &str = r#"
import sys
sys.path.insert(0, sys.argv[1])
import grammar_check as g
out = []
for line in sys.stdin.buffer.read().decode("utf-8").splitlines():
    kind, limit, hx = line.split("\t")
    src = bytes.fromhex(hx).decode("utf-8")
    try:
        (g.parse_program if kind == "decl" else g.parse_expr)(src, int(limit))
        out.append("1")
    except g.DepthError as e:
        out.append("D " + str(e.index))
    except SyntaxError as e:
        out.append("0 " + str(e).replace("\n", " "))
    except Exception as e:
        out.append("X " + repr(e).replace("\n", " "))
sys.stdout.buffer.write(("\n".join(out) + "\n").encode("utf-8"))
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

/// The recogniser's verdicts on `cases`, each at its limit, in order.
fn recogniser(py: &str, cases: &[(Case, usize)]) -> Vec<Verdict> {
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
        .map(|(c, limit)| format!("{}\t{limit}\t{}\n", c.kind.recogniser_name(), hex(&c.src)))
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
    let verdicts: Vec<Verdict> = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .map(|l| match l {
            "1" => Verdict::Accepted,
            _ if l.starts_with("0 ") => Verdict::Syntax(l[2..].to_string()),
            _ if l.starts_with("D ") => Verdict::TooDeep(l[2..].parse().expect("a token index")),
            _ => panic!("the recogniser crashed: {l}"),
        })
        .collect();
    assert_eq!(verdicts.len(), cases.len(), "one verdict per case");
    verdicts
}

/// The parser's verdict on `case` at `limit`.
fn parser(case: &Case, limit: usize) -> Verdict {
    let r = if limit == MAX_NESTING {
        match case.kind {
            Kind::Program => parse_source(FileId(0), &case.src).map(|_| ()),
            Kind::Expr => parse_fragment(FileId(0), &case.src, |p| p.parse_expr()).map(|_| ()),
        }
        .map_err(|d| d.into_iter().next().expect("a diagnostic"))
    } else {
        common::parse_limited(case, limit)
    };
    match r {
        Ok(()) => Verdict::Accepted,
        Err(d) if d.code() == Code::E107 => {
            let lexed = lex(FileId(0), &case.src);
            let index = lexed
                .tokens
                .iter()
                .position(|t| t.span == d.span())
                .unwrap_or_else(|| panic!("{}: E-107 not at a token: {d}", case.name));
            Verdict::TooDeep(index)
        }
        Err(d) => Verdict::Syntax(d.to_string()),
    }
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

    let mut texts = spec_cases_and_deletions();
    texts.extend(targeted());
    let mut cases: Vec<(Case, usize)> = Vec::new();
    for limit in std::iter::once(MAX_NESTING).chain(SMALL_LIMITS) {
        cases.extend(texts.iter().map(|c| (c.clone(), limit)));
    }
    cases.extend(at_the_limit().into_iter().map(|c| (c, MAX_NESTING)));
    for f in corpus_files() {
        let case = Case {
            name: f.path.clone(),
            kind: Kind::Program,
            src: f.src.clone(),
        };
        // A variant is a near copy of its example: its deletions repeat the example's.
        if !f.variant {
            cases.extend(deletions(&case).into_iter().map(|c| (c, MAX_NESTING)));
        }
        cases.push((case, MAX_NESTING));
    }
    let oracle = recogniser(&py, &cases);

    let mut disagreements = Vec::new();
    let mut counts = [0usize; 3];
    for ((case, limit), theirs) in cases.iter().zip(&oracle) {
        let ours = parser(case, *limit);
        if ours.class() != theirs.class() {
            disagreements.push(format!(
                "{} (limit {limit})\n  parser:     {:?}\n  recogniser: {:?}\n  text: {:?}",
                case.name, ours, theirs, case.src
            ));
            continue;
        }
        counts[match ours {
            Verdict::Accepted => 0,
            Verdict::Syntax(_) => 1,
            Verdict::TooDeep(_) => 2,
        }] += 1;
    }
    for case in spec_cases() {
        assert_eq!(
            parser(&case, MAX_NESTING),
            Verdict::Accepted,
            "{} does not parse",
            case.name
        );
    }
    for f in corpus_files() {
        let case = Case {
            name: f.path.clone(),
            kind: Kind::Program,
            src: f.src.clone(),
        };
        assert_eq!(parser(&case, MAX_NESTING), Verdict::Accepted, "{}", f.path);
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
        "agreement on {} texts: {} accepted, {} syntax errors, {} E-107 at the same token",
        cases.len(),
        counts[0],
        counts[1],
        counts[2]
    );
    assert!(
        counts[1] > 1000,
        "the deletions should give many syntax errors"
    );
    assert!(counts[2] > 1000, "the small limits should give many E-107");
}

#[test]
fn the_recogniser_accepts_every_corpus_file_given_on_its_command_line() {
    // The recogniser takes files as arguments and exits 1 if one fails (#16); the corpus is checked
    // through that interface too.
    let Some(py) = python() else {
        assert!(
            std::env::var_os("VERAI_REQUIRE_ORACLE").is_none(),
            "no Python 3 interpreter"
        );
        eprintln!("SKIPPED: no Python 3 interpreter");
        return;
    };
    let root = repo_dir();
    let out = Command::new(&py)
        .arg("-I")
        .arg(spec_dir().join("tools/grammar_check.py"))
        .arg(spec_dir())
        .args(corpus_files().iter().map(|f| root.join(&f.path)))
        .output()
        .expect("cannot start the Python interpreter");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the recogniser rejects a corpus file:
{stdout}"
    );
    assert_eq!(
        stdout.lines().filter(|l| l.starts_with("parses: ")).count(),
        corpus_files().len()
    );
}
