//! IMDb lookups. None of these need a key, and they are not blocked for Iran:
//! - the search-suggestion feed finds a title and its poster;
//! - the public GraphQL API (the one imdb.com itself uses) gives rating, genres, plot, credits;
//! - if GraphQL fails, the JSON-LD block on the title page gives the same details.
//!
//! A proxy (for example a local VPN client on 127.0.0.1:10809) can be set in the settings;
//! otherwise the Windows proxy settings are used.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::parse::key_of;

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131 Safari/537.36";
const OFFLINE: &str = "اتصال به اینترنت برقرار نشد. اینترنت یا تنظیم پروکسی را بررسی کنید.";

pub fn client(proxy: Option<&str>) -> AppResult<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(UA);
    if let Some(p) = proxy.map(str::trim).filter(|p| !p.is_empty()) {
        let url = if p.contains("://") { p.to_string() } else { format!("http://{p}") };
        let proxy = reqwest::Proxy::all(&url).map_err(|_| AppError::invalid("آدرس پروکسی درست نیست"))?;
        b = b.proxy(proxy);
    }
    b.build().map_err(|e| AppError::invalid(e.to_string()))
}

/// True when the error means the internet (or the proxy) is not reachable at all.
pub fn is_offline(e: &AppError) -> bool {
    e.to_string() == OFFLINE
}

fn net_err(e: reqwest::Error) -> AppError {
    if e.is_timeout() || e.is_connect() {
        AppError::invalid(OFFLINE)
    } else {
        AppError::invalid(format!("خطای شبکه: {e}"))
    }
}

// ---------- search ----------

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub year: Option<i64>,
    /// "movie", "series" or "other".
    pub kind: String,
    pub image: Option<String>,
    pub cast: Option<String>,
}

#[derive(Deserialize)]
struct SuggestReply {
    #[serde(default)]
    d: Vec<SuggestItem>,
}

#[derive(Deserialize)]
struct SuggestItem {
    id: String,
    #[serde(default)]
    l: String,
    y: Option<i64>,
    qid: Option<String>,
    s: Option<String>,
    i: Option<SuggestImage>,
}

#[derive(Deserialize)]
struct SuggestImage {
    #[serde(rename = "imageUrl")]
    image_url: String,
}

/// Asks IMDb's image server for a copy of the poster `width` pixels wide.
pub fn sized(url: &str, width: u32) -> String {
    match url.find("._V1_") {
        Some(i) => format!("{}._V1_QL80_UX{width}_.jpg", &url[..i]),
        None => url.to_string(),
    }
}

fn suggest_url(q: &str) -> reqwest::Url {
    let first = q.chars().find(|c| c.is_ascii_alphanumeric()).unwrap_or('x');
    let mut url = reqwest::Url::parse("https://v3.sg.media-imdb.com/suggestion").unwrap();
    url.path_segments_mut()
        .unwrap()
        .pop_if_empty()
        .push(&first.to_string())
        .push(&format!("{q}.json"));
    url
}

pub async fn search(client: &reqwest::Client, query: &str) -> AppResult<Vec<Candidate>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    // A pasted IMDb link or id finds that title directly.
    if let Some(id) = imdb_id_in(&q) {
        let d = details(client, &id).await?;
        return Ok(vec![Candidate {
            id,
            name: d.name.clone(),
            year: d.year,
            kind: d.kind.clone(),
            image: d.image.clone(),
            cast: d.cast.clone(),
        }]);
    }
    let reply: SuggestReply = match client.get(suggest_url(&q)).send().await.map_err(net_err)? {
        // IMDb answers 404 when it has nothing for the query.
        r if r.status() == reqwest::StatusCode::NOT_FOUND => return Ok(Vec::new()),
        r => r.error_for_status().map_err(net_err)?.json().await.map_err(net_err)?,
    };
    Ok(reply
        .d
        .into_iter()
        .filter(|x| x.id.starts_with("tt"))
        .map(|x| Candidate {
            kind: kind_of(x.qid.as_deref().unwrap_or("")).into(),
            id: x.id,
            name: x.l,
            year: x.y,
            image: x.i.map(|i| sized(&i.image_url, 300)),
            cast: x.s,
        })
        .collect())
}

pub fn imdb_id_in(s: &str) -> Option<String> {
    s.match_indices("tt").find_map(|(i, _)| {
        let digits: String = s[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        (digits.len() >= 7).then(|| format!("tt{digits}"))
    })
}

fn kind_of(type_id: &str) -> &'static str {
    match type_id {
        "movie" | "tvMovie" | "video" | "short" | "tvSpecial" | "Movie" => "movie",
        "tvSeries" | "tvMiniSeries" | "TVSeries" => "series",
        _ => "other",
    }
}

/// Picks the result that best fits a title, or none if nothing fits well enough.
pub fn best<'a>(cands: &'a [Candidate], kind: &str, name: &str, year: Option<i64>) -> Option<&'a Candidate> {
    let key = key_of(name);
    cands
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut score = 0i64;
            if c.kind == kind {
                score += 3;
            } else if c.kind != "other" {
                score -= 2;
            } else {
                score -= 4;
            }
            if key_of(&c.name) == key {
                score += 3;
            }
            match (year, c.year) {
                (Some(a), Some(b)) if a == b => score += 3,
                (Some(a), Some(b)) if (a - b).abs() == 1 => score += 1,
                (Some(_), Some(_)) if kind == "movie" => score -= 2,
                _ => {}
            }
            // IMDb sorts by popularity: earlier results win ties.
            (score * 10 - i as i64, score, c)
        })
        .filter(|(_, s, _)| *s >= 3)
        .max_by_key(|(rank, _, _)| *rank)
        .map(|(_, _, c)| c)
}

// ---------- details ----------

#[derive(Debug, Clone, Default, Serialize)]
pub struct Details {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub year: Option<i64>,
    pub end_year: Option<i64>,
    pub rating: Option<f64>,
    pub votes: Option<i64>,
    pub genres: Vec<String>,
    pub plot: Option<String>,
    pub runtime: Option<i64>,
    pub certificate: Option<String>,
    pub directors: Option<String>,
    pub cast: Option<String>,
    pub image: Option<String>,
}

const GQL_MAIN: &str = r#"query ($id: ID!) { title(id: $id) {
  titleText { text }
  titleType { id }
  releaseYear { year endYear }
  ratingsSummary { aggregateRating voteCount }
  runtime { seconds }
  certificate { rating }
  genres { genres { text } }
  plot { plotText { plainText } }
  primaryImage { url }
} }"#;

const GQL_CREDITS: &str = r#"query ($id: ID!) { title(id: $id) {
  principalCredits { category { id } credits { name { nameText { text } } } }
} }"#;

async fn gql(client: &reqwest::Client, query: &str, id: &str) -> AppResult<Value> {
    let body = serde_json::json!({ "query": query, "variables": { "id": id } });
    let v: Value = client
        .post("https://api.graphql.imdb.com/")
        .header("content-type", "application/json")
        .header("x-imdb-client-name", "imdb-web-next")
        .json(&body)
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?
        .json()
        .await
        .map_err(net_err)?;
    match v.pointer("/data/title") {
        Some(t) if t.is_object() => Ok(t.clone()),
        _ => Err(AppError::invalid("پاسخ IMDb قابل خواندن نبود")),
    }
}

fn s(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr).and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}

fn i(v: &Value, ptr: &str) -> Option<i64> {
    v.pointer(ptr).and_then(|x| x.as_i64().or_else(|| x.as_str()?.parse().ok()))
}

fn f(v: &Value, ptr: &str) -> Option<f64> {
    v.pointer(ptr).and_then(|x| x.as_f64().or_else(|| x.as_str()?.parse().ok()))
}

pub fn from_graphql(id: &str, t: &Value, credits: Option<&Value>) -> Details {
    let mut d = Details {
        id: id.into(),
        name: s(t, "/titleText/text").unwrap_or_default(),
        kind: kind_of(&s(t, "/titleType/id").unwrap_or_default()).into(),
        year: i(t, "/releaseYear/year"),
        end_year: i(t, "/releaseYear/endYear"),
        rating: f(t, "/ratingsSummary/aggregateRating"),
        votes: i(t, "/ratingsSummary/voteCount"),
        genres: t
            .pointer("/genres/genres")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|g| s(g, "/text")).collect())
            .unwrap_or_default(),
        plot: s(t, "/plot/plotText/plainText"),
        runtime: i(t, "/runtime/seconds").map(|x| (x + 30) / 60),
        certificate: s(t, "/certificate/rating"),
        image: s(t, "/primaryImage/url"),
        ..Default::default()
    };
    if let Some(groups) = credits.and_then(|c| c.pointer("/principalCredits")).and_then(Value::as_array) {
        for g in groups {
            let names: Vec<String> = g
                .pointer("/credits")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|c| s(c, "/name/nameText/text")).take(6).collect())
                .unwrap_or_default();
            if names.is_empty() {
                continue;
            }
            match s(g, "/category/id").as_deref() {
                Some("director") if d.directors.is_none() => d.directors = Some(names.join("، ")),
                Some("creator") if d.directors.is_none() => d.directors = Some(names.join("، ")),
                Some("cast" | "actor" | "actress") if d.cast.is_none() => d.cast = Some(names.join("، ")),
                _ => {}
            }
        }
    }
    d
}

/// Reads the JSON-LD block of an IMDb title page.
pub fn from_page(id: &str, html: &str) -> Option<Details> {
    let start = html.find(r#"<script type="application/ld+json">"#)?;
    let rest = &html[start..];
    let json = &rest[rest.find('>')? + 1..rest.find("</script>")?];
    let v: Value = serde_json::from_str(json).ok()?;
    let names = |key: &str| -> Option<String> {
        let list: Vec<String> = match v.get(key)? {
            Value::Array(a) => a.iter().filter_map(|x| s(x, "/name")).take(6).collect(),
            x => s(x, "/name").into_iter().collect(),
        };
        (!list.is_empty()).then(|| list.join("، "))
    };
    let genres = match v.get("genre") {
        Some(Value::Array(a)) => a.iter().filter_map(|g| g.as_str().map(String::from)).collect(),
        Some(Value::String(g)) => vec![g.clone()],
        _ => Vec::new(),
    };
    let unescape = |t: String| t.replace("&apos;", "'").replace("&quot;", "\"").replace("&amp;", "&");
    Some(Details {
        id: id.into(),
        name: s(&v, "/name").map(unescape).unwrap_or_default(),
        kind: kind_of(&s(&v, "/@type").unwrap_or_default()).into(),
        year: s(&v, "/datePublished").and_then(|d| d.get(..4)?.parse().ok()),
        end_year: None,
        rating: f(&v, "/aggregateRating/ratingValue"),
        votes: i(&v, "/aggregateRating/ratingCount"),
        genres,
        plot: s(&v, "/description").map(unescape),
        runtime: s(&v, "/duration").and_then(|d| iso_minutes(&d)),
        certificate: s(&v, "/contentRating"),
        directors: names("director").or_else(|| names("creator")),
        cast: names("actor"),
        image: s(&v, "/image"),
    })
}

/// "PT2H28M" → 148.
fn iso_minutes(d: &str) -> Option<i64> {
    let t = d.strip_prefix("PT")?;
    let (mut total, mut num) = (0i64, String::new());
    for c in t.chars() {
        match c {
            '0'..='9' => num.push(c),
            'H' => total += std::mem::take(&mut num).parse::<i64>().ok()? * 60,
            'M' => total += std::mem::take(&mut num).parse::<i64>().ok()?,
            _ => num.clear(),
        }
    }
    (total > 0).then_some(total)
}

pub async fn details(client: &reqwest::Client, id: &str) -> AppResult<Details> {
    match gql(client, GQL_MAIN, id).await {
        Ok(t) => {
            let credits = gql(client, GQL_CREDITS, id).await.ok();
            let d = from_graphql(id, &t, credits.as_ref());
            if !d.name.is_empty() {
                return Ok(d);
            }
        }
        Err(e) if is_offline(&e) => return Err(e),
        Err(_) => {}
    }
    let html = client
        .get(format!("https://www.imdb.com/title/{id}/"))
        .header("accept-language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?
        .text()
        .await
        .map_err(net_err)?;
    from_page(id, &html).ok_or_else(|| AppError::invalid("اطلاعات این عنوان از IMDb خوانده نشد"))
}

// ---------- images ----------

/// The file extension for image bytes, or None if they are not an image.
pub fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'G', b'I', b'F', ..] => Some("gif"),
        _ => None,
    }
}

pub async fn download(client: &reqwest::Client, url: &str) -> AppResult<Vec<u8>> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::invalid("آدرس تصویر باید با http شروع شود"));
    }
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?
        .bytes()
        .await
        .map_err(net_err)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::invalid("تصویر خیلی بزرگ است"));
    }
    if image_ext(&bytes).is_none() {
        return Err(AppError::invalid("این آدرس تصویر نیست"));
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, year: i64, kind: &str) -> Candidate {
        Candidate { id: "tt1".into(), name: name.into(), year: Some(year), kind: kind.into(), image: None, cast: None }
    }

    #[test]
    fn picks_matching_kind_and_year() {
        let list = vec![c("Dune", 1984, "movie"), c("Dune", 2021, "movie"), c("Dune", 2000, "series")];
        assert_eq!(best(&list, "movie", "Dune", Some(2021)).unwrap().year, Some(2021));
        assert_eq!(best(&list, "series", "Dune", None).unwrap().year, Some(2000));
        assert!(best(&list, "movie", "Something Else", Some(1990)).is_none());
    }

    #[test]
    fn urls_and_ids() {
        assert_eq!(suggest_url("inside out 2").as_str(), "https://v3.sg.media-imdb.com/suggestion/i/inside%20out%202.json");
        assert_eq!(
            sized("https://m.media-amazon.com/images/M/MV5B@._V1_.jpg", 600),
            "https://m.media-amazon.com/images/M/MV5B@._V1_QL80_UX600_.jpg"
        );
        assert_eq!(imdb_id_in("https://www.imdb.com/title/tt1375666/?ref_=x").as_deref(), Some("tt1375666"));
        assert_eq!(imdb_id_in("matrix"), None);
        assert_eq!(iso_minutes("PT2H28M"), Some(148));
    }

    #[test]
    fn reads_graphql() {
        let t: Value = serde_json::from_str(
            r#"{"titleText":{"text":"Inception"},"titleType":{"id":"movie"},"releaseYear":{"year":2010,"endYear":null},
            "ratingsSummary":{"aggregateRating":8.8,"voteCount":2600000},"runtime":{"seconds":8880},
            "genres":{"genres":[{"text":"Action"},{"text":"Sci-Fi"}]},"plot":{"plotText":{"plainText":"A thief..."}}}"#,
        )
        .unwrap();
        let cr: Value = serde_json::from_str(
            r#"{"principalCredits":[{"category":{"id":"director"},"credits":[{"name":{"nameText":{"text":"Christopher Nolan"}}}]},
            {"category":{"id":"cast"},"credits":[{"name":{"nameText":{"text":"Leonardo DiCaprio"}}},{"name":{"nameText":{"text":"Elliot Page"}}}]}]}"#,
        )
        .unwrap();
        let d = from_graphql("tt1375666", &t, Some(&cr));
        assert_eq!((d.name.as_str(), d.kind.as_str(), d.year, d.rating, d.runtime), ("Inception", "movie", Some(2010), Some(8.8), Some(148)));
        assert_eq!(d.genres, vec!["Action", "Sci-Fi"]);
        assert_eq!(d.directors.as_deref(), Some("Christopher Nolan"));
        assert_eq!(d.cast.as_deref(), Some("Leonardo DiCaprio، Elliot Page"));
    }

    #[test]
    fn reads_page() {
        let html = r#"<html><script type="application/ld+json">{"@type":"TVSeries","name":"Dark","genre":["Crime","Drama"],
        "aggregateRating":{"ratingValue":8.7,"ratingCount":480000},"description":"A family saga",
        "datePublished":"2017-12-01","creator":[{"@type":"Organization","name":"Netflix"}],"actor":[{"name":"Louis Hofmann"}]}</script></html>"#;
        let d = from_page("tt5753856", html).unwrap();
        assert_eq!((d.kind.as_str(), d.year, d.rating), ("series", Some(2017), Some(8.7)));
        assert_eq!(d.cast.as_deref(), Some("Louis Hofmann"));
    }

    /// Talks to IMDb for real. Run with: cargo test live -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live() {
        let c = client(None).unwrap();
        let found = search(&c, "inception").await.unwrap();
        println!("{found:#?}");
        println!("{:#?}", details(&c, "tt1375666").await.unwrap());
    }
}
