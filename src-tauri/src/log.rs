//! A small log file (filmam.log next to the database) so problems on the person's PC can be
//! read afterwards. It is cut back when it grows past 1 MB.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();
const MAX_BYTES: u64 = 1024 * 1024;

pub fn init(path: PathBuf) {
    if std::fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    let _ = FILE.set(Mutex::new(path));
    write(&format!("--- Filmam {} started", env!("CARGO_PKG_VERSION")));
}

pub fn write(msg: &str) {
    let Some(file) = FILE.get() else { return };
    let Ok(path) = file.lock() else { return };
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*path) {
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}
