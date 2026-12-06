mod db;
mod error;
mod imdb;
mod library;
mod parse;
mod scan;
mod subs;
mod tmdb;

use std::sync::atomic::AtomicBool;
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
            let conn = db::open(&dir.join("filmam.db"))?;
            app.manage(library::AppState {
                db: Mutex::new(conn),
                posters: dir.join("posters"),
                fetching: AtomicBool::new(false),
                cancel: AtomicBool::new(false),
                unlocked: AtomicBool::new(false),
            });
            library::allow_all_folders(app.handle());
            Ok(())
        })
        .register_uri_scheme_protocol("poster", |ctx, req| library::serve_poster(ctx.app_handle(), req.uri().path()))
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
