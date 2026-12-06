//! Walks library folders, works out what each video file is and keeps the database in step.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::AppResult;
use crate::parse::{self, Hint, Kind, SUB_EXTS, VIDEO_EXTS};

/// Files smaller than this are samples or trailers, not the real thing.
const MIN_VIDEO_BYTES: u64 = 30 * 1024 * 1024;
const MAX_DEPTH: usize = 10;

#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    /// Folder names between the library root and the file, outermost first.
    pub folders: Vec<String>,
    pub has_sub: bool,
}

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

pub fn walk(root: &Path) -> Vec<Found> {
    let mut out = Vec::new();
    walk_dir(root, &mut Vec::new(), &mut out, 0);
    out
}

fn walk_dir(dir: &Path, rel: &mut Vec<String>, out: &mut Vec<Found>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut videos = Vec::new();
    let mut subs = Vec::new();
    let mut dirs = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        if meta.is_dir() {
            let lower = name.to_lowercase();
            if !matches!(lower.as_str(), "sample" | "samples" | "trailer" | "trailers" | "extras" | "system volume information") {
                dirs.push((path, name));
            }
        } else {
            let ext = ext_of(&path);
            if VIDEO_EXTS.contains(&ext.as_str()) {
                videos.push((path, meta.len()));
            } else if SUB_EXTS.contains(&ext.as_str()) {
                subs.push(path);
            }
        }
    }
    let lone = videos.iter().filter(|(_, s)| *s >= MIN_VIDEO_BYTES).count() == 1;
    for (path, size) in videos {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if size < MIN_VIDEO_BYTES && (stem.contains("sample") || stem.contains("trailer") || size < 5 * 1024 * 1024) {
            continue;
        }
        let has_sub = subs.iter().any(|s| {
            let ss = s.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            ss.starts_with(&stem) || (lone && !stem.is_empty())
        });
        out.push(Found { path, size, folders: rel.clone(), has_sub });
    }
    for (path, name) in dirs {
        rel.push(name);
        walk_dir(&path, rel, out, depth + 1);
        rel.pop();
    }
}

pub fn hint_of(s: &str) -> Hint {
    match s {
        "movie" => Hint::Movie,
        "series" => Hint::Series,
        _ => Hint::Auto,
    }
}

#[derive(Debug, Default, Serialize)]
pub struct ScanReport {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    pub titles: usize,
}

/// Finds or creates the title a parsed file belongs to.
fn title_for(conn: &Connection, p: &parse::Parsed) -> AppResult<(i64, bool)> {
    let key = parse::key_of(&p.name);
    let kind = p.kind.as_str();
    // Series group by name only; movies by name and year (remakes share names).
    let year_key = if p.kind == Kind::Series { 0 } else { p.year.unwrap_or(0) };
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM titles WHERE kind = ?1 AND key = ?2 AND year_key = ?3",
            params![kind, key, year_key],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok((id, false));
    }
    // A movie file without a year joins the only movie of that name, and the other way round.
    if p.kind == Kind::Movie {
        let ids: Vec<(i64, i64)> = conn
            .prepare("SELECT id, year_key FROM titles WHERE kind = 'movie' AND key = ?1")?
            .query_map([&key], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if ids.len() == 1 && (year_key == 0 || ids[0].1 == 0) {
            let (id, old) = ids[0];
            if old == 0 && year_key != 0 {
                conn.execute("UPDATE titles SET year_key = ?1, year = ?1 WHERE id = ?2", params![year_key, id])?;
            }
            return Ok((id, false));
        }
    }
    conn.execute(
        "INSERT INTO titles (kind, key, year_key, name, year) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kind, key, year_key, p.name, p.year],
    )?;
    Ok((conn.last_insert_rowid(), true))
}

/// Saves what was found in one library folder: new files are added, changed ones updated and
/// files that are gone are dropped. Titles left with no files are removed (their posters are
/// returned so the caller can delete them).
pub fn apply(conn: &mut Connection, folder_id: i64, hint: Hint, found: &[Found]) -> AppResult<(ScanReport, Vec<String>)> {
    let tx = conn.transaction()?;
    let mut report = ScanReport { files: found.len(), ..Default::default() };
    let mut seen = HashSet::new();
    for f in found {
        let path = f.path.to_string_lossy().to_string();
        seen.insert(path.clone());
        let stem = f.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let folders: Vec<&str> = f.folders.iter().map(String::as_str).collect();
        let p = parse::parse(stem, &folders, hint);
        let existing: Option<(i64, i64)> = tx
            .query_row("SELECT id, title_id FROM files WHERE path = ?1", [&path], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        match existing {
            // A file the person moved to another title by hand stays there.
            Some((id, _)) => {
                tx.execute(
                    "UPDATE files SET size = ?1, has_sub = ?2, folder_id = ?3 WHERE id = ?4",
                    params![f.size as i64, f.has_sub, folder_id, id],
                )?;
            }
            None => {
                let (title_id, new_title) = title_for(&tx, &p)?;
                if new_title {
                    report.titles += 1;
                }
                tx.execute(
                    "INSERT INTO files (title_id, folder_id, path, size, season, episode, episode_end, quality, dubbed, subbed, has_sub)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        title_id, folder_id, path, f.size as i64, p.season, p.episode, p.episode_end,
                        p.quality, p.dubbed, p.subbed, f.has_sub
                    ],
                )?;
                report.added += 1;
            }
        }
    }
    let old: Vec<(i64, String)> = tx
        .prepare("SELECT id, path FROM files WHERE folder_id = ?1")?
        .query_map([folder_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, path) in old {
        if !seen.contains(&path) {
            tx.execute("DELETE FROM files WHERE id = ?1", [id])?;
            report.removed += 1;
        }
    }
    tx.execute("UPDATE folders SET last_scan = datetime('now', 'localtime') WHERE id = ?1", [folder_id])?;
    let posters = drop_empty_titles(&tx)?;
    tx.commit()?;
    Ok((report, posters))
}

/// Removes titles that have no files left and returns their poster and backdrop file names.
pub fn drop_empty_titles(conn: &Connection) -> AppResult<Vec<String>> {
    let posters: Vec<String> = conn
        .prepare(
            "SELECT poster FROM titles WHERE poster IS NOT NULL AND NOT EXISTS (SELECT 1 FROM files WHERE title_id = titles.id)
             UNION ALL
             SELECT backdrop FROM titles WHERE backdrop IS NOT NULL AND NOT EXISTS (SELECT 1 FROM files WHERE title_id = titles.id)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    conn.execute("DELETE FROM titles WHERE NOT EXISTS (SELECT 1 FROM files WHERE title_id = titles.id)", [])?;
    Ok(posters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn f(path: &str, folders: &[&str]) -> Found {
        Found {
            path: PathBuf::from(path),
            size: 100 << 20,
            folders: folders.iter().map(|s| s.to_string()).collect(),
            has_sub: false,
        }
    }

    #[test]
    fn groups_and_removes() {
        let mut c = db::open_in_memory();
        c.execute("INSERT INTO folders (path) VALUES ('D:/Films')", []).unwrap();
        let files = vec![
            f("D:/Films/Inception.2010.720p.mkv", &[]),
            f("D:/Films/Inception (2010) 1080p Dubbed.mp4", &[]),
            f("D:/Films/Dark/Season 1/Dark.S01E01.mkv", &["Dark", "Season 1"]),
            f("D:/Films/Dark/Season 1/Dark.S01E02.mkv", &["Dark", "Season 1"]),
            f("D:/Films/Dark/Season 2/E01.mkv", &["Dark", "Season 2"]),
        ];
        let (r, _) = apply(&mut c, 1, Hint::Auto, &files).unwrap();
        assert_eq!((r.added, r.titles), (5, 2));
        let n: i64 = c.query_row("SELECT COUNT(*) FROM files WHERE season = 2", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);

        let (r, _) = apply(&mut c, 1, Hint::Auto, &files[..2]).unwrap();
        assert_eq!((r.added, r.removed), (0, 3));
        let n: i64 = c.query_row("SELECT COUNT(*) FROM titles", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }
}
