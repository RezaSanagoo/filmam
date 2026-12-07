//! Commands the UI calls: folders, titles, IMDb data, playback and settings.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use rusqlite::{params, types::ValueRef, Connection, OptionalExtension, Params};
use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::db;
use crate::parse;
use crate::error::{AppError, AppResult};
use crate::imdb;
use crate::scan;
use crate::subs;
use crate::tmdb;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub posters: PathBuf,
    pub fetching: AtomicBool,
    pub cancel: AtomicBool,
    /// When the hidden section was last opened or used. It stays open for the "lock_minutes"
    /// setting after that (0 = until the app closes).
    pub unlocked: Mutex<Option<std::time::Instant>>,
    /// Copy of the "lock_minutes" setting. Kept here so checking the lock never needs the
    /// database: reading it there while a command held the database locked froze the app.
    pub lock_minutes: AtomicU64,
}

impl AppState {
    fn lock_minutes(&self) -> u64 {
        self.lock_minutes.load(Ordering::SeqCst)
    }

    /// True when the hidden section is open; using it restarts the timer.
    fn is_unlocked(&self) -> bool {
        let minutes = self.lock_minutes();
        let mut at = self.unlocked.lock().unwrap_or_else(|e| e.into_inner());
        match *at {
            Some(t) if minutes == 0 || t.elapsed().as_secs() < minutes * 60 => {
                *at = Some(std::time::Instant::now());
                true
            }
            _ => {
                *at = None;
                false
            }
        }
    }

    fn set_unlocked(&self, open: bool) {
        *self.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = open.then(std::time::Instant::now);
    }
}

impl AppState {
    /// The database. A wait longer than a few seconds is written to the log with the caller's
    /// place in the code, so a hang can be traced.
    #[track_caller]
    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        if let Ok(g) = self.db.try_lock() {
            return g;
        }
        let at = std::panic::Location::caller();
        let start = std::time::Instant::now();
        let mut warned = false;
        loop {
            match self.db.try_lock() {
                Ok(g) => {
                    if warned {
                        crate::log!("database free again after {:.1}s at {at}", start.elapsed().as_secs_f32());
                    }
                    return g;
                }
                Err(std::sync::TryLockError::Poisoned(p)) => return p.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => {
                    if !warned && start.elapsed().as_secs() >= 3 {
                        crate::log!("waiting for the database for 3s at {at}");
                        warned = true;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    }
}

/// Runs a query and returns each row as a JSON object keyed by column name.
fn rows<P: Params>(conn: &Connection, sql: &str, p: P) -> AppResult<Vec<Value>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let out = stmt
        .query_map(p, |r| {
            let mut m = Map::new();
            for (i, n) in names.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(x) => Value::from(x),
                    ValueRef::Real(x) => Value::from(x),
                    ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).to_string()),
                    ValueRef::Blob(_) => Value::Null,
                };
                m.insert(n.clone(), v);
            }
            Ok(Value::Object(m))
        })?
        .collect::<Result<_, _>>()?;
    Ok(out)
}

fn allow_media(app: &AppHandle, path: &str) {
    let _ = app.asset_protocol_scope().allow_directory(path, true);
}

/// Lets the built-in player read every library folder.
pub fn allow_all_folders(app: &AppHandle) {
    let st = app.state::<AppState>();
    let paths: Vec<String> = st
        .conn()
        .prepare("SELECT path FROM folders")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .unwrap_or_default();
    for p in paths {
        allow_media(app, &p);
    }
}

pub fn serve_poster(app: &AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    let name = path.trim_start_matches('/');
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') && !name.contains("..");
    let file = app.state::<AppState>().posters.join(name);
    match std::fs::read(&file).ok().filter(|_| ok) {
        Some(bytes) => {
            let mime = match imdb::image_ext(&bytes) {
                Some("png") => "image/png",
                Some("webp") => "image/webp",
                Some("gif") => "image/gif",
                _ => "image/jpeg",
            };
            tauri::http::Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "max-age=31536000, immutable")
                .body(bytes)
                .unwrap()
        }
        None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap(),
    }
}

fn remove_posters(st: &AppState, names: &[String]) {
    for n in names {
        let _ = std::fs::remove_file(st.posters.join(n));
    }
}

// ---------- folders ----------

#[tauri::command]
pub async fn folders_list(st: State<'_, AppState>) -> AppResult<Vec<Value>> {
    let conn = st.conn();
    let mut list = rows(
        &conn,
        "SELECT f.id, f.path, f.hint, f.last_scan,
                (SELECT COUNT(*) FROM files WHERE folder_id = f.id) AS files,
                (SELECT COALESCE(SUM(size), 0) FROM files WHERE folder_id = f.id) AS size
         FROM folders f ORDER BY f.path",
        [],
    )?;
    for f in &mut list {
        let exists = f["path"].as_str().map(|p| Path::new(p).is_dir()).unwrap_or(false);
        f["exists"] = Value::from(exists);
    }
    Ok(list)
}

async fn scan_folder_bg(app: &AppHandle, id: i64) -> AppResult<scan::ScanReport> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || scan_folder(&app.state::<AppState>(), id))
        .await
        .map_err(|e| AppError::invalid(e.to_string()))?
}

fn scan_folder(st: &AppState, id: i64) -> AppResult<scan::ScanReport> {
    let (path, hint): (String, String) =
        st.conn().query_row("SELECT path, hint FROM folders WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if !Path::new(&path).is_dir() {
        return Err(AppError::invalid(format!("پوشهٔ «{path}» پیدا نشد (شاید دیسک وصل نیست)")));
    }
    // Walking the disk can take a while: do it without holding the database.
    let t0 = std::time::Instant::now();
    crate::log!("scan start: {path}");
    let found = scan::walk(Path::new(&path));
    crate::log!("scan walked {} videos in {:.1}s", found.len(), t0.elapsed().as_secs_f32());
    let mut conn = st.conn();
    let r = scan::apply(&mut conn, id, scan::hint_of(&hint), &found);
    drop(conn);
    let (report, posters) = match r {
        Ok(x) => x,
        Err(e) => {
            crate::log!("scan failed: {e}");
            return Err(e);
        }
    };
    crate::log!("scan done in {:.1}s: {} added, {} removed", t0.elapsed().as_secs_f32(), report.added, report.removed);
    remove_posters(st, &posters);
    Ok(report)
}

#[tauri::command]
pub async fn folder_add(app: AppHandle, path: String, hint: String) -> AppResult<scan::ScanReport> {
    let st = app.state::<AppState>();
    let path = path.trim().trim_end_matches(['\\', '/']).to_string();
    let path = if path.ends_with(':') { format!("{path}\\") } else { path };
    if !Path::new(&path).is_dir() {
        return Err(AppError::invalid("این پوشه وجود ندارد"));
    }
    let id = {
        let conn = st.conn();
        if conn.query_row("SELECT 1 FROM folders WHERE path = ?1", [&path], |_| Ok(())).optional()?.is_some() {
            return Err(AppError::invalid("این پوشه قبلاً اضافه شده است"));
        }
        conn.execute("INSERT INTO folders (path, hint) VALUES (?1, ?2)", params![path, hint])?;
        conn.last_insert_rowid()
    };
    allow_media(&app, &path);
    scan_folder_bg(&app, id).await
}

#[tauri::command]
pub async fn folder_remove(st: State<'_, AppState>, id: i64) -> AppResult<()> {
    let conn = st.conn();
    conn.execute("DELETE FROM files WHERE folder_id = ?1", [id])?;
    conn.execute("DELETE FROM folders WHERE id = ?1", [id])?;
    let posters = scan::drop_empty_titles(&conn)?;
    drop(conn);
    remove_posters(&st, &posters);
    Ok(())
}

/// Changing what a folder holds re-reads its files from scratch (watch progress is kept).
#[tauri::command]
pub async fn folder_set_hint(app: AppHandle, id: i64, hint: String) -> AppResult<scan::ScanReport> {
    let st = app.state::<AppState>();
    {
        let conn = st.conn();
        conn.execute("UPDATE folders SET hint = ?1 WHERE id = ?2", params![hint, id])?;
        conn.execute("CREATE TEMP TABLE IF NOT EXISTS keep (path TEXT PRIMARY KEY, position REAL, duration REAL, watched INTEGER, last_played TEXT)", [])?;
        conn.execute("DELETE FROM temp.keep", [])?;
        conn.execute("INSERT INTO temp.keep SELECT path, position, duration, watched, last_played FROM files WHERE folder_id = ?1", [id])?;
        conn.execute("DELETE FROM files WHERE folder_id = ?1", [id])?;
    }
    let report = scan_folder_bg(&app, id).await?;
    let conn = st.conn();
    conn.execute(
        "UPDATE files SET position = k.position, duration = k.duration, watched = k.watched, last_played = k.last_played
         FROM temp.keep k WHERE files.path = k.path",
        [],
    )?;
    conn.execute("DELETE FROM temp.keep", [])?;
    let posters = scan::drop_empty_titles(&conn)?;
    drop(conn);
    remove_posters(&st, &posters);
    Ok(report)
}

#[tauri::command]
pub async fn scan_all(app: AppHandle) -> AppResult<scan::ScanReport> {
    let st = app.state::<AppState>();
    let ids: Vec<i64> = st.conn().prepare("SELECT id FROM folders")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut total = scan::ScanReport::default();
    for id in ids {
        // A folder on a disk that is not plugged in is skipped, not emptied.
        if let Ok(r) = scan_folder_bg(&app, id).await {
            total.files += r.files;
            total.added += r.added;
            total.removed += r.removed;
            total.titles += r.titles;
        }
    }
    Ok(total)
}

// ---------- titles ----------

const TITLE_COLS: &str = "t.id, t.kind, t.name, t.year, t.imdb_id, t.imdb_name, t.rating, t.votes, t.genres,
    t.runtime, t.end_year, t.certificate, t.poster, t.backdrop, t.meta, t.favorite, t.hidden, t.added_at, t.plot, t.plot_fa";

fn ensure_unlocked(st: &AppState) -> AppResult<()> {
    if st.is_unlocked() {
        Ok(())
    } else {
        Err(AppError::invalid("بخش مخفی قفل است"))
    }
}

/// Titles of the library, or of the hidden section when `hidden` (needs the password first).
#[tauri::command]
pub async fn titles_list(st: State<'_, AppState>, hidden: Option<bool>) -> AppResult<Vec<Value>> {
    let hidden = hidden.unwrap_or(false);
    if hidden {
        ensure_unlocked(&st)?;
    }
    let conn = st.conn();
    rows(
        &conn,
        &format!(
            "SELECT {TITLE_COLS},
                COUNT(f.id) AS files,
                COUNT(DISTINCT CASE WHEN t.kind = 'series' THEN f.season END) AS seasons,
                SUM(f.watched) AS watched,
                MAX(f.last_played) AS last_played,
                MAX(f.dubbed) AS dubbed,
                MAX(f.subbed OR f.has_sub) AS subbed,
                MAX(CASE f.quality WHEN '4K' THEN 4 WHEN '1080p' THEN 3 WHEN '720p' THEN 2 WHEN '480p' THEN 1 ELSE 0 END) AS q,
                SUM(f.size) AS size
             FROM titles t JOIN files f ON f.title_id = t.id
             WHERE t.hidden = ?1
             GROUP BY t.id"
        ),
        [hidden],
    )
}

#[tauri::command]
pub async fn title_get(st: State<'_, AppState>, id: i64) -> AppResult<Value> {
    let conn = st.conn();
    let t = rows(&conn, &format!("SELECT {TITLE_COLS}, t.directors, t.cast_names FROM titles t WHERE t.id = ?1"), [id])?
        .pop()
        .ok_or(AppError::NotFound)?;
    if t["hidden"].as_i64() == Some(1) {
        drop(conn);
        ensure_unlocked(&st)?;
        return title_get_unlocked(&st, t);
    }
    title_files(&conn, t)
}

fn title_get_unlocked(st: &AppState, t: Value) -> AppResult<Value> {
    title_files(&st.conn(), t)
}

fn title_files(conn: &Connection, mut t: Value) -> AppResult<Value> {
    let id = t["id"].as_i64().unwrap_or(0);
    let mut files = rows(
        conn,
        "SELECT id, path, size, season, episode, episode_end, quality, dubbed, subbed, has_sub, sub_path,
                position, duration, watched, last_played
         FROM files WHERE title_id = ?1
         ORDER BY COALESCE(season, 0), COALESCE(episode, 0), path",
        [id],
    )?;
    for f in &mut files {
        let p = f["path"].as_str().unwrap_or("").to_string();
        let name = Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        f["name"] = Value::from(name);
    }
    t["files"] = Value::from(files);
    Ok(t)
}

/// Files started but not finished, newest first, for «ادامهٔ تماشا».
#[tauri::command]
pub async fn continue_list(st: State<'_, AppState>) -> AppResult<Vec<Value>> {
    let conn = st.conn();
    rows(
        &conn,
        "SELECT f.id AS file_id, f.season, f.episode, f.position, f.duration, f.last_played,
                t.id, t.kind, t.name, t.imdb_name, t.poster, t.year
         FROM files f JOIN titles t ON t.id = f.title_id
         WHERE f.watched = 0 AND f.position > 30 AND f.duration > 0 AND t.hidden = 0
         ORDER BY f.last_played DESC LIMIT 20",
        [],
    )
}

#[tauri::command]
pub async fn title_set_favorite(st: State<'_, AppState>, id: i64, favorite: bool) -> AppResult<()> {
    st.conn().execute("UPDATE titles SET favorite = ?1 WHERE id = ?2", params![favorite, id])?;
    Ok(())
}

#[tauri::command]
pub async fn title_set_watched(st: State<'_, AppState>, id: i64, watched: bool) -> AppResult<()> {
    st.conn().execute(
        "UPDATE files SET watched = ?1, position = CASE WHEN ?1 THEN position ELSE 0 END WHERE title_id = ?2",
        params![watched, id],
    )?;
    Ok(())
}

#[tauri::command]
pub async fn title_rename(st: State<'_, AppState>, id: i64, name: String, year: Option<i64>) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("نام خالی است"));
    }
    st.conn().execute(
        "UPDATE titles SET name = ?1, year = ?2, meta = CASE WHEN meta = 'notfound' THEN 'pending' ELSE meta END WHERE id = ?3",
        params![name, year, id],
    )?;
    Ok(())
}

/// Changes a title between movie and series.
#[tauri::command]
pub async fn title_set_kind(st: State<'_, AppState>, id: i64, kind: String) -> AppResult<()> {
    let kind = if kind == "series" { "series" } else { "movie" };
    let conn = st.conn();
    let r = conn.execute(
        "UPDATE titles SET kind = ?1, year_key = CASE WHEN ?1 = 'series' THEN 0 ELSE COALESCE(year, 0) END WHERE id = ?2",
        params![kind, id],
    );
    match r {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => {
            Err(AppError::invalid("عنوانی با همین نام و نوع وجود دارد"))
        }
        Err(e) => Err(e.into()),
    }
}

// ---------- files and playback ----------

fn file_path(st: &AppState, id: i64) -> AppResult<String> {
    st.conn().query_row("SELECT path FROM files WHERE id = ?1", [id], |r| r.get(0)).optional()?.ok_or(AppError::NotFound)
}

#[tauri::command]
pub async fn file_play_external(app: AppHandle, st: State<'_, AppState>, id: i64) -> AppResult<()> {
    let path = file_path(&st, id)?;
    if !Path::new(&path).exists() {
        return Err(AppError::invalid("فایل پیدا نشد (شاید دیسک وصل نیست)"));
    }
    app.opener().open_path(&path, None::<&str>).map_err(|e| AppError::invalid(format!("پخش نشد: {e}")))?;
    st.conn().execute("UPDATE files SET last_played = datetime('now', 'localtime') WHERE id = ?1", [id])?;
    Ok(())
}

#[tauri::command]
pub async fn file_reveal(app: AppHandle, st: State<'_, AppState>, id: i64) -> AppResult<()> {
    let path = file_path(&st, id)?;
    app.opener().reveal_item_in_dir(&path).map_err(|e| AppError::invalid(e.to_string()))
}

#[derive(Serialize)]
pub struct PlayInfo {
    id: i64,
    path: String,
    title: String,
    subtitle: Option<String>,
    position: f64,
    prev: Option<i64>,
    next: Option<i64>,
    subs: Vec<subs::Subtitle>,
}

#[tauri::command]
pub async fn file_play_info(st: State<'_, AppState>, id: i64) -> AppResult<PlayInfo> {
    let conn = st.conn();
    type Row = (String, i64, Option<i64>, Option<i64>, f64, bool, String, Option<String>, bool);
    let (path, title_id, season, episode, position, watched, name, sub_path, hidden): Row = conn
        .query_row(
            "SELECT f.path, f.title_id, f.season, f.episode, f.position, f.watched, COALESCE(t.imdb_name, t.name), f.sub_path, t.hidden
             FROM files f JOIN titles t ON t.id = f.title_id WHERE f.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .optional()?
        .ok_or(AppError::NotFound)?;
    if hidden && !st.is_unlocked() {
        return Err(AppError::invalid("بخش مخفی قفل است"));
    }
    if !Path::new(&path).exists() {
        return Err(AppError::invalid("فایل پیدا نشد (شاید دیسک وصل نیست)"));
    }
    let order: Vec<i64> = conn
        .prepare("SELECT id FROM files WHERE title_id = ?1 ORDER BY COALESCE(season, 0), COALESCE(episode, 0), path")?
        .query_map([title_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let at = order.iter().position(|x| *x == id).unwrap_or(0);
    let is_series = episode.is_some();
    conn.execute("UPDATE files SET last_played = datetime('now', 'localtime') WHERE id = ?1", [id])?;
    drop(conn);
    Ok(PlayInfo {
        id,
        title: name,
        subtitle: episode.map(|e| format!("فصل {} · قسمت {e}", season.unwrap_or(1))),
        position: if watched { 0.0 } else { position },
        prev: if is_series && at > 0 { order.get(at - 1).copied() } else { None },
        next: if is_series { order.get(at + 1).copied() } else { None },
        subs: {
            let mut list = subs::find(Path::new(&path));
            if let Some(chosen) = sub_path.as_deref() {
                list.retain(|s| s.path != chosen);
                if let Some(mut s) = subs::load(Path::new(chosen)) {
                    s.label = Path::new(chosen).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(s.label);
                    list.insert(0, s);
                }
            }
            list
        },
        path,
    })
}

#[tauri::command]
pub async fn file_progress(st: State<'_, AppState>, id: i64, position: f64, duration: f64) -> AppResult<()> {
    save_progress(&st, id, position, duration)
}

/// Saves where playback stopped; past 92 % the file counts as watched and starts over next time.
pub fn save_progress(st: &AppState, id: i64, position: f64, duration: f64) -> AppResult<()> {
    let done = duration > 0.0 && position / duration > 0.92;
    st.conn().execute(
        "UPDATE files SET position = ?1, duration = ?2, watched = CASE WHEN ?3 THEN 1 ELSE watched END,
                last_played = datetime('now', 'localtime') WHERE id = ?4",
        params![if done { 0.0 } else { position }, duration, done, id],
    )?;
    Ok(())
}

#[tauri::command]
pub async fn mpv_available(app: AppHandle) -> AppResult<bool> {
    Ok(crate::player::mpv_path(&app).is_some())
}

/// Plays a file in Filmam's mpv player, with the other episodes of the series as a playlist.
#[tauri::command]
pub async fn file_play_mpv(app: AppHandle, st: State<'_, AppState>, id: i64, prefs: crate::player::MpvPrefs) -> AppResult<()> {
    let launch = {
        let conn = st.conn();
        let (title_id, hidden, position, watched): (i64, bool, f64, bool) = conn
            .query_row(
                "SELECT f.title_id, t.hidden, f.position, f.watched FROM files f JOIN titles t ON t.id = f.title_id WHERE f.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        if hidden && !st.is_unlocked() {
            return Err(AppError::invalid("بخش مخفی قفل است"));
        }
        let files: Vec<(i64, String, Option<String>)> = conn
            .prepare("SELECT id, path, sub_path FROM files WHERE title_id = ?1 ORDER BY COALESCE(season, 0), COALESCE(episode, 0), path")?
            .query_map([title_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        conn.execute("UPDATE files SET last_played = datetime('now', 'localtime') WHERE id = ?1", [id])?;
        let start_index = files.iter().position(|f| f.0 == id).unwrap_or(0);
        crate::player::Launch { files, start_index, start_pos: if watched { 0.0 } else { position } }
    };
    if !Path::new(&launch.files[launch.start_index].1).exists() {
        return Err(AppError::invalid("فایل پیدا نشد (شاید دیسک وصل نیست)"));
    }
    tauri::async_runtime::spawn_blocking(move || crate::player::launch(&app, launch, &prefs))
        .await
        .map_err(|e| AppError::invalid(e.to_string()))?
}

/// Loads a subtitle file the person picked and remembers it for this video.
#[tauri::command]
pub async fn subtitle_load(st: State<'_, AppState>, file_id: i64, path: String) -> AppResult<subs::Subtitle> {
    let mut sub = subs::load(Path::new(&path)).ok_or_else(|| AppError::invalid("این فایل زیرنویس خوانده نشد (SRT، VTT، ASS)"))?;
    sub.label = Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(sub.label);
    st.conn().execute("UPDATE files SET sub_path = ?1 WHERE id = ?2", params![path, file_id])?;
    Ok(sub)
}

#[tauri::command]
pub async fn file_set_watched(st: State<'_, AppState>, id: i64, watched: bool) -> AppResult<()> {
    st.conn().execute("UPDATE files SET watched = ?1, position = 0 WHERE id = ?2", params![watched, id])?;
    Ok(())
}

// ---------- IMDb data ----------

fn client_for(st: &AppState) -> AppResult<reqwest::Client> {
    let proxy = db::get_setting(&st.conn(), "proxy")?;
    imdb::client(proxy.as_deref())
}

#[tauri::command]
pub async fn meta_search(app: AppHandle, query: String) -> AppResult<Vec<imdb::Candidate>> {
    let st = app.state::<AppState>();
    let c = client_for(&st)?;
    let mut out = Vec::new();
    let mut first_err = None;
    if let Some(key) = tmdb_key(&st) {
        if imdb::imdb_id_in(&query).is_none() {
            match tmdb::search(&c, &key, &query).await {
                Ok(v) => out.extend(v),
                Err(e) => first_err = Some(e),
            }
        }
    }
    match imdb::search(&c, &query).await {
        Ok(v) => out.extend(v),
        Err(e) if out.is_empty() => return Err(first_err.unwrap_or(e)),
        Err(_) => {}
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum Pic {
    Poster,
    Backdrop,
}

async fn save_poster(st: &AppState, c: &reqwest::Client, title_id: i64, url: &str) -> AppResult<String> {
    save_pic(st, c, title_id, url, Pic::Poster).await
}

async fn save_pic(st: &AppState, c: &reqwest::Client, title_id: i64, url: &str, pic: Pic) -> AppResult<String> {
    let bytes = imdb::download(c, url).await?;
    save_pic_bytes(st, title_id, &bytes, pic)
}

fn save_poster_bytes(st: &AppState, title_id: i64, bytes: &[u8]) -> AppResult<String> {
    save_pic_bytes(st, title_id, bytes, Pic::Poster)
}

fn save_pic_bytes(st: &AppState, title_id: i64, bytes: &[u8], pic: Pic) -> AppResult<String> {
    let ext = imdb::image_ext(bytes).ok_or_else(|| AppError::invalid("این فایل تصویر نیست"))?;
    std::fs::create_dir_all(&st.posters).map_err(|e| AppError::invalid(e.to_string()))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let (col, tag) = match pic {
        Pic::Poster => ("poster", ""),
        Pic::Backdrop => ("backdrop", "b"),
    };
    let name = format!("{title_id}{tag}-{stamp}.{ext}");
    std::fs::write(st.posters.join(&name), bytes).map_err(|e| AppError::invalid(e.to_string()))?;
    let old: Option<String> = st.conn().query_row(&format!("SELECT {col} FROM titles WHERE id = ?1"), [title_id], |r| r.get(0))?;
    st.conn().execute(&format!("UPDATE titles SET {col} = ?1 WHERE id = ?2"), params![name, title_id])?;
    if let Some(old) = old {
        let _ = std::fs::remove_file(st.posters.join(old));
    }
    Ok(name)
}

/// Fetches details and the poster of one IMDb title and stores them on a title.
async fn apply_imdb(st: &AppState, c: &reqwest::Client, title_id: i64, imdb_id: &str, fallback_image: Option<&str>, meta: &str) -> AppResult<()> {
    let d = imdb::details(c, imdb_id).await?;
    st.conn().execute(
        "UPDATE titles SET imdb_id = ?1, imdb_name = ?2, rating = ?3, votes = ?4, genres = ?5, plot = ?6, runtime = ?7,
                end_year = ?8, certificate = ?9, directors = ?10, cast_names = ?11, meta = ?12,
                year = COALESCE(year, ?13)
         WHERE id = ?14",
        params![
            d.id,
            Some(d.name.clone()).filter(|n| !n.is_empty()),
            d.rating,
            d.votes,
            Some(d.genres.join(", ")).filter(|g| !g.is_empty()),
            d.plot,
            d.runtime,
            d.end_year,
            d.certificate,
            d.directors,
            d.cast,
            meta,
            d.year,
            title_id
        ],
    )?;
    // TMDB first (when a key is set): better posters, a wide backdrop and a Persian summary.
    let art = match tmdb_key(st) {
        Some(key) => tmdb::by_imdb(c, &key, &d.id).await.ok().flatten(),
        None => None,
    };
    let mut got_poster = false;
    if let Some(a) = &art {
        got_poster = save_art(st, c, title_id, a).await;
    }
    if !got_poster {
        let image = d.image.as_deref().map(|u| imdb::sized(u, 600)).or(fallback_image.map(String::from));
        if let Some(url) = image {
            let _ = save_poster(st, c, title_id, &url).await;
        }
    }
    Ok(())
}

fn tmdb_key(st: &AppState) -> Option<String> {
    db::get_setting(&st.conn(), "tmdb_key").ok().flatten().filter(|k| !k.trim().is_empty())
}

/// Saves TMDB's poster, backdrop and Persian summary. Returns true when a poster was saved.
async fn save_art(st: &AppState, c: &reqwest::Client, title_id: i64, a: &tmdb::Art) -> bool {
    let _ = st.conn().execute(
        "UPDATE titles SET plot_fa = COALESCE(?1, plot_fa), plot = COALESCE(plot, ?2), tmdb_done = 1 WHERE id = ?3",
        params![a.overview_fa, a.overview_en, title_id],
    );
    if let Some(b) = &a.backdrop {
        let _ = save_pic(st, c, title_id, &tmdb::backdrop_url(b), Pic::Backdrop).await;
    }
    match &a.poster {
        Some(p) => save_poster(st, c, title_id, &tmdb::poster_url(p)).await.is_ok(),
        None => false,
    }
}

/// Stores a TMDB match: through its IMDb id when TMDB knows it, otherwise TMDB data alone.
async fn apply_tmdb(st: &AppState, c: &reqwest::Client, title_id: i64, media: &str, id: i64, meta: &str) -> AppResult<()> {
    let key = tmdb_key(st).ok_or_else(|| AppError::invalid("کلید TMDB وارد نشده است"))?;
    let (art, imdb_id) = tmdb::details(c, &key, media, id).await?;
    if let Some(iid) = imdb_id {
        if apply_imdb(st, c, title_id, &iid, None, meta).await.is_ok() {
            return Ok(());
        }
    }
    st.conn().execute(
        "UPDATE titles SET imdb_name = ?1, meta = ?2, year = COALESCE(year, ?3) WHERE id = ?4",
        params![Some(art.name.clone()).filter(|n| !n.is_empty()), meta, art.year, title_id],
    )?;
    save_art(st, c, title_id, &art).await;
    Ok(())
}

#[tauri::command]
pub async fn meta_apply(app: AppHandle, title_id: i64, imdb_id: String) -> AppResult<()> {
    let st = app.state::<AppState>();
    let c = client_for(&st)?;
    match tmdb::parse_id(&imdb_id) {
        Some((media, id)) => apply_tmdb(&st, &c, title_id, &media, id, "manual").await,
        None => apply_imdb(&st, &c, title_id, &imdb_id, None, "manual").await,
    }
}

#[tauri::command]
pub async fn meta_clear(st: State<'_, AppState>, title_id: i64) -> AppResult<()> {
    let conn = st.conn();
    let (poster, backdrop): (Option<String>, Option<String>) =
        conn.query_row("SELECT poster, backdrop FROM titles WHERE id = ?1", [title_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    conn.execute(
        "UPDATE titles SET imdb_id = NULL, imdb_name = NULL, rating = NULL, votes = NULL, genres = NULL, plot = NULL,
                runtime = NULL, end_year = NULL, certificate = NULL, directors = NULL, cast_names = NULL,
                poster = NULL, backdrop = NULL, plot_fa = NULL, tmdb_done = 0, meta = 'notfound' WHERE id = ?1",
        [title_id],
    )?;
    drop(conn);
    for p in [poster, backdrop].into_iter().flatten() {
        let _ = std::fs::remove_file(st.posters.join(p));
    }
    Ok(())
}

#[tauri::command]
pub async fn poster_set_file(st: State<'_, AppState>, title_id: i64, path: String) -> AppResult<String> {
    let bytes = std::fs::read(&path).map_err(|_| AppError::invalid("فایل خوانده نشد"))?;
    save_poster_bytes(&st, title_id, &bytes)
}

#[derive(Clone, Serialize)]
struct MetaProgress {
    done: usize,
    total: usize,
    found: usize,
    name: String,
}

#[derive(Clone, Serialize)]
struct MetaDone {
    total: usize,
    found: usize,
    error: Option<String>,
}

/// Looks one title up on IMDb. Returns Ok(true) when a match was found.
async fn auto_match(st: &AppState, c: &reqwest::Client, id: i64, kind: &str, name: &str, year: Option<i64>) -> AppResult<bool> {
    let mut cands = imdb::search(c, name).await?;
    if let (true, Some(y)) = (cands.is_empty(), year) {
        cands = imdb::search(c, &format!("{name} {y}")).await?;
    }
    let Some(best) = imdb::best(&cands, kind, name, year).cloned() else {
        // IMDb only knows Latin names; TMDB also finds Persian ones.
        if let Some(key) = tmdb_key(st) {
            if let Ok(tc) = tmdb::search(c, &key, name).await {
                let pick = imdb::best(&tc, kind, name, year).cloned().or_else(|| {
                    tc.iter().find(|x| x.cast.as_deref().is_some_and(|o| parse::key_of(o) == parse::key_of(name)) && x.kind == kind).cloned()
                });
                if let Some((media, tid)) = pick.and_then(|p| tmdb::parse_id(&p.id)) {
                    if apply_tmdb(st, c, id, &media, tid, "ok").await.is_ok() {
                        return Ok(true);
                    }
                }
            }
        }
        st.conn().execute("UPDATE titles SET meta = 'notfound' WHERE id = ?1", [id])?;
        return Ok(false);
    };
    match apply_imdb(st, c, id, &best.id, best.image.as_deref(), "ok").await {
        Ok(()) => Ok(true),
        Err(e) if imdb::is_offline(&e) => Err(e),
        // Details failed but the search worked: keep what the search gave.
        Err(_) => {
            st.conn().execute(
                "UPDATE titles SET imdb_id = ?1, imdb_name = ?2, meta = 'ok', year = COALESCE(year, ?3) WHERE id = ?4",
                params![best.id, best.name, best.year, id],
            )?;
            if let Some(img) = &best.image {
                let _ = save_poster(st, c, id, img).await;
            }
            Ok(true)
        }
    }
}

/// Fetches IMDb data for titles that have none yet (or for every title when `all`), in the
/// background. Progress arrives as "meta-progress" events and the end as "meta-done".
#[tauri::command]
pub async fn meta_fetch(app: AppHandle, mode: String) -> AppResult<bool> {
    let all = mode == "all";
    let art_only = mode == "tmdb";
    if art_only && tmdb_key(&app.state::<AppState>()).is_none() {
        return Err(AppError::invalid("ابتدا کلید TMDB را در تنظیمات وارد کنید"));
    }
    let st = app.state::<AppState>();
    if st.fetching.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    st.cancel.store(false, Ordering::SeqCst);
    type Todo = (i64, String, String, Option<i64>, Option<String>);
    let todo: Vec<Todo> = {
        let conn = st.conn();
        let sql = if art_only {
            "SELECT id, kind, name, year, imdb_id FROM titles WHERE imdb_id IS NOT NULL AND tmdb_done = 0 ORDER BY added_at DESC"
        } else if all {
            "SELECT id, kind, name, year, imdb_id FROM titles WHERE meta != 'manual' ORDER BY added_at DESC"
        } else {
            "SELECT id, kind, name, year, imdb_id FROM titles WHERE meta = 'pending' ORDER BY added_at DESC"
        };
        let r = conn.prepare(sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>();
        match r {
            Ok(v) => v,
            Err(e) => {
                st.fetching.store(false, Ordering::SeqCst);
                return Err(e.into());
            }
        }
    };
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let total = todo.len();
        let mut found = 0;
        let mut error = None;
        match client_for(&st) {
            Err(e) => error = Some(e.to_string()),
            Ok(c) => {
                for (done, (id, kind, name, year, imdb_id)) in todo.into_iter().enumerate() {
                    if st.cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let _ = app.emit("meta-progress", MetaProgress { done, total, found, name: name.clone() });
                    // Refreshing a known title skips the search.
                    let r = match imdb_id {
                        Some(iid) if art_only => tmdb_art_only(&st, &c, id, &iid).await,
                        Some(iid) if all => apply_imdb(&st, &c, id, &iid, None, "ok").await.map(|_| true),
                        _ => auto_match(&st, &c, id, &kind, &name, year).await,
                    };
                    match r {
                        Ok(true) => found += 1,
                        Ok(false) => {}
                        Err(e) if imdb::is_offline(&e) => {
                            error = Some(e.to_string());
                            break;
                        }
                        Err(_) => {}
                    }
                }
            }
        }
        st.fetching.store(false, Ordering::SeqCst);
        let _ = app.emit("meta-done", MetaDone { total, found, error });
    });
    Ok(true)
}

/// Fetches only TMDB's pictures and Persian summary for a title that already has IMDb data.
async fn tmdb_art_only(st: &AppState, c: &reqwest::Client, id: i64, imdb_id: &str) -> AppResult<bool> {
    let key = tmdb_key(st).ok_or(AppError::NotFound)?;
    match tmdb::by_imdb(c, &key, imdb_id).await? {
        Some(a) => Ok(save_art(st, c, id, &a).await),
        None => {
            st.conn().execute("UPDATE titles SET tmdb_done = 1 WHERE id = ?1", [id])?;
            Ok(false)
        }
    }
}

#[tauri::command]
pub async fn meta_cancel(st: State<'_, AppState>) -> AppResult<()> {
    st.cancel.store(true, Ordering::SeqCst);
    Ok(())
}

// ---------- settings ----------

const SETTING_KEYS: &[&str] = &["proxy", "auto_meta", "tmdb_key", "lock_minutes"];

#[tauri::command]
pub async fn settings_get(st: State<'_, AppState>) -> AppResult<Value> {
    let conn = st.conn();
    let mut m = Map::new();
    for k in SETTING_KEYS {
        m.insert(k.to_string(), db::get_setting(&conn, k)?.map(Value::from).unwrap_or(Value::Null));
    }
    Ok(Value::Object(m))
}

#[tauri::command]
pub async fn settings_set(st: State<'_, AppState>, key: String, value: String) -> AppResult<()> {
    if !SETTING_KEYS.contains(&key.as_str()) {
        return Err(AppError::invalid("تنظیم ناشناخته"));
    }
    if key == "proxy" && !value.trim().is_empty() {
        imdb::client(Some(&value))?;
    }
    if key == "lock_minutes" {
        let m = value.trim().parse().map_err(|_| AppError::invalid("عدد درست نیست"))?;
        st.lock_minutes.store(m, Ordering::SeqCst);
    }
    db::set_setting(&st.conn(), &key, value.trim())
}

#[tauri::command]
pub async fn proxy_test(app: AppHandle, proxy: String) -> AppResult<usize> {
    let _ = app;
    let c = imdb::client(Some(&proxy))?;
    Ok(imdb::search(&c, "inception").await?.len())
}

#[tauri::command]
pub async fn tmdb_test(app: AppHandle, key: String) -> AppResult<bool> {
    let st = app.state::<AppState>();
    let c = client_for(&st)?;
    Ok(tmdb::by_imdb(&c, &key, "tt1375666").await?.is_some())
}

// ---------- hidden section ----------

const LOCK_KEY: &str = "lock_hash";

fn hash_password(password: &str) -> AppResult<String> {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
    if password.chars().count() < 4 {
        return Err(AppError::invalid("رمز باید دست‌کم ۴ نویسه باشد"));
    }
    let salt = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::invalid(format!("خطا در رمزنگاری: {e}")))
}

fn check_password(st: &AppState, password: &str) -> AppResult<bool> {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    let Some(hash) = db::get_setting(&st.conn(), LOCK_KEY)? else { return Ok(false) };
    let parsed = PasswordHash::new(&hash).map_err(|_| AppError::invalid("رمز ذخیره‌شده خراب است"))?;
    Ok(argon2::Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

#[derive(Serialize)]
pub struct LockStatus {
    has_password: bool,
    unlocked: bool,
}

#[tauri::command]
pub async fn lock_status(st: State<'_, AppState>) -> AppResult<LockStatus> {
    let has_password = db::get_setting(&st.conn(), LOCK_KEY)?.is_some();
    Ok(LockStatus { has_password, unlocked: st.is_unlocked() })
}

/// Sets the password the first time, or changes it (the old one is needed then).
#[tauri::command]
pub async fn lock_set_password(st: State<'_, AppState>, old: Option<String>, new: String) -> AppResult<()> {
    let has = db::get_setting(&st.conn(), LOCK_KEY)?.is_some();
    if has && !check_password(&st, old.as_deref().unwrap_or(""))? {
        return Err(AppError::invalid("رمز فعلی درست نیست"));
    }
    let hash = hash_password(&new)?;
    db::set_setting(&st.conn(), LOCK_KEY, &hash)?;
    st.set_unlocked(true);
    Ok(())
}

#[tauri::command]
pub async fn lock_unlock(st: State<'_, AppState>, password: String) -> AppResult<()> {
    if check_password(&st, &password)? {
        st.set_unlocked(true);
        Ok(())
    } else {
        Err(AppError::invalid("رمز درست نیست"))
    }
}

#[tauri::command]
pub async fn lock_lock(st: State<'_, AppState>) -> AppResult<()> {
    st.set_unlocked(false);
    Ok(())
}

/// Hiding needs a password to exist; showing again needs the section unlocked.
#[tauri::command]
pub async fn title_set_hidden(st: State<'_, AppState>, id: i64, hidden: bool) -> AppResult<()> {
    if db::get_setting(&st.conn(), LOCK_KEY)?.is_none() {
        return Err(AppError::invalid("ابتدا برای بخش مخفی رمز بگذارید"));
    }
    ensure_unlocked(&st)?;
    st.conn().execute("UPDATE titles SET hidden = ?1 WHERE id = ?2", params![hidden, id])?;
    Ok(())
}

#[tauri::command]
pub async fn open_imdb(app: AppHandle, imdb_id: String) -> AppResult<()> {
    let id = imdb::imdb_id_in(&imdb_id).ok_or(AppError::NotFound)?;
    app.opener()
        .open_url(format!("https://www.imdb.com/title/{id}/"), None::<&str>)
        .map_err(|e| AppError::invalid(e.to_string()))
}

#[tauri::command]
pub async fn stats(st: State<'_, AppState>) -> AppResult<Value> {
    let conn = st.conn();
    Ok(rows(
        &conn,
        "SELECT (SELECT COUNT(*) FROM titles WHERE kind = 'movie' AND hidden = 0) AS movies,
                (SELECT COUNT(*) FROM titles WHERE kind = 'series' AND hidden = 0) AS series,
                (SELECT COUNT(*) FROM files f JOIN titles t ON t.id = f.title_id WHERE t.hidden = 0) AS files,
                (SELECT COALESCE(SUM(f.size), 0) FROM files f JOIN titles t ON t.id = f.title_id WHERE t.hidden = 0) AS size,
                (SELECT COUNT(*) FROM titles WHERE meta = 'pending') AS pending,
                (SELECT COUNT(*) FROM titles WHERE meta = 'notfound' AND hidden = 0) AS notfound,
                (SELECT COUNT(*) FROM titles WHERE hidden = 1) AS hidden,
                (SELECT COUNT(*) FROM titles WHERE imdb_id IS NOT NULL AND tmdb_done = 0) AS no_tmdb",
        [],
    )?
    .pop()
    .unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        AppState {
            db: Mutex::new(db::open_in_memory()),
            posters: std::env::temp_dir().join("filmam-test-posters"),
            fetching: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            unlocked: Mutex::new(None),
            lock_minutes: AtomicU64::new(15),
        }
    }

    /// Checking the hidden-section lock while the database is held must not wait for it
    /// (that froze v0.3.0 and v0.3.1).
    #[test]
    fn lock_check_does_not_need_the_database() {
        let st = state();
        let _held = st.conn();
        assert!(!st.is_unlocked());
        st.set_unlocked(true);
        assert!(st.is_unlocked());
        st.lock_minutes.store(0, Ordering::SeqCst);
        assert!(st.is_unlocked());
    }
}
