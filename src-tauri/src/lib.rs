mod db;
mod error;
mod imdb;
mod library;
mod log;
mod parse;
mod player;
mod scan;
mod subs;
mod tmdb;

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Mutex;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            log::init(dir.join("filmam.log"));
            let conn = db::open(&dir.join("filmam.db"))?;
            let lock_minutes = db::get_setting(&conn, "lock_minutes").ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(15);
            app.manage(library::AppState {
                db: Mutex::new(conn),
                posters: dir.join("posters"),
                fetching: AtomicBool::new(false),
                cancel: AtomicBool::new(false),
                unlocked: Mutex::new(None),
                lock_minutes: AtomicU64::new(lock_minutes),
            });
            app.manage(player::PlayerState::default());
            library::allow_all_folders(app.handle());
            Ok(())
        })
        // Posters are read from disk on a worker thread so a page full of them never
        // holds up the window.
        .register_asynchronous_uri_scheme_protocol("poster", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            let path = req.uri().path().to_string();
            tauri::async_runtime::spawn_blocking(move || responder.respond(library::serve_poster(&app, &path)));
        })
        .invoke_handler(tauri::generate_handler![
            library::folders_list,
            library::folder_add,
            library::folder_remove,
            library::folder_set_hint,
            library::scan_all,
            library::titles_list,
            library::title_get,
            library::continue_list,
            library::title_set_favorite,
            library::title_set_watched,
            library::title_rename,
            library::title_set_kind,
            library::file_play_external,
            library::file_reveal,
            library::file_play_info,
            library::file_progress,
            library::file_play_mpv,
            library::mpv_available,
            library::file_set_watched,
            library::meta_search,
            library::meta_apply,
            library::meta_clear,
            library::meta_fetch,
            library::meta_cancel,
            library::poster_set_file,
            library::settings_get,
            library::settings_set,
            library::proxy_test,
            library::open_imdb,
            library::stats,
            library::subtitle_load,
            library::tmdb_test,
            library::lock_status,
            library::lock_set_password,
            library::lock_unlock,
            library::lock_lock,
            library::title_set_hidden,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Filmam");
}
