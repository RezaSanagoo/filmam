//! The Filmam player: mpv with the uosc interface, shipped next to the app (resources/mpv).
//! mpv decodes every common format (HEVC, AC3, DTS, E-AC3, TrueHD...), shows subtitle
//! tracks inside the file, and has menus for audio and subtitle tracks.
//!
//! Filmam starts mpv with a playlist (all episodes of a series), then follows it over mpv's
//! JSON IPC to save the position, mark watched files and notice when the window closes.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{AppError, AppResult};

/// Look and behaviour chosen in the settings page.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvPrefs {
    pub skip: u32,
    pub sub_size: u32,
    pub sub_color: String,
    pub sub_bg: u32,
    pub sub_pos: u32,
    /// "fa" prefers Persian (dubbed) audio, "orig" the original track.
    pub audio_lang: String,
    /// "fa", "en" or "none".
    pub sub_lang: String,
    pub fullscreen: bool,
    pub ui_lang: String,
}

#[derive(Default)]
pub struct PlayerState {
    pub child: Mutex<Option<Child>>,
}

/// mpv next to the app, or (for development on Linux) mpv on the PATH.
pub fn mpv_path(app: &AppHandle) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "mpv.exe" } else { "mpv" };
    if let Ok(dir) = app.path().resource_dir() {
        let p = dir.join("mpv").join(exe);
        if p.exists() {
            return Some(p);
        }
    }
    if cfg!(windows) {
        return None;
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(exe)).find(|p| p.exists()))
}

/// The Peyda fonts are copied to mpv/portable_config/fonts when the installer is built,
/// next to uosc's icon fonts.
pub const FONT_NAME: &str = "Peyda(FaNum)";

/// "#ffe066" + 45 % → "#73000000"-style mpv colours (#AARRGGBB).
fn mpv_color(hex: &str, alpha_pct: u32) -> String {
    let rgb = hex.trim_start_matches('#');
    let rgb = if rgb.len() == 6 && rgb.chars().all(|c| c.is_ascii_hexdigit()) { rgb } else { "FFFFFF" };
    format!("#{:02X}{}", (alpha_pct.min(100) * 255 / 100) as u8, rgb.to_uppercase())
}

/// The config file Filmam writes for mpv. Errors in a config file only print a warning, so
/// options that older mpv builds lack cannot stop playback.
pub fn config(p: &MpvPrefs) -> String {
    let alang = if p.audio_lang == "orig" { "" } else { "fa,fas,per,persian,farsi" };
    let slang = match p.sub_lang.as_str() {
        "en" => "en,eng,english",
        "none" => "",
        _ => "fa,fas,per,persian,farsi,en,eng",
    };
    let size = 46 * p.sub_size.clamp(40, 250) / 100;
    let mut c = format!(
        r##"# Written by Filmam on every play. Change the settings in Filmam instead.
hwdec=auto-safe
vo=gpu-next
keep-open=no
save-position-on-quit=no
force-window=immediate
autofit-larger=90%x90%
fullscreen={fs}
osc=no
osd-bar=no
border=no
title=${{media-title}} · Filmam
sub-auto=fuzzy
sub-codepage=cp1256
sub-font={font}
osd-font={font}
sub-font-size={size}
sub-color="{color}"
sub-border-color="#FF000000"
sub-outline-color="#FF000000"
sub-border-size=2.6
sub-shadow-offset=1
sub-pos={pos}
sub-ass-override=no
blend-subtitles=yes
alang={alang}
slang={slang}
sid={sid}
volume-max=150
screenshot-directory=~~desktop/
"##,
        fs = if p.fullscreen { "yes" } else { "no" },
        font = FONT_NAME,
        size = size,
        color = mpv_color(&p.sub_color, 100),
        pos = p.sub_pos.clamp(10, 100),
        sid = if p.sub_lang == "none" { "no" } else { "auto" },
    );
    if p.sub_bg > 0 {
        c.push_str(&format!("sub-border-style=opaque-box\nsub-back-color=\"{}\"\n", mpv_color("000000", p.sub_bg)));
    }
    c
}

/// Keys: Filmam's skip length on the arrows, X for double speed, A/C for the track menus.
pub fn input_conf(p: &MpvPrefs) -> String {
    let s = p.skip.clamp(1, 600);
    format!(
        "RIGHT seek {s} exact
LEFT seek -{s} exact
Shift+RIGHT seek {s5} exact
Shift+LEFT seek -{s5} exact
UP add volume 5
DOWN add volume -5
WHEEL_UP add volume 5
WHEEL_DOWN add volume -5
x cycle-values speed 2 1
X cycle-values speed 2 1
] add speed 0.25
[ add speed -0.25
BS set speed 1
a script-binding uosc/audio
c script-binding uosc/subtitles
v cycle sub-visibility
g add sub-delay -0.1
h add sub-delay 0.1
G add sub-scale -0.1
H add sub-scale 0.1
n playlist-next
p playlist-prev
f cycle fullscreen
MBTN_LEFT_DBL cycle fullscreen
ENTER cycle fullscreen
SPACE cycle pause
MBTN_RIGHT script-binding uosc/menu
m script-binding uosc/menu
ESC set fullscreen no
q quit
",
        s5 = s * 5
    )
}

/// uosc options: Persian or English labels, a slim timeline, chapters and seek thumbnails.
/// Passed as --script-opts-append=uosc-<key>=<value>.
pub fn uosc_opts(p: &MpvPrefs) -> String {
    format!(
        "timeline_style=line
timeline_line_width=2
timeline_size=46
progress=windowed
controls=menu,gap,subtitles,<has_many_audio>audio,<has_many_video>video,<has_many_edition>editions,<stream>stream-quality,gap,space,speed,space,shuffle,loop-playlist,loop-file,gap,prev,items,next,gap,fullscreen
top_bar=no-border
top_bar_title=yes
languages={lang}
font_scale=1.1
autoload=no
",
        lang = if p.ui_lang == "en" { "en" } else { "slang,en" }
    )
}

pub struct Launch {
    /// (file id, path, subtitle file chosen for it)
    pub files: Vec<(i64, String, Option<String>)>,
    pub start_index: usize,
    pub start_pos: f64,
}

fn ipc_name() -> String {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let pid = format!("{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    if cfg!(windows) {
        format!(r"\\.\pipe\filmam-mpv-{pid}")
    } else {
        std::env::temp_dir().join(format!("filmam-mpv-{pid}.sock")).to_string_lossy().to_string()
    }
}

/// Writes mpv's files to `<app data>/mpv` and starts it. Closes an mpv that is still open.
pub fn launch(app: &AppHandle, launch: Launch, prefs: &MpvPrefs) -> AppResult<()> {
    let mpv = mpv_path(app).ok_or_else(|| AppError::invalid("پخش‌کنندهٔ فیلمام (mpv) پیدا نشد"))?;
    let dir = app.path().app_data_dir().map_err(|e| AppError::invalid(e.to_string()))?.join("mpv");
    let io = |e: std::io::Error| AppError::invalid(e.to_string());
    std::fs::create_dir_all(&dir).map_err(io)?;
    std::fs::write(dir.join("filmam.conf"), config(prefs)).map_err(io)?;
    std::fs::write(dir.join("input.conf"), input_conf(prefs)).map_err(io)?;

    let st = app.state::<PlayerState>();
    if let Some(mut old) = st.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = old.kill();
        let _ = old.wait();
    }

    let ipc = ipc_name();
    let mut cmd = Command::new(&mpv);
    cmd.arg(format!("--include={}", dir.join("filmam.conf").display()))
        .arg(format!("--input-conf={}", dir.join("input.conf").display()))
        .args(uosc_opts(prefs).lines().map(|l| format!("--script-opts-append=uosc-{l}")))
        .arg(format!("--input-ipc-server={ipc}"))
        .arg(format!("--playlist-start={}", launch.start_index));
    for (i, (_, path, sub)) in launch.files.iter().enumerate() {
        let start = (i == launch.start_index && launch.start_pos > 5.0).then(|| format!("--start={:.1}", launch.start_pos));
        let sub = sub.as_ref().filter(|s| Path::new(s).exists()).map(|s| format!("--sub-file={s}"));
        if start.is_none() && sub.is_none() {
            cmd.arg(path);
        } else {
            cmd.arg("--{").args(start).args(sub).arg(path).arg("--}");
        }
    }
    crate::log!("mpv start: {} files, index {}, at {:.0}s", launch.files.len(), launch.start_index, launch.start_pos);
    let child = cmd.spawn().map_err(|e| AppError::invalid(format!("پخش نشد: {e}")))?;
    *st.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);

    let app2 = app.clone();
    let ids: Vec<i64> = launch.files.iter().map(|(id, _, _)| *id).collect();
    std::thread::spawn(move || follow(app2, ipc, ids, launch.start_index));
    Ok(())
}

trait Stream: std::io::Read + Write + Send {}
impl<T: std::io::Read + Write + Send> Stream for T {}

fn connect(name: &str) -> Option<(Box<dyn Stream>, Box<dyn std::io::Read + Send>)> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        #[cfg(windows)]
        {
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(name) {
                if let Ok(r) = f.try_clone() {
                    return Some((Box::new(f), Box::new(r)));
                }
            }
        }
        #[cfg(unix)]
        {
            if let Ok(s) = std::os::unix::net::UnixStream::connect(name) {
                if let Ok(r) = s.try_clone() {
                    return Some((Box::new(s), Box::new(r)));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    None
}

/// Follows mpv until it closes: saves the position of the file playing every few seconds,
/// and once more when the file changes or mpv exits.
fn follow(app: AppHandle, ipc: String, ids: Vec<i64>, start: usize) {
    let Some((mut w, r)) = connect(&ipc) else {
        crate::log!("mpv ipc: could not connect");
        let _ = app.emit("player-closed", ());
        return;
    };
    // All commands are sent before reading starts: on Windows one pipe handle cannot read and
    // write at the same time.
    for (n, prop) in ["time-pos", "duration", "playlist-pos"].iter().enumerate() {
        let _ = writeln!(w, r#"{{"command":["observe_property",{},"{prop}"]}}"#, n + 1);
    }
    let _ = w.flush();
    let mut cur = start;
    let (mut pos, mut dur) = (0.0f64, 0.0f64);
    let mut last_save = Instant::now();
    let save = |idx: usize, pos: f64, dur: f64| {
        if let (Some(id), true) = (ids.get(idx), dur > 0.0) {
            if let Err(e) = crate::library::save_progress(&app.state::<crate::library::AppState>(), *id, pos, dur) {
                crate::log!("mpv save failed: {e}");
            }
        }
    };
    for line in BufReader::new(r).lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if v["event"] == "property-change" {
            match v["name"].as_str() {
                Some("time-pos") => pos = v["data"].as_f64().unwrap_or(pos),
                Some("duration") => dur = v["data"].as_f64().unwrap_or(dur),
                Some("playlist-pos") => {
                    if let Some(n) = v["data"].as_i64().filter(|n| *n >= 0).map(|n| n as usize) {
                        if n != cur {
                            save(cur, pos, dur);
                            cur = n;
                            pos = 0.0;
                            dur = 0.0;
                        }
                    }
                }
                _ => {}
            }
            if last_save.elapsed() > Duration::from_secs(5) {
                save(cur, pos, dur);
                last_save = Instant::now();
            }
        } else if v["event"] == "end-file" && v["reason"] == "eof" {
            // Finished to the end: the position may lag a little behind.
            save(cur, dur.max(pos), dur);
        }
    }
    save(cur, pos, dur);
    crate::log!("mpv closed");
    let _ = app.emit("player-closed", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn prefs_pub() -> MpvPrefs {
        prefs()
    }

    fn prefs() -> MpvPrefs {
        MpvPrefs {
            skip: 10,
            sub_size: 100,
            sub_color: "#ffe066".into(),
            sub_bg: 40,
            sub_pos: 92,
            audio_lang: "fa".into(),
            sub_lang: "fa".into(),
            fullscreen: false,
            ui_lang: "fa".into(),
        }
    }

    #[test]
    fn colours() {
        assert_eq!(mpv_color("#ffe066", 100), "#FFFFE066");
        assert_eq!(mpv_color("#000000", 40), "#66000000");
        assert_eq!(mpv_color("bad", 100), "#FFFFFFFF");
    }

    #[test]
    fn config_files() {
        let c = config(&prefs());
        assert!(c.contains("alang=fa,"));
        assert!(c.contains("sub-font=Peyda(FaNum)"));
        assert!(c.contains("sub-pos=92"));
        let i = input_conf(&prefs());
        assert!(i.contains("RIGHT seek 10 exact") && i.contains("LEFT seek -10 exact"));
    }
}

#[cfg(test)]
mod manual {
    /// Writes the config files to /tmp/filmam-mpv for a run of a real mpv.
    #[test]
    #[ignore]
    fn write_conf() {
        let d = std::path::Path::new("/tmp/filmam-mpv");
        std::fs::create_dir_all(d).unwrap();
        let p = super::tests::prefs_pub();
        std::fs::write(d.join("filmam.conf"), super::config(&p)).unwrap();
        std::fs::write(d.join("input.conf"), super::input_conf(&p)).unwrap();
    }
}
