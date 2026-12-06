//! Subtitle files next to a video, turned into WebVTT for the built-in player.
//! Persian subtitles are often saved in Windows-1256, so text that is not UTF-8 is read as that.

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Subtitle {
    pub label: String,
    pub path: String,
    pub lang: String,
    pub vtt: String,
}

pub fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (t, _, _) = encoding_rs::UTF_16LE.decode(bytes);
        return t.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1256.decode(bytes).0.into_owned(),
    }
}

/// SRT → WebVTT: timestamps use a dot, and a header line is added.
pub fn srt_to_vtt(srt: &str) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for line in srt.replace("\r\n", "\n").replace('\r', "\n").lines() {
        if line.contains("-->") {
            out.push_str(&line.replace(',', "."));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// ASS/SSA dialogue lines → WebVTT (styles are dropped).
pub fn ass_to_vtt(ass: &str) -> String {
    let mut out = String::from("WEBVTT\n\n");
    let fix = |t: &str| -> Option<String> {
        // H:MM:SS.cc → HH:MM:SS.mmm
        let mut parts = t.trim().split(':');
        let (h, m, s) = (parts.next()?, parts.next()?, parts.next()?);
        let (sec, cs) = s.split_once('.').unwrap_or((s, "0"));
        Some(format!("{:02}:{:02}:{:02}.{:03}", h.parse::<u32>().ok()?, m.parse::<u32>().ok()?, sec.parse::<u32>().ok()?, cs.parse::<u32>().ok()? * 10))
    };
    for line in ass.lines() {
        let Some(rest) = line.strip_prefix("Dialogue:") else { continue };
        let fields: Vec<&str> = rest.splitn(10, ',').collect();
        if fields.len() < 10 {
            continue;
        }
        let (Some(a), Some(b)) = (fix(fields[1]), fix(fields[2])) else { continue };
        let mut text = String::new();
        let mut in_tag = false;
        for c in fields[9].chars() {
            match c {
                '{' => in_tag = true,
                '}' => in_tag = false,
                _ if !in_tag => text.push(c),
                _ => {}
            }
        }
        let text = text.replace("\\N", "\n").replace("\\n", "\n");
        out.push_str(&format!("{a} --> {b}\n{}\n\n", text.trim()));
    }
    out
}

/// Reads one subtitle file (SRT, VTT, ASS or SSA) and turns it into WebVTT.
pub fn load(p: &Path) -> Option<Subtitle> {
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    if !matches!(ext.as_str(), "srt" | "vtt" | "ass" | "ssa") {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    if bytes.len() > 5 * 1024 * 1024 {
        return None;
    }
    let text = decode(&bytes);
    let sstem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let lower = sstem.to_lowercase();
    let persian = lower.contains("fa") || lower.contains("per") || text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
    let vtt = match ext.as_str() {
        "vtt" => text,
        "srt" => srt_to_vtt(&text),
        _ => ass_to_vtt(&text),
    };
    Some(Subtitle {
        label: if persian { "فارسی".into() } else { "زیرنویس".into() },
        lang: if persian { "fa".into() } else { "en".into() },
        path: p.to_string_lossy().to_string(),
        vtt,
    })
}

/// Subtitle files whose names start with the video's name (or all of them if the video is
/// alone in its folder).
pub fn find(video: &Path) -> Vec<Subtitle> {
    let Some(dir) = video.parent() else { return Vec::new() };
    let stem = video.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut videos = 0;
    let mut cands = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        if crate::parse::VIDEO_EXTS.contains(&ext.as_str()) {
            videos += 1;
        } else if matches!(ext.as_str(), "srt" | "vtt" | "ass" | "ssa") {
            cands.push((p, ext));
        }
    }
    let mut out = Vec::new();
    for (p, _) in cands {
        let sstem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if !sstem.to_lowercase().starts_with(&stem) && videos > 1 {
            continue;
        }
        if let Some(mut sub) = load(&p) {
            let extra = sstem.get(stem.len()..).unwrap_or("").trim_matches(|c: char| c == '.' || c == '_' || c == '-' || c == ' ');
            if !extra.is_empty() && sstem.to_lowercase().starts_with(&stem) {
                sub.label = extra.to_string();
            }
            out.push(sub);
        }
    }
    // Persian first.
    out.sort_by_key(|s| s.lang != "fa");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_srt() {
        let v = srt_to_vtt("1\r\n00:00:01,500 --> 00:00:03,000\r\nسلام\r\n");
        assert!(v.starts_with("WEBVTT"));
        assert!(v.contains("00:00:01.500 --> 00:00:03.000\nسلام"));
    }

    #[test]
    fn converts_ass() {
        let v = ass_to_vtt("Dialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,{\\i1}Hello\\Nworld");
        assert!(v.contains("00:00:01.500 --> 00:00:03.000\nHello\nworld"));
    }

    #[test]
    fn decodes_windows_1256() {
        // "سلام" in Windows-1256
        assert_eq!(decode(&[0xD3, 0xE1, 0xC7, 0xE3]), "سلام");
    }
}
