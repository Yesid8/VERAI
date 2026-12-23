//! The parser and the recogniser written from the specification
//! (docs/spec/aura-3.3/tools/grammar_check.py) accept the same texts (exit criterion of S-M0): the
//! blocks of Appendix E, the pilot, every `.aura` file of the test suite, texts at the places where the
//! two could differ, and every text got from an example or a pilot component by deleting one token.
//!
//! The recogniser is run with the Python interpreter named by `VERAI_PYTHON`, or else `python3` or
//! `python`. Without one the test says that it was skipped, unless `VERAI_REQUIRE_ORACLE` is set, as it
//! is in CI, in which case it fails.

mod common;

use aura_syntax::parse;
use common::{Text, appendix_e, deletions, files, repo_dir};
use std::io::Write;
use std::process::{Command, Stdio};
use verai_syntax::FileId;

const DRIVER: &str = r#"
import sys
sys.path.insert(0, sys.argv[1])
import grammar_check as g
g.V.deep_enough()
out = []
for line in sys.stdin.buffer.read().decode("utf-8").splitlines():
    try:
        g.parse_program(bytes.fromhex(line).decode("utf-8"))
        out.append("1")
    except SyntaxError as e:
        out.append("0 " + str(e).replace("\n", " "))
    except g.V.DepthError as e:
        out.append("0 " + str(e))
    except Exception as e:
        out.append("X " + repr(e).replace("\n", " "))
sys.stdout.buffer.write(("\n".join(out) + "\n").encode("utf-8"))
"#;

/// Texts where a word is a name in one place and a keyword in another, where a write or a state test
/// may not stand, and where a list ends. The body of a definition, an attribute, a rule and so on are
/// put in a program by [`targeted`].
const EXPRESSIONS: &[&str] = &[
    "a := 1; b := 2",
    "a := b := 1; c := 2",
    "a := match x with | 0 => 1 | _ => 2 end; b := 2",
    "a := match x with | 0 => 1 end + 1",
    "a := match x with | 0 => b := 1; 2 end",
    "a := if c then 1 else 2; b := 3",
    "a := (if c then 1 else 2); b := 3",
    "a := fn(u: Unit) => b := u; c",
    "a := 1;",
    "a := ",
    "a := m is Done || read b = 2",
    "1 + a := 2",
    "(1 + (a := 2))",
    "f(a := 2, b := 3)",
    "f(a := 2; 3)",
    "a := 1 = b := 2",
    "a && b := 2",
    "{ x = a := 1, y = b := 2 }",
    "(a := 1, b := 2)",
    "let x = a := 1 in x",
    "do Dom.focus a := 1",
    "do Dom.focus (@n)",
    "do Dom.focus @n",
    "do Dom.focus m is S",
    "a.b := 1",
    "read a := 1",
    "!a := 1",
    "m is S",
    "m is _",
    "m is (S, (_, T))",
    "m is (S)",
    "m is x",
    "m is S(1)",
    "m is S.x",
    "m is S && n is T || o is U",
    "!m is S",
    "!(m is S)",
    "m is S = true",
    "true = m is S",
    "(m is S) = true",
    "m is S + 1",
    "m.x is S",
    "read m is S",
    "f(m is S)",
    "if m is S then 1 else 2",
    "match m is S with | true => 1 | false => 2 end",
    "a < m is S",
    "read a.b.c",
    "read a b",
    "read (a)",
    "read type",
    "send m.E",
    "send m.E(1)",
    "send m.E(1, 2)",
    "send m.E()",
    "send m.e",
    "send m E",
    "send m.E; send m.F",
    "send m.E + 1",
    "emit T.\"e\" { a = 1, b = c := 2 }",
    "emit T.\"e\" { a = 1, }",
    "emit T.\"e\" { }",
    "emit T.\"e\" { , }",
    "emit T.e { }",
    "it",
    "it.x + it",
    "it := 1",
    "@n",
    "@N",
    "@ n",
    "f[Int; <sig.read, Dom, clock | e>](1)",
    "f[Int, List Str](1)",
    "fn(u: Unit) : Unit ! <fsm.send> => ()",
    "fn(u: Unit) : Unit ! <type.w> => ()",
    "fn(u: Unit) : Unit ! <Sig.read> => ()",
    "fn(u: Unit) : Unit ! <a.b.c> => ()",
    "fn(u: Unit) : Unit ! <a,> => ()",
    "fn(u: Unit) : Unit ! <> => ()",
    "fn(u: Unit) : Unit ! e => ()",
    "fn(u: Unit) : Unit ! sig.read => ()",
    "a <b.c",
    "44px",
    "180 ms",
    "x ? y",
    "?hole",
    "#1a1a1a",
    "do Clock.now () > 0",
    "set = 1",
    "a; set",
    "from + value + on + enter",
    "_",
    "x is",
    "key",
];

const NODES: &[&str] = &[
    "<slot/>",
    "<slot />",
    "<slot></slot>",
    "<slot @n/>",
    "<p></p>",
    "<p/>",
    "<p></q>",
    "<p>",
    "<p></P>",
    "<P x=\"1\" signal a = b signal=\"c\" signal={d}/>",
    "<P signal a={b}/>",
    "<p signal a = \"b\"/>",
    "<p @n @m/>",
    "<p @type/>",
    "<p type=\"a\" for={@n} aria-label={x} data-w-is=\"b\" row=\"c\"/>",
    "<p is=\"a\"/>",
    "<p a is=\"b\"/>",
    "<p a - b=\"c\"/>",
    "<p a-=\"c\"/>",
    "<p a/>",
    "<p A=\"b\"/>",
    "<p Int=\"b\"/>",
    "<p a=b/>",
    "<p a={}/>",
    "<p a={b := 1; c}/>",
    "<type/>",
    "<p>\"a\" {b} <q/> {c}</p>",
    "<p>a</p>",
    "<p>{ x = 1 }</p>",
    "<p>{{ x = 1 }}</p>",
    "<p>if a { \"b\" }</p>",
    "<p>if a { \"b\" } else { }</p>",
    "<p>if a { } else if b { }</p>",
    "<p>if m is S { \"b\" } if n { }</p>",
    "<p>if a := 1 { }</p>",
    "<p>match a { | 0 => { \"b\" } | _ => { } }</p>",
    "<p>match a { }</p>",
    "<p>match a { | 0 => \"b\" }</p>",
    "<p>for a in b key c { <q/> }</p>",
    "<p>for a in b { <q/> }</p>",
    "<p>for a in b key m is S { <q/> }</p>",
    "<p>for _ in b key c { }</p>",
    "<p>\"a\" -- a comment\n</p>",
    "<p>}</p>",
];

const BLOCKS: &[&str] = &[
    "a11y { }",
    "a11y { requires heading >= 1 requires heading > 1 }",
    "a11y { requires surface in { type } }",
    "a11y { requires context in { row, group in row, form, w } }",
    "a11y { requires context in { group in } }",
    "a11y { provides roots { } provides headings { } provides headings { 1 } passthrough }",
    "a11y { provides passthrough }",
    "a11y { slot { } }",
    "a11y { slot { context: inherit context: inherit in tree within: other } }",
    "a11y { slot { surface: { } } }",
    "a11y { slot { needs: item hidden within: presentational root } }",
    "a11y { slot { needs: focus } }",
    "style { }",
    "style { @a { } @b { on hover { } } extern style @c \"d\" }",
    "style { @a { size: b } }",
    "style { @a { size: b c d: e } }",
    "style { @a { ink: type } }",
    "style { @a { on focus { ink: b } on compact { layout: row } } }",
    "style { @a { on disabled { on hover { } } } }",
    "style { @a { layer: overlay layer: over } }",
    "style { @a { surface: b, ink: c } }",
    "style { } a11y { }",
    "degradation { }",
    "degradation { on refinement_failure(a) => fallback value 1 fail_open }",
    "degradation { on refinement_failure(a) => fallback value 1 }",
    "degradation { on refinement_failure(a) => fallback render <p/> fail_closed }",
    "degradation { on refinement_failure(a) => fallback <p/> fail_closed }",
    "signal a : Int = 1 derive b : Int = read a machine c : D on c enter _ => ()",
    "on c enter S => a := 1; b := 2 on c enter (S, _) => ()",
    "on c enter x => ()",
    "mount => () unmount (x) => ()",
    "mount => ()",
    "mount => 1 unmount (_) => ()",
    "style { } signal a : Int = 1",
];

const DECLARATIONS: &[&str] = &[
    "theme T { }",
    "theme T { a: #1a1a1a b: 4px c: text(16px, bold) d: text(16px, italic) }",
    "theme T { a: #1a1a1a80 }",
    "theme T { a: #1a1a1a8 }",
    "theme T { a: #1a1a1 }",
    "theme T { a: #1a1a1a_ }",
    "theme T { a: text(16, bold) }",
    "theme T { text: 4px }",
    "theme t { }",
    "theme T { a: 4 px }",
    "theme T { a: 4ms }",
    "breakpoints { }",
    "breakpoints { a: 1px b: 2px }",
    "breakpoints { a: 1px, b: 2px }",
    "signal a : Int = 1 derive b : Int = read a signal c : (Unit -w-> Int ! <sig.read>) = f",
    "signal type : Int = 1",
    "telemetry T { }",
    "telemetry T { event \"a\" { } event \"b\" { x? : pii Str, y : Int, } }",
    "telemetry T { event \"a\" { x : Int y : Int } }",
    "fsm F = A || B sync { }",
    "fsm F = A || B sync { C, D, }",
    "fsm F = A || B",
    "fsm F = A || B || C sync { }",
    "fsm F { states { A } events { E } transitions { } }",
    "fsm F { states { } events { E } transitions { } }",
    "fsm F { states { A } events { } transitions { } }",
    "fsm F { states { A, } events { E(Int), G, } context { } clock c transitions { } }",
    "fsm F { states { A } events { E } context { x : Int = 1 } context { } transitions { } }",
    "fsm F { states { A } events { E } transitions { } invariants { } }",
    "fsm F { states { A } events { E } transitions { } invariants { A: c <= 1ms; A: c <= 2ms; } }",
    "fsm F { states { A } events { E } transitions { } invariants { A: c <= x } }",
    "fsm F { states { A } events { E } transitions { A -E-> A A -E(x)-> A when x { } } }",
    "fsm F { states { A } events { E } transitions { A -after(1ms)-> A { reset c } A -after(x)-> A } }",
    "fsm F { states { A } events { E } transitions { A -after(1ms) -> A when b = c { set x = 1 } } }",
    "fsm F { states { A } events { E } transitions { A -E(_)-> A } }",
    "extern component C from \"m\" { props { } a11y { } }",
    "extern component C from \"m\" { props { } }",
    "extern component C from \"m\" { a11y { } }",
    "extern component C { props { } a11y { } }",
    "component C { props { a? : Int tagged a11y, signal b : write Int, c : Int tagged security, } render => <p/> }",
    "component C { props { a : Int b : Int } render => <p/> }",
    "component C { props { a : Int tagged cosmetic } render => <p/> }",
    "component C { props { signal a : Int } render => <p/> }",
    "component C { props { } }",
    "component C { render => <p/> }",
    "component C { props { } render when m in S => <p/> render => <q/> }",
    "component C { props { } render when m is S => <p/> }",
    "export component C { props { } render => <p/> } export def f() : Int = 1",
    "def f(a: Int) : Int = a component C { props { } render => <p/> } type T = A",
    "def props() : Int = 1",
    "effect E { now : Unit -> Int } permission P alias A = Int",
];

const ACTIONS: &[&str] = &[
    "set x = 1; set y = 2; reset c",
    "set x = (a; 2); reset c",
    "set x = 1; 2",
    "set x = a := 1; reset c",
    "set x = a := 1; b",
    "set x = if v then 1 else 2; set y = 3",
    "set x = if v then 1 else 2; w",
    "set x = if v then 1 else 2; z; reset c",
    "set x = match v with | 0 => 1 end; reset c",
    "set x = match v with | 0 => 1; 2 | _ => let n = 1 in n; 2 end; reset c",
    "set x = match v with | 0 => 1 end; 2",
    "set x = 1;",
    "reset c; reset c",
    "reset c, reset c",
    "set x = set; reset c",
    "set x = { a = 1 }; reset c",
];

fn targeted() -> Vec<Text> {
    let put = |all: &[&str], before: &str, after: &str| -> Vec<Text> {
        all.iter()
            .map(|t| Text {
                name: format!("targeted text {t:?}"),
                src: format!("{before} {t} {after}"),
            })
            .collect()
    };
    [
        put(EXPRESSIONS, "def f() : Int =", ""),
        put(
            EXPRESSIONS,
            "component C { props { } on m enter S =>",
            "render => <p/> }",
        ),
        put(NODES, "component C { props { } render =>", "}"),
        put(BLOCKS, "component C { props { }", "render => <p/> }"),
        put(DECLARATIONS, "", ""),
        put(
            ACTIONS,
            "fsm F { states { A } events { E } transitions { A -E(v)-> A {",
            "} } }",
        ),
    ]
    .concat()
}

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

/// For each text, `None` if the recogniser accepts it, or what it says.
fn recogniser(py: &str, texts: &[Text]) -> Vec<Option<String>> {
    let mut child = Command::new(py)
        .args(["-I", "-c", DRIVER])
        .arg(repo_dir().join("docs/spec/aura-3.3/tools"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot start the Python interpreter");
    let input: String = texts
        .iter()
        .map(|t| {
            t.src
                .bytes()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                + "\n"
        })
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
        "the recogniser failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let said: Vec<Option<String>> = String::from_utf8(out.stdout)
        .expect("the recogniser writes UTF-8")
        .lines()
        .map(|l| match l.trim_end_matches('\r') {
            "1" => None,
            l if l.starts_with("0 ") => Some(l[2..].to_string()),
            l => panic!("the recogniser crashed: {l}"),
        })
        .collect();
    assert_eq!(said.len(), texts.len(), "one answer per text");
    said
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
    let mut texts = targeted();
    texts.extend(files("testsuite/aura"));
    for t in appendix_e().into_iter().chain(files("pilot")) {
        texts.extend(deletions(&t));
        texts.push(t);
    }

    let began = std::time::Instant::now();
    // The texts are independent, so a few interpreters share them.
    let share = texts.len().div_ceil(4);
    let theirs: Vec<Option<String>> = std::thread::scope(|s| {
        let runs: Vec<_> = texts
            .chunks(share)
            .map(|part| s.spawn(|| recogniser(&py, part)))
            .collect();
        runs.into_iter()
            .flat_map(|r| r.join().expect("a run of the recogniser"))
            .collect()
    });

    eprintln!("the recogniser took {:.1?}", began.elapsed());
    let mut rejected = 0;
    let mut differ = Vec::new();
    for (t, theirs) in texts.iter().zip(&theirs) {
        let ours = parse(FileId(0), &t.src).err().map(|d| d[0].to_string());
        rejected += usize::from(ours.is_some());
        if ours.is_some() != theirs.is_some() {
            differ.push(format!(
                "{}\n  parser:     {ours:?}\n  recogniser: {theirs:?}",
                t.name
            ));
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {} texts get different verdicts:\n\n{}",
        differ.len(),
        texts.len(),
        differ[..differ.len().min(25)].join("\n\n")
    );
    eprintln!(
        "agreement on {} texts: {} accepted, {rejected} rejected",
        texts.len(),
        texts.len() - rejected
    );
    assert!(rejected > 1000, "the deletions should give many errors");
}
