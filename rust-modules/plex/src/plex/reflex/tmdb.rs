//! **Reflex: what is popular today, from TMDB**: the titles for Home's two Top 10 rows. The only thing this
//! app asks TMDB. The request says nothing of who asks: the build's own key, a page number, no more. A build
//! without a key asks nothing.
//!
//! This product uses the TMDB API but is not endorsed or certified by TMDB.
use super::Trouble;
use serde_json::Value;

/// A v4 read token, from the build's environment. Never in a log line.
const KEY: Option<&str> = option_env!("TMDB_KEY");
const HOST: &str = "https://api.themoviedb.org";
/// Of twenty titles each.
pub const PAGES: usize = 2;
const MOST_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shows,
    Films,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Popular {
    pub id: i64,
    /// What it is called here, and at home where that differs.
    pub names: Vec<String>,
    pub year: Option<i32>,
}

/// Where to ask, and with what. A practice build asks a stand-in and is given no real key.
fn source() -> Option<(String, String)> {
    if let Some(base) = plx_base::devtrig::read_trusted("tmdb") {
        return base.starts_with("http://127.0.0.1:").then(|| (base, "practice".to_owned()));
    }
    let key = KEY.map(str::trim).filter(|key| !key.is_empty() && key.bytes().all(|b| b.is_ascii_graphic()))?;
    Some((HOST.to_owned(), key.to_owned()))
}

pub fn has_key() -> bool {
    source().is_some()
}

fn path(kind: Kind, page: usize) -> String {
    format!("/3/trending/{}/day?page={page}", match kind { Kind::Shows => "tv", Kind::Films => "movie" })
}

/// The first [`PAGES`] pages of today's list, in its order. What came before a page that failed is kept.
pub fn popular(kind: Kind) -> Result<Vec<Popular>, Trouble> {
    let (base, key) = source().ok_or(Trouble::SignedOut)?;
    fetch(&base, &key, kind)
}

fn fetch(base: &str, key: &str, kind: Kind) -> Result<Vec<Popular>, Trouble> {
    let headers = [format!("Authorization: Bearer {key}"), "Accept: application/json".to_owned()];
    read(kind, |path| {
        let answer = plx_net::net::request_evidence(&format!("{base}{path}"), &headers, "GET", None, plx_net::net::API, false, Some(MOST_BYTES), None);
        match answer {
            Ok(answer) => Ok((answer.status, answer.body)),
            Err(failed) => failed.status.map(|status| (status, Vec::new())).ok_or(Trouble::Unreachable),
        }
    })
}

fn read(kind: Kind, mut get: impl FnMut(&str) -> Result<(u16, Vec<u8>), Trouble>) -> Result<Vec<Popular>, Trouble> {
    let mut out: Vec<Popular> = Vec::new();
    for page in 1..=PAGES {
        let titles = get(&path(kind, page)).and_then(|(status, body)| match status {
            200..=299 => serde_json::from_slice::<Value>(&body).ok().and_then(|v| v.get("results")?.as_array().cloned()).ok_or(Trouble::Unreadable),
            401 => Err(Trouble::SignedOut),
            _ => Err(Trouble::Refused),
        });
        match titles {
            Ok(titles) => for title in titles.iter().filter_map(title) {
                if out.iter().all(|known| known.id != title.id) { out.push(title); }
            },
            Err(why) => {
                plx_base::eventlog::log(&format!("top ten: page {page} did not come: {why:?}"));
                if out.is_empty() { return Err(why); }
                break;
            }
        }
    }
    Ok(out)
}

fn title(v: &Value) -> Option<Popular> {
    let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let mut names: Vec<String> = Vec::new();
    for name in ["name", "title", "original_name", "original_title"].into_iter().filter_map(text) {
        if names.iter().all(|known| known != name) { names.push(name.to_owned()); }
    }
    let year = ["first_air_date", "release_date"].into_iter().find_map(text).and_then(|date| date.get(..4)?.parse().ok());
    (!names.is_empty()).then_some(Popular { id: v.get("id")?.as_i64()?, names, year })
}

#[cfg(test)]
#[path = "tmdb_tests.rs"]
mod tests;
