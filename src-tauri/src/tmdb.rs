//! TMDB (themoviedb.org): posters, wide backdrops and Persian plot summaries.
//! Needs a free API key (v3 key or v4 read access token) entered in the settings.

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::imdb::Candidate;

const API: &str = "https://api.themoviedb.org/3";
const IMG: &str = "https://image.tmdb.org/t/p";

#[derive(Debug, Clone, Default)]
pub struct Art {
    /// "movie" or "tv"
    pub media: String,
    pub id: i64,
    pub name: String,
    pub year: Option<i64>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub overview_fa: Option<String>,
    pub overview_en: Option<String>,
}

fn net_err(e: reqwest::Error) -> AppError {
    if e.is_timeout() || e.is_connect() {
        AppError::invalid("اتصال به TMDB برقرار نشد. اینترنت یا تنظیم پروکسی را بررسی کنید.")
    } else {
        AppError::invalid(format!("خطای TMDB: {e}"))
    }
}

async fn get(client: &reqwest::Client, key: &str, path: &str, query: &[(&str, &str)]) -> AppResult<Value> {
    let key = key.trim();
    let mut req = client.get(format!("{API}{path}")).query(query);
    // A v4 read access token is a long JWT; a v3 key is 32 hex characters.
    req = if key.starts_with("eyJ") { req.bearer_auth(key) } else { req.query(&[("api_key", key)]) };
    let resp = req.send().await.map_err(net_err)?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(AppError::invalid("کلید TMDB درست نیست"));
    }
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Value::Null);
    }
    resp.error_for_status().map_err(net_err)?.json().await.map_err(net_err)
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn year_of(v: &Value) -> Option<i64> {
    text(v, "release_date").or_else(|| text(v, "first_air_date")).and_then(|d| d.get(..4)?.parse().ok())
}

pub fn poster_url(path: &str) -> String {
    format!("{IMG}/w500{path}")
}

pub fn backdrop_url(path: &str) -> String {
    format!("{IMG}/w1280{path}")
}

fn art_from(media: &str, v: &Value) -> Art {
    Art {
        media: media.into(),
        id: v.get("id").and_then(Value::as_i64).unwrap_or(0),
        name: text(v, "title").or_else(|| text(v, "name")).unwrap_or_default(),
        year: year_of(v),
        poster: text(v, "poster_path"),
        backdrop: text(v, "backdrop_path"),
        overview_en: text(v, "overview"),
        overview_fa: None,
    }
}

/// Persian overview of a movie or series, when TMDB has a translation.
async fn overview_fa(client: &reqwest::Client, key: &str, media: &str, id: i64) -> Option<String> {
    let v = get(client, key, &format!("/{media}/{id}"), &[("language", "fa-IR")]).await.ok()?;
    text(&v, "overview")
}

/// Finds the TMDB entry of an IMDb title.
pub async fn by_imdb(client: &reqwest::Client, key: &str, imdb_id: &str) -> AppResult<Option<Art>> {
    let v = get(client, key, &format!("/find/{imdb_id}"), &[("external_source", "imdb_id"), ("language", "en-US")]).await?;
    let pick = |k: &str| v.get(k).and_then(Value::as_array).and_then(|a| a.first()).cloned();
    let art = match (pick("movie_results"), pick("tv_results")) {
        (Some(m), _) => art_from("movie", &m),
        (None, Some(t)) => art_from("tv", &t),
        _ => return Ok(None),
    };
    let mut art = art;
    art.overview_fa = overview_fa(client, key, &art.media, art.id).await;
    Ok(Some(art))
}

/// Searches TMDB by name (Persian names work too). Ids look like "tmdb:movie:27205".
pub async fn search(client: &reqwest::Client, key: &str, query: &str) -> AppResult<Vec<Candidate>> {
    let v = get(client, key, "/search/multi", &[("query", query), ("include_adult", "false"), ("language", "fa-IR")]).await?;
    Ok(v.get("results")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let media = x.get("media_type").and_then(Value::as_str)?;
                    if media != "movie" && media != "tv" {
                        return None;
                    }
                    let art = art_from(media, x);
                    // Search in Persian gives Persian names; keep the original name for matching too.
                    let original = text(x, "original_title").or_else(|| text(x, "original_name"));
                    Some(Candidate {
                        id: format!("tmdb:{media}:{}", art.id),
                        name: art.name.clone(),
                        year: art.year,
                        kind: if media == "tv" { "series" } else { "movie" }.into(),
                        image: art.poster.as_deref().map(|p| format!("{IMG}/w300{p}")),
                        cast: original.filter(|o| *o != art.name),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Details of a TMDB id from `search`, with its IMDb id when TMDB knows it.
pub async fn details(client: &reqwest::Client, key: &str, media: &str, id: i64) -> AppResult<(Art, Option<String>)> {
    let v = get(client, key, &format!("/{media}/{id}"), &[("language", "en-US"), ("append_to_response", "external_ids")]).await?;
    if v.is_null() {
        return Err(AppError::NotFound);
    }
    let mut art = art_from(media, &v);
    art.overview_fa = overview_fa(client, key, media, id).await;
    let imdb = v.pointer("/external_ids/imdb_id").and_then(Value::as_str).or_else(|| v.get("imdb_id").and_then(Value::as_str)).filter(|s| s.starts_with("tt")).map(String::from);
    Ok((art, imdb))
}

/// "tmdb:movie:123" → ("movie", 123)
pub fn parse_id(s: &str) -> Option<(String, i64)> {
    let mut parts = s.strip_prefix("tmdb:")?.split(':');
    let media = parts.next()?;
    let id = parts.next()?.parse().ok()?;
    matches!(media, "movie" | "tv").then(|| (media.to_string(), id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert_eq!(parse_id("tmdb:tv:1399"), Some(("tv".into(), 1399)));
        assert_eq!(parse_id("tt1375666"), None);
    }

    #[test]
    fn reads_results() {
        let v: Value = serde_json::from_str(r#"{"id":27205,"title":"Inception","release_date":"2010-07-15","poster_path":"/p.jpg","backdrop_path":"/b.jpg","overview":"x"}"#).unwrap();
        let a = art_from("movie", &v);
        assert_eq!((a.id, a.name.as_str(), a.year), (27205, "Inception", Some(2010)));
        assert_eq!(poster_url(a.poster.as_deref().unwrap()), "https://image.tmdb.org/t/p/w500/p.jpg");
    }
}
