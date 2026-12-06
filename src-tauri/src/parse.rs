//! Works out what a video file is from its name and the folders around it:
//! movie or series episode, title, year, season/episode, quality, dubbed or subtitled.

use std::sync::LazyLock;

use regex::Regex;

pub const VIDEO_EXTS: &[&str] = &[
    "mkv", "mp4", "avi", "m4v", "mov", "wmv", "flv", "webm", "ts", "m2ts", "mpg", "mpeg", "vob",
    "3gp",
];
pub const SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "idx", "sup"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Movie,
    Series,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Series => "series",
        }
    }
    #[allow(dead_code)]
    pub fn parse(s: &str) -> Kind {
        if s == "series" {
            Kind::Series
        } else {
            Kind::Movie
        }
    }
}

/// What the person said a library folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    Auto,
    Movie,
    Series,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub kind: Kind,
    pub name: String,
    pub year: Option<i64>,
    pub season: Option<i64>,
    pub episode: Option<i64>,
    pub episode_end: Option<i64>,
    pub quality: Option<String>,
    pub dubbed: bool,
    pub subbed: bool,
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}

// Episode markers. Each has the season in group "s" (optional) and episode in "e", "e2".
re!(RE_SXE, r"(?i)\bS(?P<s>\d{1,2})\s?E(?P<e>\d{1,3})(?:\s?-?\s?E(?P<e2>\d{1,3}))?\b");
re!(RE_NXN, r"(?i)\b(?P<s>\d{1,2})x(?P<e>\d{2,3})\b");
re!(RE_EP, r"(?i)\b(?:E|EP|Episode|Part)\s?(?P<e>\d{1,3})\b");
re!(RE_FA_EP, r"قسمت\s*(?:ی|های)?\s*(?P<e>\d{1,3})");
re!(RE_SEASON_ONLY, r"(?i)\b(?:S|Season|Se)\s?(?P<s>\d{1,2})\b|فصل\s*(?:ی)?\s*(?P<fs>\d{1,2})");
re!(RE_YEAR, r"\b(?P<y>19[2-9]\d|20[0-4]\d)\b");
re!(RE_TRAILING_NUM, r"(?:^|\s)(?P<e>\d{1,3})$");
re!(RE_BRACKETS, r"\[[^\]]*\]|\{[^}]*\}|【[^】]*】");
re!(RE_DOMAIN, r"(?i)(?:www\.)?[a-z0-9-]+\.(?:com|ir|net|org|info|xyz|site|me|co|tv|cc|in|io|top)\b");
re!(RE_SPACES, r"\s+");
// Long numbers that download sites put before the name ("1721587Inside.Out.2").
re!(RE_LEAD_ID, r"^\s*\d{5,}[\s._-]*");

/// Words that end a title: quality, source, codec and release noise.
const STOP_WORDS: &[&str] = &[
    "480p", "576p", "720p", "1080p", "1080i", "2160p", "4k", "uhd", "bluray", "blu-ray", "brrip",
    "bdrip", "bd", "webdl", "web-dl", "webrip", "web", "hdtv", "dvdrip", "dvd", "hdrip", "hdcam",
    "cam", "x264", "x265", "h264", "h265", "hevc", "avc", "10bit", "8bit", "aac", "ac3", "dts",
    "ddp5", "dd5", "hdr", "remux", "proper", "repack", "extended", "unrated", "imax", "nf", "amzn",
    "dsnp", "hmax", "atvp", "pahe", "yify", "yts", "rarbg", "psa", "galaxyrg", "internal",
    "limited", "dubbed", "dub", "dual", "duble", "dooble", "doble", "softsub", "hardsub", "subbed",
    "sub", "subs", "persiansub", "farsisub", "persub", "farsi", "persian", "censored", "uncensored",
    "دوبله", "زیرنویس", "سانسور", "بدون", "کیفیت", "دانلود",
];

/// Site names that download sites put in file names.
const SITE_WORDS: &[&str] = &[
    "film2movie", "film2movie_ws", "film2media", "digimoviez", "digimovie", "zardfilm", "avamovie",
    "upmovies", "uptvs", "30nama", "mobomovies", "f2m", "cinemaplus", "golchindl", "bia2movies",
    "dlrozaneh", "irandoostan", "anime-list", "farsimovie", "hexdownload", "valamovie", "tinymoviez",
    "salamdl", "parsmovie", "moboreader", "film2serial", "almasmovie", "filmkio", "doostihaa",
];

const LEAD_WORDS: &[&str] = &[
    "سریال", "فیلم", "سینمایی", "انیمیشن", "مستند", "کارتون", "movie", "series", "film",
];

const DUB_WORDS: &[&str] = &["dubbed", "dub", "duble", "dooble", "doble", "dual", "2audio", "dualaudio", "دوبله", "دوبله‌فارسی"];
const SUB_WORDS: &[&str] = &[
    "softsub", "hardsub", "subbed", "sub", "subs", "persiansub", "farsisub", "persub", "subtitle",
    "subtitles", "زیرنویس",
];

pub fn latin_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32(c as u32 - '۰' as u32 + '0' as u32).unwrap(),
            '٠'..='٩' => char::from_u32(c as u32 - '٠' as u32 + '0' as u32).unwrap(),
            'ي' => 'ی',
            'ك' => 'ک',
            _ => c,
        })
        .collect()
}

/// Turns dots, underscores and brackets into spaces and drops site names.
fn spaced(raw: &str) -> String {
    let s = latin_digits(raw);
    let s = RE_LEAD_ID.replace(&s, "").into_owned();
    let s = RE_BRACKETS.replace_all(&s, " ");
    let s = RE_DOMAIN.replace_all(&s, " ");
    let s: String = s
        .chars()
        .map(|c| match c {
            '.' | '_' | '(' | ')' | '+' | ',' | '~' | '«' | '»' | '-' | '–' | '#' => ' ',
            '\u{200c}' => '\u{200c}',
            _ => c,
        })
        .collect();
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !SITE_WORDS.contains(&w.to_lowercase().as_str()))
        .collect();
    words.join(" ")
}

fn words_lower(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.to_lowercase()).collect()
}

/// Cuts `text` at the first stop word, year (not at the very start) or episode marker.
fn title_part(text: &str, cut_at: Option<usize>) -> (String, Option<i64>) {
    let head = &text[..cut_at.unwrap_or(text.len())];
    let mut year = None;
    let mut end = head.len();
    for m in RE_YEAR.captures_iter(head) {
        let whole = m.get(0).unwrap();
        // "1917" or "2012" alone is a title, not a year.
        if head[..whole.start()].trim().is_empty() {
            continue;
        }
        year = m["y"].parse().ok();
        end = whole.start();
        break;
    }
    if year.is_none() {
        if let Some(m) = RE_YEAR.captures(&text[cut_at.unwrap_or(text.len())..]) {
            year = m["y"].parse().ok();
        }
    }
    let mut out = Vec::new();
    for w in head[..end].split_whitespace() {
        let lw = w.to_lowercase();
        if STOP_WORDS.contains(&lw.as_str()) {
            break;
        }
        out.push(w);
    }
    while out
        .first()
        .is_some_and(|w| LEAD_WORDS.contains(&w.to_lowercase().as_str()))
    {
        out.remove(0);
    }
    (tidy(&out.join(" ")), year)
}

/// Trims leftovers and gives all-lowercase or all-uppercase Latin names a title case.
fn tidy(name: &str) -> String {
    let name = RE_SPACES.replace_all(name.trim_matches(|c: char| c == '-' || c.is_whitespace()), " ");
    let latin = name.chars().any(|c| c.is_ascii_alphabetic());
    let mixed = name.chars().any(|c| c.is_ascii_lowercase()) && name.chars().any(|c| c.is_ascii_uppercase());
    if latin && !mixed {
        name.split(' ')
            .map(|w| {
                let mut cs = w.chars();
                match cs.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        name.into_owned()
    }
}

/// The key that groups files of one title: lowercase letters and digits only.
pub fn key_of(name: &str) -> String {
    let lower = latin_digits(name).to_lowercase();
    let mut out = String::new();
    for c in lower.chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    let out = out.trim().to_string();
    out.strip_prefix("the ").map(String::from).unwrap_or(out)
}

pub fn quality_of(text: &str) -> Option<String> {
    let w = words_lower(text);
    if w.iter().any(|x| x == "2160p" || x == "4k" || x == "uhd") {
        return Some("4K".into());
    }
    ["1080p", "1080i", "720p", "576p", "480p", "360p"]
        .iter()
        .find(|q| w.iter().any(|x| x == *q))
        .map(|q| q.replace('i', "p"))
}

/// Dubbed and subtitled flags from the words of a name.
pub fn audio_flags(text: &str) -> (bool, bool) {
    let w = words_lower(text);
    let has = |list: &[&str]| w.iter().any(|x| list.contains(&x.as_str()));
    let mut dub = has(DUB_WORDS) || text.contains("دوبله");
    let mut sub = has(SUB_WORDS) || text.contains("زیرنویس");
    // "Farsi" / "Persian" alone usually means a Persian audio track; followed by "sub" it is a subtitle.
    for (i, x) in w.iter().enumerate() {
        if x == "farsi" || x == "persian" || x == "fa" && i > 0 {
            match w.get(i + 1).map(String::as_str) {
                Some("sub" | "subs" | "subbed" | "subtitle" | "softsub" | "hardsub") => sub = true,
                Some("dub" | "dubbed" | "audio" | "duble") => dub = true,
                _ if x != "fa" => dub = true,
                _ => {}
            }
        }
    }
    if text.to_lowercase().contains("hardsub") || text.to_lowercase().contains("softsub") {
        sub = true;
    }
    if text.to_lowercase().contains("dubbed") {
        dub = true;
    }
    (dub, sub)
}

fn season_from_folder(folder: &str) -> Option<i64> {
    let f = spaced(folder);
    if let Some(c) = RE_SEASON_ONLY.captures(&f) {
        let s = c.name("s").or_else(|| c.name("fs"))?;
        return s.as_str().parse().ok();
    }
    None
}

fn is_season_folder(folder: &str) -> bool {
    let f = spaced(folder);
    match RE_SEASON_ONLY.find(&f) {
        Some(m) => {
            let rest = format!("{} {}", &f[..m.start()], &f[m.end()..]);
            let (name, _) = title_part(&rest, None);
            name.is_empty()
        }
        None => false,
    }
}

/// `folders` are the folder names between the library root and the file, outermost first.
pub fn parse(stem: &str, folders: &[&str], hint: Hint) -> Parsed {
    let text = spaced(stem);
    let quality = quality_of(&text);
    let (dubbed, subbed) = audio_flags(&format!("{text} {}", folders.last().map(|f| spaced(f)).unwrap_or_default()));

    // Find an episode marker.
    let mut season = None;
    let mut episode = None;
    let mut episode_end = None;
    let mut cut = None;
    if hint != Hint::Movie {
        if let Some(c) = RE_SXE.captures(&text) {
            season = c["s"].parse().ok();
            episode = c["e"].parse().ok();
            episode_end = c.name("e2").and_then(|m| m.as_str().parse().ok());
            cut = Some(c.get(0).unwrap().start());
        } else if let Some(c) = RE_NXN.captures(&text).filter(|c| {
            // "1920x1080" is a resolution, not an episode.
            !c.get(0).unwrap().as_str().contains("1080")
        }) {
            season = c["s"].parse().ok();
            episode = c["e"].parse().ok();
            cut = Some(c.get(0).unwrap().start());
        } else if let Some(c) = RE_FA_EP.captures(&text).or_else(|| RE_EP.captures(&text)) {
            episode = c["e"].parse().ok();
            let start = c.get(0).unwrap().start();
            // A season marker just before it ("S02 E05", "فصل 2 قسمت 5") belongs to it too.
            let before = &text[..start];
            if let Some(sc) = RE_SEASON_ONLY.captures_iter(before).last() {
                season = sc.name("s").or_else(|| sc.name("fs")).and_then(|m| m.as_str().parse().ok());
                cut = Some(sc.get(0).unwrap().start());
            } else {
                cut = Some(start);
            }
        } else if hint == Hint::Series {
            let (name_only, _) = title_part(&text, None);
            if let Some(c) = RE_TRAILING_NUM.captures(&name_only) {
                episode = c["e"].parse().ok();
                let n = c.get(0).unwrap();
                let name = name_only[..n.start()].trim().to_string();
                cut = text.find(&c["e"]).filter(|_| !name.is_empty()).or(Some(0));
            }
        }
    }

    let (mut name, year) = title_part(&text, cut);
    let is_series = hint == Hint::Series || episode.is_some();

    // Season and name can come from folders: "Breaking Bad/Season 2/E05.mkv".
    if is_series && season.is_none() {
        season = folders.iter().rev().find_map(|f| season_from_folder(f));
    }
    let generic = matches!(
        key_of(&name).as_str(),
        "" | "movie" | "video" | "film" | "episode" | "فیلم" | "قسمت"
    );
    if generic || (is_series && name.chars().all(|c| c.is_ascii_digit() || c.is_whitespace())) {
        if let Some(folder) = folders.iter().rev().find(|f| !is_season_folder(f)) {
            let ft = spaced(folder);
            let fcut = RE_SXE.find(&ft).or_else(|| RE_SEASON_ONLY.find(&ft)).map(|m| m.start());
            let (fname, fyear) = title_part(&ft, fcut);
            if !fname.is_empty() {
                name = fname;
                return Parsed {
                    kind: if is_series { Kind::Series } else { Kind::Movie },
                    name,
                    year: year.or(fyear),
                    season: if is_series { season.or(Some(1)) } else { None },
                    episode,
                    episode_end,
                    quality,
                    dubbed,
                    subbed,
                };
            }
        }
    }
    if name.is_empty() {
        name = tidy(&text);
    }
    Parsed {
        kind: if is_series { Kind::Series } else { Kind::Movie },
        name,
        year,
        season: if is_series { season.or(Some(1)) } else { None },
        episode,
        episode_end,
        quality,
        dubbed,
        subbed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(stem: &str) -> Parsed {
        parse(stem, &[], Hint::Auto)
    }

    #[test]
    fn movies() {
        let x = p("Inception.2010.1080p.BluRay.x264.Farsi.Dubbed");
        assert_eq!((x.kind, x.name.as_str(), x.year), (Kind::Movie, "Inception", Some(2010)));
        assert_eq!(x.quality.as_deref(), Some("1080p"));
        assert!(x.dubbed && !x.subbed);

        let x = p("The.Godfather.1972.720p.SoftSub.Film2Movie_WS");
        assert_eq!((x.name.as_str(), x.year), ("The Godfather", Some(1972)));
        assert!(x.subbed && !x.dubbed);

        let x = p("1917.2019.720p.WEB-DL.Persian.Sub");
        assert_eq!((x.name.as_str(), x.year), ("1917", Some(2019)));
        assert!(x.subbed && !x.dubbed);

        let x = p("[DigiMoviez] Spider-Man No Way Home (2021) 1080p");
        assert_eq!((x.name.as_str(), x.year), ("Spider Man No Way Home", Some(2021)));

        let x = p("1721587Inside.Out.2.2024.1080p");
        assert_eq!((x.name.as_str(), x.year), ("Inside Out 2", Some(2024)));

        let x = p("فیلم سینمایی هزارپا دوبله");
        assert_eq!(x.name, "هزارپا");
    }

    #[test]
    fn episodes() {
        let x = p("Breaking.Bad.S02E05.720p.Dubbed");
        assert_eq!((x.kind, x.name.as_str(), x.season, x.episode), (Kind::Series, "Breaking Bad", Some(2), Some(5)));
        assert!(x.dubbed);

        let x = p("Friends 1x05 The One With");
        assert_eq!((x.name.as_str(), x.season, x.episode), ("Friends", Some(1), Some(5)));

        let x = p("Game.of.Thrones.S01.E01-E02.1080p");
        assert_eq!((x.name.as_str(), x.season, x.episode), ("Game of Thrones", Some(1), Some(1)));

        let x = p("سریال شهرزاد فصل ۲ قسمت ۱۲");
        assert_eq!((x.kind, x.name.as_str(), x.season, x.episode), (Kind::Series, "شهرزاد", Some(2), Some(12)));

        let x = p("The.Last.of.Us.S01E03.1080p.WEB-DL.SoftSub.DigiMoviez");
        assert_eq!((x.name.as_str(), x.episode), ("The Last of Us", Some(3)));
        assert!(x.subbed);
    }

    #[test]
    fn names_from_folders() {
        let x = parse("E05", &["Shahrzad", "Season 2"], Hint::Auto);
        assert_eq!((x.kind, x.name.as_str(), x.season, x.episode), (Kind::Series, "Shahrzad", Some(2), Some(5)));

        let x = parse("05", &["Paytakht"], Hint::Series);
        assert_eq!((x.name.as_str(), x.season, x.episode), ("Paytakht", Some(1), Some(5)));

        let x = parse("Paytakht 07 720p", &["Series"], Hint::Series);
        assert_eq!((x.name.as_str(), x.episode), ("Paytakht", Some(7)));

        let x = parse("movie", &["Interstellar (2014) Dubbed"], Hint::Auto);
        assert_eq!((x.kind, x.name.as_str(), x.year), (Kind::Movie, "Interstellar", Some(2014)));
        assert!(x.dubbed);

        let x = parse("Interstellar.S01E01", &[], Hint::Movie);
        assert_eq!(x.kind, Kind::Movie);
    }

    #[test]
    fn keys_group_spellings() {
        assert_eq!(key_of("The Last Of Us"), key_of("the.last.of us"));
        assert_eq!(key_of("شهرزاد"), "شهرزاد");
    }
}
