//! The world that the primitives of P.4 act on: the console, the clock and the files.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// What the primitives of P.4 need. An error of any method is the trap E-901.
pub trait World {
    /// Writes `s` and a line break to the console.
    fn print(&mut self, s: &str) -> io::Result<()>;
    /// The next line of the input, without its line break; an error at the end of the input.
    fn read_line(&mut self) -> io::Result<String>;
    /// The time, in milliseconds since the start of 1970 (UTC).
    fn now(&mut self) -> io::Result<i64>;
    /// Opens the file at `path`, which must exist, for reading and writing, or only for reading if
    /// it cannot be written. Returns the number of the open file.
    fn open(&mut self, path: &str) -> io::Result<usize>;
    /// Creates the file at `path`, or empties it if it exists, and opens it for reading and
    /// writing. Returns the number of the open file.
    fn create(&mut self, path: &str) -> io::Result<usize>;
    /// The whole content of an open file.
    fn read(&mut self, file: usize) -> io::Result<String>;
    /// Replaces the whole content of an open file.
    fn write(&mut self, file: usize, s: &str) -> io::Result<()>;
    /// Closes a file.
    fn close(&mut self, file: usize) -> io::Result<()>;
}

/// The computer that the interpreter runs on.
#[derive(Debug, Default)]
pub struct Computer {
    files: HashMap<usize, File>,
    opened: usize,
}

fn not_open() -> io::Error {
    io::Error::other("the file is not open")
}

impl Computer {
    fn file(&mut self, n: usize) -> io::Result<&mut File> {
        self.files.get_mut(&n).ok_or_else(not_open)
    }

    fn keep(&mut self, file: File) -> usize {
        self.opened += 1;
        self.files.insert(self.opened, file);
        self.opened
    }
}

impl World for Computer {
    fn print(&mut self, s: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        out.write_all(s.as_bytes())?;
        out.write_all(b"\n")?;
        out.flush()
    }

    fn read_line(&mut self) -> io::Result<String> {
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            return Err(io::Error::other("the input has ended"));
        }
        let end = line.trim_end_matches('\n').trim_end_matches('\r').len();
        line.truncate(end);
        Ok(line)
    }

    fn now(&mut self) -> io::Result<i64> {
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        i64::try_from(t.as_millis()).map_err(io::Error::other)
    }

    fn open(&mut self, path: &str) -> io::Result<usize> {
        let writable = OpenOptions::new().read(true).write(true).open(path);
        // A file that can only be read is opened for that; writing to it then fails.
        let file = writable.or_else(|e| File::open(path).map_err(|_| e))?;
        Ok(self.keep(file))
    }

    fn create(&mut self, path: &str) -> io::Result<usize> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        Ok(self.keep(file))
    }

    fn read(&mut self, file: usize) -> io::Result<String> {
        let f = self.file(file)?;
        f.seek(SeekFrom::Start(0))?;
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        Ok(s)
    }

    fn write(&mut self, file: usize, s: &str) -> io::Result<()> {
        let f = self.file(file)?;
        f.set_len(0)?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(s.as_bytes())
    }

    fn close(&mut self, file: usize) -> io::Result<()> {
        let f = self.files.remove(&file).ok_or_else(not_open)?;
        // On a file that can only be read there is nothing to write out.
        let _ = f.sync_all();
        Ok(())
    }
}

/// A world for tests: the console and the files are kept in memory, and the clock stands still.
#[derive(Clone, Debug, Default)]
pub struct Rehearsal {
    /// What the program printed, one element per call.
    pub printed: Vec<String>,
    /// The lines that it can read, first to last.
    pub input: Vec<String>,
    /// The time that `now` gives.
    pub time: i64,
    /// The files, by path.
    pub files: HashMap<String, String>,
    /// The path of each open file, by number.
    pub open: HashMap<usize, String>,
    opened: usize,
}

impl Rehearsal {
    fn path(&self, n: usize) -> io::Result<String> {
        self.open.get(&n).cloned().ok_or_else(not_open)
    }

    fn keep(&mut self, path: &str) -> usize {
        self.opened += 1;
        self.open.insert(self.opened, path.to_string());
        self.opened
    }
}

impl World for Rehearsal {
    fn print(&mut self, s: &str) -> io::Result<()> {
        self.printed.push(s.to_string());
        Ok(())
    }

    fn read_line(&mut self) -> io::Result<String> {
        if self.input.is_empty() {
            return Err(io::Error::other("the input has ended"));
        }
        Ok(self.input.remove(0))
    }

    fn now(&mut self) -> io::Result<i64> {
        Ok(self.time)
    }

    fn open(&mut self, path: &str) -> io::Result<usize> {
        if !self.files.contains_key(path) {
            return Err(io::Error::other("there is no such file"));
        }
        Ok(self.keep(path))
    }

    fn create(&mut self, path: &str) -> io::Result<usize> {
        if path.is_empty() {
            return Err(io::Error::other("the path is empty"));
        }
        self.files.insert(path.to_string(), String::new());
        Ok(self.keep(path))
    }

    fn read(&mut self, file: usize) -> io::Result<String> {
        let path = self.path(file)?;
        Ok(self.files.get(&path).cloned().unwrap_or_default())
    }

    fn write(&mut self, file: usize, s: &str) -> io::Result<()> {
        let path = self.path(file)?;
        self.files.insert(path, s.to_string());
        Ok(())
    }

    fn close(&mut self, file: usize) -> io::Result<()> {
        self.open.remove(&file).map(drop).ok_or_else(not_open)
    }
}
