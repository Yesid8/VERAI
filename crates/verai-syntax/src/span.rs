//! Source positions (VERAI 5.1 Annex H.1: "surface AST with spans").
//!
//! A [`Span`] is a half-open range of byte offsets `[start, end)` into one source file, named by a
//! [`FileId`]. A program is the prelude followed by the files given on the command line (H.1), so a
//! position needs the file as well as the offset. The choice of byte offsets is DECISIONS.md D-005;
//! TCLP reports character offsets within the candidate text (F.1) and converts at its boundary.

use std::fmt;

/// Identifies one source file of a program. Numbers are assigned by whoever loads the sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(pub u32);

/// A half-open range `[start, end)` of byte offsets into the file `file`.
///
/// Invariant: `start <= end`. The constructors keep it; they never panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    file: FileId,
    start: usize,
    end: usize,
}

impl Span {
    /// The span from `a` to `b` in `file`. The two offsets may be given in either order.
    pub fn new(file: FileId, a: usize, b: usize) -> Span {
        Span {
            file,
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// The empty span at `offset`, for diagnostics about a position rather than a range
    /// (for example the end of input).
    pub fn point(file: FileId, offset: usize) -> Span {
        Span {
            file,
            start: offset,
            end: offset,
        }
    }

    /// The file this span belongs to.
    pub fn file(self) -> FileId {
        self.file
    }

    /// First byte offset of the span.
    pub fn start(self) -> usize {
        self.start
    }

    /// Byte offset one past the last byte of the span.
    pub fn end(self) -> usize {
        self.end
    }

    /// Length in bytes.
    pub fn len(self) -> usize {
        self.end - self.start
    }

    /// True for an empty span.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// The smallest span that covers both, or `None` if they are in different files.
    pub fn join(self, other: Span) -> Option<Span> {
        (self.file == other.file).then(|| Span {
            file: self.file,
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        })
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "file {}, bytes {}..{}",
            self.file.0, self.start, self.end
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: FileId = FileId(0);

    #[test]
    fn new_orders_its_offsets() {
        let s = Span::new(F, 7, 3);
        assert_eq!((s.start(), s.end(), s.len()), (3, 7, 4));
        assert_eq!(s, Span::new(F, 3, 7));
    }

    #[test]
    fn point_is_empty() {
        let p = Span::point(F, 5);
        assert!(p.is_empty());
        assert_eq!(p.len(), 0);
        assert!(!Span::new(F, 5, 6).is_empty());
    }

    #[test]
    fn join_covers_both_in_the_same_file() {
        let a = Span::new(F, 2, 4);
        let b = Span::new(F, 8, 10);
        assert_eq!(a.join(b), Some(Span::new(F, 2, 10)));
        assert_eq!(b.join(a), a.join(b));
        assert_eq!(a.join(a), Some(a));
    }

    #[test]
    fn join_refuses_different_files() {
        assert_eq!(Span::new(F, 0, 1).join(Span::new(FileId(1), 0, 1)), None);
    }
}
