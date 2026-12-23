One directory per diagnostic code that `aurac check` reports, with three programs or more in each: accepted and rejected
programs that are not in Appendix E (AURA 3.3 H.2). VERAI's codes are here when the AURA front end reports them itself.

A program begins with `-- Golden test of CODE: what it exercises.` and `-- EXPECTED: CODE`; a theme or another file that it
needs is named after `-- WITH:`, and a code that the same mistake brings with it, after `-- ALSO:`. Each line where the code is expected ends with `-- HERE`.
`crates/aurac/tests/golden.rs` asserts that the code is reported on those lines, on no other line, and that no code but
that one and those of `-- ALSO:` is reported.
