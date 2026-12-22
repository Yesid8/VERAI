//! The delta rules of Appendix P.

mod common;

use common::{call_in, eval, main_in, show};
use verai_core::Id;
use verai_eval::{Computer, Rehearsal, Value, World};

#[test]
fn the_pure_primitives_of_p3() {
    let cases = [
        ("(Int, Int)", "(7 / 2, 7 % 2)", "(3, 1)"),
        ("(Int, Int)", "(-7 / 2, -7 % 2)", "(-4, 1)"),
        ("(Int, Int)", "(7 / -2, 7 % -2)", "(-3, 1)"),
        ("(Int, Int)", "(-7 / -2, -7 % -2)", "(4, 1)"),
        ("Int", "9223372036854775807 + 1", "9223372036854775808"),
        ("Int", "-9223372036854775808 / -1", "9223372036854775808"),
        (
            "Int",
            "100000000000 * 100000000000 - 1",
            "9999999999999999999999",
        ),
        (
            "(Bool, (Bool, (Bool, Bool)))",
            "(1 < 2, (2 <= 2, (1 > 2, 2 >= 3)))",
            "(true, (true, (false, false)))",
        ),
        ("(Bool, Int)", "(! true, - 5)", "(false, -5)"),
        ("Str", "\"a\\n\" ++ \"b\"", "\"a\\nb\""),
        // A length counts characters.
        ("(Int, Int)", "(strLen(\"\"), strLen(\"año\"))", "(0, 3)"),
        ("Str", "intToStr(-12) ++ intToStr(0)", "\"-120\""),
        (
            "(Bool, Bool)",
            "(() = (), (1, \"a\") = (1, \"b\"))",
            "(true, false)",
        ),
        (
            "(Bool, Bool)",
            "(Some(1) != None, Cons(1, Nil) = Cons(1, Nil))",
            "(true, true)",
        ),
        // `&&` and `||` do not evaluate what they do not need (A.7).
        (
            "(Bool, Bool)",
            "(false && 1 / 0 = 1, true || 1 / 0 = 1)",
            "(false, true)",
        ),
        ("Int", "1 % 0", "E-904: `%` by zero"),
        (
            "Int",
            "absurd[Int](())",
            "E-904: this call of `absurd` was reached",
        ),
        // A primitive used as a value (D-017).
        ("Int", "let f = strLen in f(\"abc\")", "3"),
    ];
    for (t, e, want) in cases {
        assert_eq!(eval(&[&format!("def it() : {t} = {e}")], "it"), want, "{e}");
    }
}

#[test]
fn the_console_the_clock_and_the_end_of_the_input() {
    let src = "def main(c: Cap[Console]) : Unit ! <IO> =
      print(\"hello, \" ++ readLine(c), c); print(readLine(c), c)";
    let mut world = Rehearsal::default();
    world.input.push("Ana".into());
    let end = show(main_in(&mut world, &[src]).expect("main"));
    assert_eq!(end, "E-901: `readLine`: the input has ended");
    assert_eq!(world.printed, ["hello, Ana"]);
}

const FILES: &str = "
def copy(fs: Cap[FS]) : Str ! <IO> =
  let h = openFile(\"a\", fs) in
  let (s, h2) = readFile(h) in
  let h3 = writeFile(h2, s ++ \"!\") in
  let (t, h4) = readFile(h3) in
  closeFile(h4); t
def stale(fs: Cap[FS]) : Unit ! <IO> =
  let h = openFile(\"a\", fs) in let (s, h2) = readFile(h) in closeFile(h)
def fails(fs: Cap[FS]) : Unit ! <IO> = closeFile(openFile(\"no\", fs))
def nameless(fs: Cap[FS]) : Unit ! <IO> = closeFile(createFile(\"\", fs))
def create(fs: Cap[FS]) : Str ! <IO> =
  let (s, h) = readFile(createFile(\"b\", fs)) in
  closeFile(writeFile(h, \"new\")); s
";

#[test]
fn a_file_primitive_consumes_its_handle_and_gives_a_new_one() {
    let mut world = Rehearsal::default();
    world.files.insert("a".into(), "text".into());
    let fs = || vec![Value::Cap(Id::new("FS"))];
    assert_eq!(
        show(call_in(&mut world, &[FILES], "copy", fs())),
        "\"text!\""
    );
    assert_eq!(world.files["a"], "text!");
    assert!(world.open.is_empty());
    let end = show(call_in(&mut world, &[FILES], "stale", fs()));
    assert_eq!(
        end,
        "E-902: `closeFile` is given a file that was already used"
    );
    let end = show(call_in(&mut world, &[FILES], "fails", fs()));
    assert_eq!(end, "E-901: `openFile` of \"no\": there is no such file");
    assert!(!world.files.contains_key("no"));
    let end = show(call_in(&mut world, &[FILES], "nameless", fs()));
    assert_eq!(end, "E-901: `createFile` of \"\": the path is empty");
}

/// `createFile` makes the file, and opens it empty if there is one.
#[test]
fn create_file_gives_an_empty_file() {
    for before in [None, Some("old")] {
        let mut world = Rehearsal::default();
        if let Some(s) = before {
            world.files.insert("b".into(), s.into());
        }
        let fs = vec![Value::Cap(Id::new("FS"))];
        let end = show(call_in(&mut world, &[FILES], "create", fs));
        assert_eq!((end.as_str(), world.files["b"].as_str()), ("\"\"", "new"));
        assert!(world.open.is_empty());
    }
}

/// The real files behave as those of the rehearsal.
#[test]
fn the_files_of_the_computer() {
    let dir = std::env::temp_dir().join(format!("verai-eval-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("cannot make a directory for the test");
    let path = dir.join("new.txt");
    let mut w = Computer::default();
    assert!(w.open(&path.to_string_lossy()).is_err() && !path.exists());
    let f = w.create(&path.to_string_lossy()).expect("create");
    assert_eq!(w.read(f).expect("read"), "");
    w.write(f, "a long text").expect("write");
    w.write(f, "short").expect("write");
    assert_eq!(w.read(f).expect("read"), "short");
    w.close(f).expect("close");
    assert!(w.read(f).is_err() && w.close(f).is_err());
    let f = w.open(&path.to_string_lossy()).expect("open");
    assert_eq!(w.read(f).expect("read"), "short");
    w.close(f).expect("close");
    let f = w.create(&path.to_string_lossy()).expect("create");
    assert_eq!(w.read(f).expect("read"), "");
    w.write(f, "kept").expect("write");
    w.close(f).expect("close");
    let nowhere = dir.join("no/such/file");
    assert!(w.open(&nowhere.to_string_lossy()).is_err());
    assert!(w.create(&nowhere.to_string_lossy()).is_err());
    std::fs::remove_dir_all(&dir).expect("cannot remove the directory of the test");
}
