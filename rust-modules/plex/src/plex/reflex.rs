//! **Reflex: the lists on Plex's Discover pages**, and a server's own cards for the titles on them.
//!
//! The provider answers these pages only with an account token, so their shape is read tolerantly, in the
//! form every Plex answer has (`MediaContainer.Hub[].Metadata[]`): an entry that cannot be read costs that
//! entry, a page that cannot be read costs that page. The requests go out as the Watchlist's do
//! ([`AccountClient::watchlist_transport`](super::account::AccountClient::watchlist_transport)): the same
//! host, headers, size limit and dev-build gate. A log line names an endpoint and a status, no more.
use super::account::{discover, endpoint_shape};
use super::library::{guid_filter_path, GuidKind, GUIDS_PER_REQUEST};
use super::models::Metadata;
use super::watchlist::{WatchRequest, WatchTransport, WatchlistError};
use super::Client;
use serde_json::Value;

pub mod tmdb;

/// More lists than a page has ever needed; what is past it is left out.
const MOST_LISTS: usize = 24;
/// Lists named without their titles, each asked for on its own: at most this many a read.
const MOST_FOLLOWED: usize = 6;
/// Where the page is when the provider's root does not say.
const HOME: &str = "/hubs/sections/home";

/// Why a page or a list did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Trouble {
    SignedOut,
    Refused,
    Unreachable,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sort {
    Films,
    Shows,
    Both,
    Other,
}

/// One list as Plex sent it. `titles` are the films and shows on it, in its order.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlexList {
    pub title: String,
    /// Plex's own word for it, which no language setting changes.
    pub id: String,
    pub sort: Sort,
    /// Every entry it came with, those that are no film or show included.
    pub came: usize,
    pub titles: Vec<String>,
    pub trouble: Option<Trouble>,
}

/// One read: the lists, and the pages that did not come.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlexLists {
    pub lists: Vec<PlexList>,
    pub trouble: Vec<Trouble>,
}

fn trouble(error: &WatchlistError) -> Trouble {
    match error {
        WatchlistError::Unauthorized => Trouble::SignedOut,
        WatchlistError::Transport => Trouble::Unreachable,
        WatchlistError::Unreadable | WatchlistError::NotModified => Trouble::Unreadable,
        WatchlistError::Refused | WatchlistError::BadRequest | WatchlistError::NotFound | WatchlistError::Other(_) => Trouble::Refused,
    }
}

fn get(req: WatchTransport, path: &str) -> Result<Value, Trouble> {
    let url = format!("{}{path}", discover());
    let say = |what: &str| plx_base::eventlog::log(&format!("plex lists: {} {what}", endpoint_shape(&url)));
    match req(&WatchRequest { method: "GET", url: url.clone(), if_none_match: None }) {
        Ok(answer) if (200..300).contains(&answer.status) =>
            serde_json::from_slice(&answer.body).map_err(|_| { say("unreadable"); Trouble::Unreadable }),
        Ok(answer) => {
            say(&format!("HTTP {}", answer.status));
            Err(if answer.status == 401 { Trouble::SignedOut } else { Trouble::Refused })
        }
        Err(error) => { say("no answer"); Err(trouble(&error)) }
    }
}

fn text<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().find_map(|key| v.get(key)?.as_str().filter(|s| !s.trim().is_empty())).unwrap_or_default().trim()
}

fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// A path on the provider itself, whether it was sent as one or as a whole address; nothing else is asked.
fn own_path(key: &str) -> Option<&str> {
    let path = key.strip_prefix(discover().as_str()).unwrap_or(key);
    let plain = path.starts_with("/hubs/") || path.starts_with("/library/");
    (plain && !path.contains("..") && path.bytes().all(|b| b.is_ascii_graphic())).then_some(path)
}

/// The pages of lists the provider's root names: its own Trending page, then what it promotes.
fn pages(root: Option<&Value>) -> Vec<String> {
    let provider = root.and_then(|v| v.get("MediaProvider").or_else(|| v.get("MediaContainer")));
    let features = provider.map(|p| array(p, "Feature")).unwrap_or_default();
    let of = |kind: &'static str| features.iter().filter(move |f| text(f, &["type"]) == kind);
    let home = of("content").flat_map(|f| array(f, "Directory")).filter(|d| text(d, &["id"]) == "home")
        .flat_map(|d| array(d, "Pivot")).filter(|p| text(p, &["type"]) == "hub")
        .find_map(|p| own_path(text(p, &["key"]))).unwrap_or(HOME);
    let mut out = vec![home.to_owned()];
    out.extend(of("promoted").filter_map(|f| own_path(text(f, &["key"]))).map(str::to_owned).filter(|p| p != home).take(1));
    out
}

/// `plex://movie/<id>` or `plex://show/<id>` of an entry, the form a server's own titles carry.
fn guid_of(entry: &Value) -> Option<String> {
    let whole = |hex: &str| hex.len() == 24 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    let guid = text(entry, &["guid"]);
    if let Some((kind, hex)) = guid.strip_prefix("plex://").and_then(|rest| rest.split_once('/')) {
        return (matches!(kind, "movie" | "show") && whole(hex)).then(|| guid.to_owned());
    }
    let (kind, hex) = (text(entry, &["type"]), text(entry, &["ratingKey"]));
    (matches!(kind, "movie" | "show") && whole(hex)).then(|| format!("plex://{kind}/{hex}"))
}

fn entries(v: &Value) -> &[Value] {
    ["Metadata", "Video", "Directory"].iter().map(|key| array(v, key)).find(|found| !found.is_empty()).unwrap_or_default()
}

fn fill(list: &mut PlexList, found: &[Value]) {
    list.came = found.len();
    for entry in found {
        // some answers wrap each title: `{score, Metadata: {…}}`
        let entry = entry.get("Metadata").filter(|m| m.is_object()).unwrap_or(entry);
        if let Some(guid) = guid_of(entry).filter(|guid| !list.titles.contains(guid)) { list.titles.push(guid); }
    }
    let films = list.titles.iter().any(|guid| guid.starts_with("plex://movie/"));
    let shows = list.titles.iter().any(|guid| guid.starts_with("plex://show/"));
    list.sort = match (films, shows) {
        (true, true) => Sort::Both,
        (true, false) => Sort::Films,
        (false, true) => Sort::Shows,
        (false, false) => Sort::Other,
    };
}

/// Read the lists: the root, the page it names, what it promotes, and any list that came without titles.
pub fn read(req: WatchTransport) -> PlexLists {
    let mut out = PlexLists::default();
    let root = get(req, "/");
    if let Err(why @ (Trouble::SignedOut | Trouble::Unreachable)) = root {
        out.trouble.push(why);
        return out;
    }
    let mut followed = 0;
    for page in pages(root.as_ref().ok()) {
        let answer = get(req, &page).and_then(|body| {
            let hubs = body.get("MediaContainer").filter(|c| c.is_object()).ok_or(Trouble::Unreadable)?;
            // a page with neither lists nor a size is a shape this does not know
            if hubs.get("Hub").is_none() && hubs.get("size").is_none() { return Err(Trouble::Unreadable); }
            Ok(array(hubs, "Hub").to_vec())
        });
        let hubs = match answer {
            Ok(hubs) => hubs,
            Err(why) => { out.trouble.push(why); continue }
        };
        for hub in &hubs {
            let mut list = PlexList { title: text(hub, &["title"]).to_owned(), id: text(hub, &["hubIdentifier", "identifier", "id"]).to_owned(),
                sort: Sort::Other, came: 0, titles: Vec::new(), trouble: None };
            let known = out.lists.iter().any(|l| (&l.id, &l.title) == (&list.id, &list.title));
            if out.lists.len() == MOST_LISTS || known || (list.title.is_empty() && list.id.is_empty()) { continue; }
            let inline = entries(hub);
            match own_path(text(hub, &["key", "hubKey"])).filter(|_| inline.is_empty() && followed < MOST_FOLLOWED) {
                Some(path) => {
                    followed += 1;
                    match get(req, path) {
                        Ok(body) => fill(&mut list, entries(body.get("MediaContainer").unwrap_or(&Value::Null))),
                        Err(why) => list.trouble = Some(why),
                    }
                }
                None => fill(&mut list, inline),
            }
            out.lists.push(list);
        }
    }
    plx_base::eventlog::log(&format!("plex lists: {} lists, {} titles", out.lists.len(),
        out.lists.iter().map(|l| l.titles.len()).sum::<usize>()));
    out
}

impl Client {
    /// The cards this server has for `guids`, asked [`GUIDS_PER_REQUEST`] at a time, films and shows
    /// apart. `None` when a request had no answer, which is not "it has none".
    pub fn cards_of(&self, guids: &[String]) -> Option<Vec<Metadata>> {
        let mut found = Vec::new();
        for path in card_paths(guids) { found.extend(self.get_json(&path)?.metadata); }
        Some(found)
    }
}

fn card_paths(guids: &[String]) -> Vec<String> {
    [(GuidKind::Movie, "plex://movie/"), (GuidKind::Show, "plex://show/")].into_iter().flat_map(|(kind, form)| {
        let of: Vec<&String> = guids.iter().filter(|guid| guid.starts_with(form)).collect();
        of.chunks(GUIDS_PER_REQUEST).map(|chunk| guid_filter_path(kind, chunk)).collect::<Vec<_>>()
    }).collect()
}

#[cfg(test)]
#[path = "reflex/tests.rs"]
mod tests;
