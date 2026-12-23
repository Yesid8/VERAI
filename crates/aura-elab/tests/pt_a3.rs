//! PT-A3 (AURA 3.3, H.3): the read set that aura-runtime records for every evaluation of a derived
//! signal is contained in reads(d), the set that the static graph gives (Lemma 3.2).
//!
//! The generator writes random programs in AURA, in which signals hold numbers, functions and records of
//! functions, and handlers write all of them. This crate says which programs are accepted and what
//! reads(d) is; `runtime/aura-runtime/dist/test/pta3.js` runs them. Programs that UI-407 rejects are run
//! too, forced past the check: some must read what reads(d) does not have, or the test would show
//! nothing (R-32).
//!
//! It needs Node and the compiled runtime (`npm run build`). Without them the test says that it was
//! skipped, unless `VERAI_REQUIRE_ORACLE` is set, as it is in CI, in which case it fails.

use aura_elab::graph::{Graph, Node};
use aura_syntax::{UiCode, parse};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use verai_syntax::FileId;

/// xorshift64*: the same programs on every machine.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// A term with its text in AURA and its form in JSON for the runner.
#[derive(Clone)]
struct Term {
    aura: String,
    json: String,
}

fn term(aura: String, json: String) -> Term {
    Term { aura, json }
}

/// What a term may mention.
#[derive(Clone, Default)]
struct Names {
    /// Signals of type Int, plain, derived or props.
    ints: Vec<String>,
    /// Signals that hold a function, and signals that hold a record with one.
    functions: Vec<String>,
    records: Vec<String>,
    /// Definitions from Int to Int.
    defs: Vec<String>,
    /// Variables and props of type Int.
    vars: Vec<String>,
}

const FN: &str = "(Int -w-> Int ! <sig.read>)";
const REC: &str = "{ f : (Int -w-> Int ! <sig.read>), n : Int }";

struct Gen {
    rng: Rng,
    fresh: usize,
}

impl Gen {
    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    /// A term of type Int. `calls` allows calls of functions that signals hold.
    fn int(&mut self, n: &Names, depth: usize, calls: bool) -> Term {
        if depth == 0 || self.rng.chance(15) {
            return match self.rng.below(4) {
                0 | 1 if !n.ints.is_empty() => {
                    let s = self.rng.pick(&n.ints).clone();
                    term(format!("(read {s})"), format!(r#"["read","{s}"]"#))
                }
                2 if !n.vars.is_empty() => {
                    let x = self.rng.pick(&n.vars).clone();
                    term(x.clone(), format!(r#"["var","{x}"]"#))
                }
                _ => {
                    let i = self.rng.below(9);
                    term(i.to_string(), format!(r#"["int",{i}]"#))
                }
            };
        }
        let d = depth - 1;
        match self.rng.below(if calls { 9 } else { 7 }) {
            0 | 1 => {
                let (a, b) = (self.int(n, d, calls), self.int(n, d, calls));
                term(
                    format!("({} + {})", a.aura, b.aura),
                    format!(r#"["add",{},{}]"#, a.json, b.json),
                )
            }
            2 | 3 => {
                let c = self.int(n, d, calls);
                let (a, b) = (self.int(n, d, calls), self.int(n, d, calls));
                term(
                    format!("(if {} > 0 then {} else {})", c.aura, a.aura, b.aura),
                    format!(r#"["if",{},{},{}]"#, c.json, a.json, b.json),
                )
            }
            4 => {
                // A function of its own: its reads are written here.
                let g = self.name("g");
                let f = self.function(n, d);
                let a = self.int(n, d, calls);
                term(
                    format!("(let {g} = {} in {g}({}))", f.aura, a.aura),
                    format!(
                        r#"["let","{g}",{},["app",["var","{g}"],{}]]"#,
                        f.json, a.json
                    ),
                )
            }
            5 if !n.defs.is_empty() => {
                let h = self.rng.pick(&n.defs).clone();
                let a = self.int(n, d, calls);
                term(
                    format!("{h}({})", a.aura),
                    format!(r#"["def","{h}",{}]"#, a.json),
                )
            }
            5 | 6 => {
                let r = self.record(n, d);
                let a = self.int(n, d, calls);
                term(
                    format!("(let r = {} in r.f({}))", r.aura, a.aura),
                    format!(
                        r#"["let","r",{},["app",["field",["var","r"],"f"],{}]]"#,
                        r.json, a.json
                    ),
                )
            }
            7 if !n.functions.is_empty() => {
                let s = self.rng.pick(&n.functions).clone();
                let a = self.int(n, d, calls);
                term(
                    format!("(read {s})({})", a.aura),
                    format!(r#"["app",["read","{s}"],{}]"#, a.json),
                )
            }
            _ if !n.records.is_empty() => {
                let s = self.rng.pick(&n.records).clone();
                if self.rng.chance(30) {
                    return term(
                        format!("(read {s}).n"),
                        format!(r#"["field",["read","{s}"],"n"]"#),
                    );
                }
                let a = self.int(n, d, calls);
                term(
                    format!("(read {s}).f({})", a.aura),
                    format!(r#"["app",["field",["read","{s}"],"f"],{}]"#, a.json),
                )
            }
            _ => self.int(n, 0, calls),
        }
    }

    /// A function from Int to Int. It never calls what a signal holds, so no two of them can call each
    /// other for ever.
    fn function(&mut self, n: &Names, depth: usize) -> Term {
        let y = self.name("y");
        let mut inner = n.clone();
        inner.vars.push(y.clone());
        let b = self.int(&inner, depth, false);
        term(
            format!("(fn({y}: Int) => {})", b.aura),
            format!(r#"["lam","{y}",{}]"#, b.json),
        )
    }

    fn record(&mut self, n: &Names, depth: usize) -> Term {
        let (f, i) = (self.function(n, depth), self.int(n, depth.min(1), false));
        term(
            format!("{{ f = {}, n = {} }}", f.aura, i.aura),
            format!(r#"["rec",{},{}]"#, f.json, i.json),
        )
    }
}

/// A derived signal before reads(d) is known: its name and its body.
type Derives = Vec<(String, Term)>;

struct Program {
    aura: String,
    defs: Vec<String>,
    signals: Vec<String>,
    derived: Derives,
    components: Vec<Component>,
    events: Vec<(usize, usize)>,
}

struct Component {
    name: &'static str,
    signals: Vec<String>,
    derived: Derives,
    writes: Vec<String>,
    call: Option<String>,
}

/// Signals of the three types, with initial values that read nothing.
fn signals(g: &mut Gen, prefix: &str, n: &mut Names, aura: &mut String) -> Vec<String> {
    let closed = Names::default();
    let mut json = Vec::new();
    for i in 0..2 + g.rng.below(2) {
        let (name, v) = (format!("{prefix}{i}"), g.int(&closed, 0, false));
        writeln!(aura, "  signal {name} : Int = {}", v.aura).unwrap();
        json.push(format!(r#"["{name}",{}]"#, v.json));
        n.ints.push(name);
    }
    let (f, v) = (format!("{prefix}f"), g.function(&closed, 1));
    writeln!(aura, "  signal {f} : {FN} = {}", v.aura).unwrap();
    json.push(format!(r#"["{f}",{}]"#, v.json));
    n.functions.push(f);
    let (r, v) = (format!("{prefix}r"), g.record(&closed, 1));
    writeln!(aura, "  signal {r} : {REC} = {}", v.aura).unwrap();
    json.push(format!(r#"["{r}",{}]"#, v.json));
    n.records.push(r);
    json
}

/// Derived signals; each reads those before it.
fn derives(g: &mut Gen, prefix: &str, n: &mut Names, calls: bool, aura: &mut String) -> Derives {
    let mut out = Vec::new();
    for i in 0..2 + g.rng.below(3) {
        let (name, body) = (format!("{prefix}d{i}"), g.int(n, 3, calls));
        writeln!(aura, "  derive {name} : Int = {}", body.aura).unwrap();
        n.ints.push(name.clone());
        out.push((name, body));
    }
    out
}

fn program(seed: u64) -> Program {
    let mut g = Gen {
        rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        fresh: 0,
    };
    // In one program of three, derived signals and definitions may call what a signal holds.
    let calls = g.rng.chance(33);
    let mut aura = String::new();
    let mut module = Names::default();
    let module_signals = signals(&mut g, "m", &mut module, &mut aura);
    let mut defs = Vec::new();
    for i in 0..2 {
        let h = format!("h{i}");
        let mut inner = module.clone();
        inner.vars.push("x".into());
        let b = g.int(&inner, 2, false);
        writeln!(aura, "def {h}(x: Int) : Int ! <sig.read> = {}", b.aura).unwrap();
        defs.push(format!(r#"["{h}","x",{}]"#, b.json));
        module.defs.push(h);
    }
    let module_derived = derives(&mut g, "m", &mut module, calls, &mut aura);

    let mut components = Vec::new();
    let mut parts = Vec::new();
    for (name, prefix) in [("Outer", "a"), ("Inner", "b")] {
        let inner = name == "Inner";
        let mut n = module.clone();
        let mut text = format!("component {name} {{\n  props {{ k : Int");
        n.vars.push("k".into());
        if inner {
            text.push_str(", signal p : read Int");
            n.ints.push("p".into());
        }
        text.push_str(" }\n");
        let own = signals(&mut g, prefix, &mut n, &mut text);
        let derived = derives(&mut g, prefix, &mut n, calls, &mut text);
        let mut writes = Vec::new();
        let mut buttons = String::new();
        let targets: Vec<(String, usize)> = (n.ints.iter())
            .filter(|s| s.as_str() != "p" && !s.contains('d'))
            .map(|s| (s.clone(), 0))
            .chain(n.functions.iter().map(|s| (s.clone(), 1)))
            .chain(n.records.iter().map(|s| (s.clone(), 2)))
            .collect();
        for (target, kind) in targets {
            for _ in 0..2 {
                let v = match kind {
                    0 => g.int(&n, 2, true),
                    1 => g.function(&n, 2),
                    _ => g.record(&n, 2),
                };
                writeln!(
                    buttons,
                    "      <button onClick={{{target} := {}}}>\"Go\"</button>",
                    v.aura
                )
                .unwrap();
                writes.push(format!(r#"["{target}",{}]"#, v.json));
            }
        }
        let mut call = None;
        if !inner {
            let k = g.int(&n, 1, true);
            let p = g.rng.pick(&n.ints).clone();
            writeln!(buttons, "      <Inner k={{{}}} signal p = {p}/>", k.aura).unwrap();
            call = Some(format!(r#"[{},"{p}"]"#, k.json));
        }
        write!(text, "  render =>\n    <div>\n{buttons}    </div>\n}}\n").unwrap();
        parts.push(text);
        components.push(Component {
            name,
            signals: own,
            derived,
            writes,
            call,
        });
    }
    aura.push_str(&parts.concat());
    let events = (0..12)
        .map(|_| {
            let c = g.rng.below(2);
            (c, g.rng.below(components[c].writes.len()))
        })
        .collect();
    Program {
        aura,
        defs,
        signals: module_signals,
        derived: module_derived,
        components,
        events,
    }
}

/// The derived signals in the order of evaluation, each with reads(d).
fn derived_json(graph: &Graph, bodies: &Derives) -> String {
    let mut out = Vec::new();
    for d in graph.order() {
        let Some((name, body)) = bodies.iter().find(|(n, _)| n == d.name()) else {
            continue;
        };
        let reads: Vec<String> = graph.reads[d]
            .keys()
            .map(|n: &Node| format!("\"{}\"", n.name()))
            .collect();
        out.push(format!(
            r#"{{"name":"{name}","body":{},"reads":[{}]}}"#,
            body.json,
            reads.join(",")
        ));
    }
    assert_eq!(out.len(), bodies.len());
    format!("[{}]", out.join(","))
}

/// The program for the runner, and whether it is accepted.
fn compile(p: &Program) -> (String, bool) {
    let ast = parse(FileId(0), &p.aura).unwrap_or_else(|e| panic!("{}\n{:?}", p.aura, e));
    let checked = aura_precheck::check(&ast);
    let analysed = aura_elab::analyse(&ast, &checked);
    let mut accepted = true;
    for d in checked.diags.iter().chain(&analysed.diags) {
        assert_eq!(
            d.code().as_str(),
            UiCode::Ui407.as_str(),
            "the generator writes programs that only UI-407 rejects:\n{}\n{d:?}",
            p.aura
        );
        accepted = false;
    }
    let graph = |name: Option<&str>| {
        let mut all = analysed.graphs.iter();
        all.find(|g| g.component.as_deref() == name).unwrap()
    };
    let components: Vec<String> = (p.components.iter())
        .map(|c| {
            format!(
                r#"{{"signals":[{}],"derived":{},"writes":[{}],"call":{}}}"#,
                c.signals.join(","),
                derived_json(graph(Some(c.name)), &c.derived),
                c.writes.join(","),
                c.call.as_deref().unwrap_or("null")
            )
        })
        .collect();
    let events: Vec<String> = p.events.iter().map(|(c, w)| format!("[{c},{w}]")).collect();
    let json = format!(
        r#"{{"defs":[{}],"signals":[{}],"derived":{},"components":[{}],"events":[{}]}}"#,
        p.defs.join(","),
        p.signals.join(","),
        derived_json(graph(None), &p.derived),
        components.join(","),
        events.join(",")
    );
    (json, accepted)
}

/// R-32 as it is written there, forced: the function that a handler writes reads the derived signal.
fn r32() -> Program {
    let aura = "component Outer {\n  props { k : Int }\n  signal f : (Int -w-> Int ! <sig.read>) = (fn(u: Int) => 0)\n  \
                derive d : Int = ((read f)(0) + 1)\n  render => <button onClick={f := (fn(u: Int) => (read d))}>\"Go\"</button>\n}\n";
    let t = |json: &str| term(String::new(), json.into());
    Program {
        aura: aura.into(),
        defs: vec![],
        signals: vec![],
        derived: vec![],
        components: vec![Component {
            name: "Outer",
            signals: vec![r#"["f",["lam","u",["int",0]]]"#.into()],
            derived: vec![(
                "d".into(),
                t(r#"["add",["app",["read","f"],["int",0]],["int",1]]"#),
            )],
            writes: vec![r#"["f",["lam","u",["read","d"]]]"#.into()],
            call: None,
        }],
        events: vec![(0, 0)],
    }
}

/// How many evaluations there were, and the reads that reads(d) does not have.
fn run(runner: &PathBuf, programs: &[String]) -> Vec<(usize, String)> {
    let mut child = Command::new("node")
        .arg(runner)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("node starts");
    let mut stdin = child.stdin.take().unwrap();
    let text = programs.join("\n") + "\n";
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()));
    let out = child.wait_with_output().expect("node ends");
    writer.join().unwrap().expect("the programs are written");
    assert!(out.status.success(), "the runner fails");
    let out = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<(usize, String)> = out
        .lines()
        .map(|l| {
            let rest = l.strip_prefix(r#"{"evaluations":"#).expect(l);
            let (n, rest) = rest.split_once(r#","escapes":["#).expect(l);
            let escapes = rest.strip_suffix("]}").expect(l);
            (n.parse().expect(l), escapes.to_string())
        })
        .collect();
    assert_eq!(lines.len(), programs.len());
    lines
}

fn required() -> bool {
    std::env::var_os("VERAI_REQUIRE_ORACLE").is_some()
}

#[test]
fn pt_a3_every_read_is_in_the_graph() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let runner = root.join("runtime/aura-runtime/dist/test/pta3.js");
    let node = Command::new("node")
        .arg("--version")
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !node || !runner.exists() {
        assert!(
            !required(),
            "PT-A3 needs Node and the compiled runtime: npm ci, npm run build --workspace runtime/aura-runtime"
        );
        eprintln!("SKIPPED: PT-A3 needs Node and the compiled runtime");
        return;
    }
    let began = std::time::Instant::now();
    // The programs are independent, so a few threads share them.
    let made: Vec<(String, bool, String)> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..4)
            .map(|part| {
                s.spawn(move || {
                    (1..=2000)
                        .filter(|seed| seed % 4 == part)
                        .map(|seed| {
                            let p = program(seed);
                            let (json, ok) = compile(&p);
                            (json, ok, p.aura)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    let (mut accepted, mut forced) = (Vec::new(), Vec::new());
    for (json, ok, aura) in made {
        if ok { &mut accepted } else { &mut forced }.push((json, aura));
    }
    let compiled = began.elapsed();
    let r32 = r32();
    let (json, ok) = compile(&r32);
    assert!(!ok, "R-32 is UI-407");
    forced.insert(0, (json, r32.aura));

    let results = |xs: &[(String, String)]| {
        let json: Vec<String> = xs.iter().map(|x| x.0.clone()).collect();
        run(&runner, &json)
    };
    let (ours, theirs) = std::thread::scope(|s| {
        let a = s.spawn(|| results(&accepted));
        let b = s.spawn(|| results(&forced));
        (a.join().unwrap(), b.join().unwrap())
    });
    let evaluations: usize = ours.iter().map(|r| r.0).sum();
    for ((_, escapes), (_, aura)) in ours.iter().zip(&accepted) {
        assert!(escapes.is_empty(), "Lemma 3.2 fails: {escapes}\n{aura}");
    }
    assert!(accepted.len() >= 1000, "{} accepted", accepted.len());
    assert!(evaluations >= 20_000, "{evaluations} evaluations");

    let escaped = theirs.iter().filter(|r| !r.1.is_empty()).count();
    assert!(theirs[0].1.contains("d reads d"), "R-32: {}", theirs[0].1);
    assert!(
        escaped >= 50,
        "only {escaped} of {} forced programs",
        forced.len()
    );
    eprintln!(
        "PT-A3: {} programs accepted, {evaluations} evaluations; {escaped} of {} forced ones escape; \
         compiled in {compiled:?}, all in {:?}",
        accepted.len(),
        forced.len(),
        began.elapsed()
    );
}
