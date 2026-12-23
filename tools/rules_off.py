#!/usr/bin/env python3
"""The test of the tests (VERAI 5.1, stage 2; DECISIONS.md, D-025).

Switches off the safety rules of the core checker one at a time and runs the evidence tests
(crates/verai-eval/tests/evidence). Each time, DT-2 or PT-4 must fail: a rule that can be off without
any failure is a rule that nothing tests.

The rules are switched off in a copy of the workspace, under target/, by replacing a piece of the
source. The checker itself has no switch. If a piece is not found exactly once, the script stops, so a
change to the checker cannot leave a rule untested without a word.

usage: python3 tools/rules_off.py [--part K/N] [RULE ...]
`--part K/N` tests one of N parts of the rules, in a copy of its own, so that parts can run at once.
Exit status: 0 if every rule is tested, 1 if one is not, 2 if the script cannot run.
"""

import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COPY = ROOT / "target" / "rules-off"
CHECK = "crates/verai-types/src/check.rs"
USAGE = "crates/verai-types/src/usage.rs"
WF = "crates/verai-types/src/wf.rs"
ENV = "crates/verai-types/src/env.rs"
SUBST = "crates/verai-core/src/subst.rs"

# What is switched off, and how: (file, piece, replacement) with each piece once in its file.
RULES = {
    "ceilings": [  # (Let): m <= ceil(t), the first half of `m fits t`
        (CHECK, "if !self.env.datas.fits(*m, &t) {", "if *m == Mult::Zero && !self.env.datas.fits(*m, &t) {"),
    ],
    "ceilings-of-parameters": [  # C.1: m <= ceil(t) in definitions, primitives and function types (S-10)
        (CHECK, "if !self.env.datas.fits(p.m, &p.ty) {",
         "if p.m == Mult::Zero && !self.env.datas.fits(p.m, &p.ty) {"),
        (WF, "if !self.env.datas.fits(p.m, &p.ty) {",
         "if p.m == Mult::Zero && !self.env.datas.fits(p.m, &p.ty) {"),
    ],
    "erased-is-not-once-only": [  # `m fits t`, the second half: m = 0 only if ceil(t) = w
        (ENV, "m.leq(ceil) && (m != Mult::Zero || ceil == Mult::Many)", "m.leq(ceil)"),
    ],
    "once-only-type-arguments": [  # C.1, (Inst), (New): ceil(t) = w
        (WF, "if self.env.datas.ceil(t) == Mult::Many {", "if true {"),
    ],
    "sum-of-uses": [  # Gamma1 + Gamma2
        (USAGE, "m: self.m.add(o.m),", "m: Mult::One,"),
    ],
    "multishot-gate": [  # (Let): the factor c
        (CHECK, "let gate = self.ms(&r).then(", "let gate = (false && self.ms(&r)).then("),
    ],
    "capture-by-functions": [  # (Abs): the factor w
        (CHECK, "Ok((s.ty, pure, used.scale_for(Mult::Many, &FUNCTION)))", "Ok((s.ty, pure, used))"),
        (CHECK, "Ok((pure, used.scale_for(Mult::Many, &FUNCTION)))", "Ok((pure, used))"),
    ],
    "capture-by-handlers": [  # (Handler): the factor w
        (CHECK, 'Ok(used.scale_for(Mult::Many, &Why::Capture("handler")))', "Ok(used)"),
    ],
    "row-of-handlers": [  # (Handler): the clauses perform eps (S-04)
        (CHECK, "let (_, u) = self.check(&c.body, result, Some(row))?;",
         "let (_, u) = self.check(&c.body, result, None)?;"),
    ],
    "row-of-handle": [  # (Handle): the result performs what the clauses do
        (CHECK, "let row = self.perform(row.clone(), eps, at)?;\n                Ok(((**ret).clone(), row, used.add(one(handler))))",
         "Ok(((**ret).clone(), Row::default(), used.add(one(handler))))"),
    ],
    "invariance": [  # C.6: Ref and the arguments of datatypes (S-06)
        (CHECK, "        (a, b) => a.same(b),",
         "        (Type::RefCell(a), Type::RefCell(b)) => is_subtype(a, b, fresh),\n"
         "        (Type::Data(d, s), Type::Data(e, t)) => {\n"
         "            d == e && s.iter().zip(t).all(|(a, b)| is_subtype(a, b, fresh))\n"
         "        }\n"
         "        (a, b) => a.same(b),"),
    ],
    "erased-uses-nothing-once-only": [  # (Let) with m = 0: free variables of ceiling 1 (S-09)
        (CHECK, "let spent = used.uses().find(|(x, _)| {", "let spent = used.uses().filter(|_| false).find(|(x, _)| {"),
    ],
    "erased-is-erasable": [  # (Let) with m = 0: what may be bound (S-07, S-15)
        (CHECK, "if *row != Row::default() || !self.erasable(rhs, &mut Vec::new()) {", "if *row != Row::default() {"),
    ],
    "erased-performs-nothing": [  # (Let) with m = 0: the row is <>
        (CHECK, "if *row != Row::default() || !self.erasable(", "if !self.erasable("),
    ],
    "erased-at-runtime": [  # (Var): m >= 1
        (CHECK, "                && !u.m.leq(m)", "                && m != Mult::Zero\n                && !u.m.leq(m)"),
    ],
    "arguments-are-scaled": [  # (App): m_i * Gamma_i
        (CHECK, "Usage::of(a, at).scale(p.m)", "Usage::of(a, at)"),
    ],
    "operands-are-uses": [  # (Prim) for an operator: each operand is used once (P.3)
        (CHECK, "return Ok((ret, Row::default(), sum(args, at)));", "return Ok((ret, Row::default(), Usage::default()));"),
        (CHECK, "Ok((BOOL, Row::default(), sum(args, at)))", "Ok((BOOL, Row::default(), Usage::default()))"),
    ],
    "resumption-is-a-use": [  # (Resume): the continuation is used
        (CHECK, "Ok(((**ret).clone(), row, one(k).add(one(arg))))", "Ok(((**ret).clone(), row, one(arg)))"),
    ],
    "instances-are-well-formed": [  # (Inst): the type that comes out (S-14)
        (CHECK, "        self.well_formed(&t, at)?;\n        Ok(t)", "        Ok(t)"),
    ],
    "native-effects-have-no-handler": [  # C.1: no `Hnd(E, ..)` for an effect that a primitive performs (S-16)
        (WF, "if let Some(p) = self.env.native(effect) {", "if let Some(p) = self.env.native(effect).filter(|_| false) {"),
    ],
    "unnamed-parameters": [  # C.1, (Abs): a parameter `_` or without a name is a new variable (S-20)
        (CHECK, "if let Some(y) = &q.name {\n                        let x = p.name.clone().filter(|x| !x.is_wildcard());\n"
                "                        let x = x.unwrap_or_else(|| self.unnamed());",
         "if let (Some(x), Some(y)) = (&p.name, &q.name) {\n                        let x = x.clone();\n"
         "                        let _ = Self::unnamed;"),
    ],
    "substitution-renames": [  # C.1: a binder that would capture what is put in is renamed
        (SUBST, "if self.avoid.contains(x) {", "if false && self.avoid.contains(x) {"),
    ],
    "type-arguments-are-not-captured": [  # C.1, (Inst): the same for what a type argument mentions
        (SUBST, "        self.avoid.extend(t.free_vars());\n", ""),
    ],
    "a-binder-hides": [  # C.1: a substitution stops at a binder of the same name
        (SUBST, "} else if self.terms.contains_key(x) {", "} else if false && self.terms.contains_key(x) {"),
    ],
    "equality-up-to-names": [  # C.1: in the comparison of types, a name means its innermost binder
        (SUBST, "names.iter().rev().find(|(a, b)| is(a, x) || is(b, y))",
         "names.iter().find(|(a, b)| is(a, x) || is(b, y))"),
    ],
    "compared-parameters-are-new": [  # C.6, (S-Fun): one new name for both parameters (S-23)
        (CHECK, "                *fresh += 1;\n", "                *fresh = 1;\n"),
    ],
    "kinds-of-row-variables": [  # (Inst): E-407
        (CHECK, "if *kind == RowKind::OneShot && self.ms(eps) {", "if false {"),
    ],
}

TESTS = {
    "pt1_pt2_pt4_generated_programs": "PT-4",
    "pt4_rv05_double_uses_are_rejected": "PT-4",
    "dt2_every_small_term": "DT-2",
    "dt2_rv18_random_changes": "DT-2",
    "dt2_changed_names": "DT-2",
    "dt2_names_in_types": "DT-2",
}


def fail(msg):
    print(f"rules_off: {msg}", file=sys.stderr)
    sys.exit(2)


def copy_workspace():
    """Copies what cargo needs, and leaves alone the files that did not change, for a quick build."""
    for name in ("crates", "prelude", "testsuite", "Cargo.toml", "Cargo.lock"):
        src = ROOT / name
        files = [src] if src.is_file() else [p for p in src.rglob("*") if p.is_file()]
        for p in files:
            to = COPY / p.relative_to(ROOT)
            data = p.read_bytes()
            if not to.exists() or to.read_bytes() != data:
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(data)
    for old in (COPY / "crates").rglob("*.rs"):
        if not (ROOT / old.relative_to(COPY)).exists():
            old.unlink()


def switched_off(changes):
    """The files with the pieces replaced, by path."""
    out = {}
    for path, piece, instead in changes:
        text = out.get(path) or (ROOT / path).read_text(encoding="utf-8").replace("\r\n", "\n")
        if text.count(piece) != 1:
            fail(f"{path} has {text.count(piece)} times, and not once: {piece!r}")
        out[path] = text.replace(piece, instead)
    return out


def run_tests():
    """The names of the evidence tests that fail, or None if they do not compile."""
    env = dict(os.environ, CARGO_TARGET_DIR=str(COPY / "target"), CARGO_PROFILE_DEV_OPT_LEVEL="1",
               CARGO_PROFILE_DEV_DEBUG="0")
    env.pop("VERAI_EVIDENCE", None)
    cmd = ["cargo", "test", "--locked", "-p", "verai-eval", "--test", "evidence", "--no-fail-fast"]
    try:
        r = subprocess.run(cmd, cwd=COPY, env=env, capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=900)
    except (OSError, subprocess.TimeoutExpired) as e:
        fail(f"cannot run cargo: {e}")
    results = dict(re.findall(r"^test (\w+) \.\.\. (ok|FAILED)$", r.stdout, re.M))
    if set(results) < set(TESTS):
        print(r.stderr[-3000:], r.stdout[-1000:], sep="\n", file=sys.stderr)
        return None
    return {t for t, v in results.items() if v == "FAILED"}


def arguments():
    """The rules to switch off. A part has a copy of its own."""
    global COPY
    names, part = sys.argv[1:], None
    if names[:1] == ["--part"]:
        part = re.fullmatch(r"([1-9]\d*)/([1-9]\d*)", names[1] if len(names) > 1 else "")
        if not part or int(part[1]) > int(part[2]):
            fail("--part wants K/N, with K from 1 to N")
        names = names[2:]
    names = names or list(RULES)
    for n in names:
        if n not in RULES:
            fail(f"there is no rule `{n}`; there are: {', '.join(RULES)}")
    if part:
        k, n = int(part[1]), int(part[2])
        names = names[k - 1::n]
        COPY = COPY.with_name(f"rules-off-{k}")
    if not names:
        fail("there is no rule in this part")
    return names


def main():
    names = arguments()
    changed = {n: switched_off(RULES[n]) for n in names}  # every piece is looked for before any build
    if shutil.which("cargo") is None:
        fail("cargo is not installed")
    copy_workspace()
    failed = run_tests()
    if failed is None or failed:
        fail(f"with every rule on, the tests must pass, and these fail: {failed}")
    untested = []
    for n in names:
        start = time.time()
        whole = {path: (COPY / path).read_bytes() for path in changed[n]}
        for path, text in changed[n].items():
            (COPY / path).write_text(text, encoding="utf-8", newline="\n")
        failed = run_tests()
        for path, data in whole.items():
            (COPY / path).write_bytes(data)
        if failed is None:
            fail(f"without `{n}`, the checker does not compile")
        by = sorted({TESTS[t] for t in failed if t in TESTS})
        print(f"{n:32} {'fails ' + ' and '.join(by) if by else 'NOTHING FAILS':24} {time.time() - start:4.0f} s",
              flush=True)
        if not by:
            untested.append(n)
    if untested:
        print(f"rules_off: nothing tests {', '.join(untested)}", file=sys.stderr)
        sys.exit(1)
    print(f"rules_off: each of the {len(names)} rules is tested")


if __name__ == "__main__":
    main()
