//! Parse, print, parse is a fixpoint (exit criterion of S-M0): printing the tree of a program and
//! parsing what was printed gives the same tree, spans aside, and printing that tree gives the same
//! text.

mod common;

use aura_syntax::{parse, print};
use common::{Text, appendix_e, files};
use std::fmt::Write;
use verai_syntax::{FileId, on_deep_stack};

/// A tree without its spans, as text.
fn shape(tree: &impl std::fmt::Debug) -> String {
    let mut text = String::new();
    write!(text, "{tree:?}").expect("writing to a string");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span {") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find('}').expect("a span ends") + at + 1;
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn check(t: &Text) -> bool {
    let Ok(first) = parse(FileId(0), &t.src) else {
        return false;
    };
    let printed = print(&first);
    let second = parse(FileId(0), &printed)
        .unwrap_or_else(|d| panic!("{}: what was printed fails: {}\n{printed}", t.name, d[0]));
    assert_eq!(shape(&first), shape(&second), "{}\n{printed}", t.name);
    assert_eq!(printed, print(&second), "{}", t.name);
    true
}

#[test]
fn printing_a_program_and_parsing_it_gives_the_same_tree() {
    on_deep_stack(|| {
        for t in appendix_e() {
            assert!(check(&t), "{} does not parse", t.name);
        }
        for t in &files("pilot") {
            assert!(check(t), "{} does not parse", t.name);
        }
        let all = files("testsuite/aura");
        let parsed = all.iter().filter(|t| check(t)).count();
        println!("the fixpoint holds on {parsed} programs of testsuite/aura");
        assert!(parsed >= 60, "only {parsed} programs in testsuite/aura");
    });
}
