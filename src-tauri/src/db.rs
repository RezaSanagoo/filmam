//! SQLite storage: library folders, titles (one movie or one series) and their video files.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS folders (
    id        INTEGER PRIMARY KEY,
    path      TEXT NOT NULL UNIQUE,
    hint      TEXT NOT NULL DEFAULT 'auto',
    last_scan TEXT
);

CREATE TABLE IF NOT EXISTS titles (
    id          INTEGER PRIMARY KEY,
    kind        TEXT NOT NULL,             -- movie | series
    key         TEXT NOT NULL,             -- grouping key from the file name
    year_key    INTEGER NOT NULL DEFAULT 0,
    name        TEXT NOT NULL,             -- name found in the file name
    year        INTEGER,
    imdb_id     TEXT,
    imdb_name   TEXT,
    rating      REAL,
    votes       INTEGER,
    genres      TEXT,                      -- comma separated, English
    plot        TEXT,
    runtime     INTEGER,                   -- minutes
    end_year    INTEGER,
    certificate TEXT,
    directors   TEXT,
    cast_names  TEXT,
    poster      TEXT,                      -- file name in the posters folder
    meta        TEXT NOT NULL DEFAULT 'pending', -- pending | ok | notfound | manual
    favorite    INTEGER NOT NULL DEFAULT 0,
    added_at    TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
    UNIQUE (kind, key, year_key)
);

CREATE TABLE IF NOT EXISTS files (
    id          INTEGER PRIMARY KEY,
    title_id    INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    folder_id   INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
    path        TEXT NOT NULL UNIQUE,
    size        INTEGER NOT NULL DEFAULT 0,
    season      INTEGER,
    episode     INTEGER,
    episode_end INTEGER,
    quality     TEXT,
    dubbed      INTEGER NOT NULL DEFAULT 0,
    subbed      INTEGER NOT NULL DEFAULT 0,
    has_sub     INTEGER NOT NULL DEFAULT 0,
    position    REAL NOT NULL DEFAULT 0,
    duration    REAL NOT NULL DEFAULT 0,
    watched     INTEGER NOT NULL DEFAULT 0,
    last_played TEXT
);
CREATE INDEX IF NOT EXISTS files_title ON files(title_id);
CREATE INDEX IF NOT EXISTS files_folder ON files(folder_id);
"#;

pub fn open(path: &std::path::Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    init(&conn)?;
    Ok(conn)
}

pub fn init(conn: &Connection) -> AppResult<()> {
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    conn.execute_batch(SCHEMA)?;
    // Columns added after v0.1.
    add_column(conn, "titles", "hidden", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(conn, "titles", "backdrop", "TEXT")?;
    add_column(conn, "titles", "plot_fa", "TEXT")?;
    add_column(conn, "titles", "tmdb_done", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(conn, "files", "sub_path", "TEXT")?;
    Ok(())
}

fn add_column(conn: &Connection, table: &str, col: &str, def: &str) -> AppResult<()> {
    let has: bool = conn.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1)"),
        [col],
        |r| r.get(0),
    )?;
    if !has {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {col} {def}"))?;
    }
    Ok(())
}

#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    init(&c).unwrap();
    c
}

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
