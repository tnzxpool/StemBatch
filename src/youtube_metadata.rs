//! Public YouTube metadata only. Results never start an acquisition job.
//!
//! The embedded page data and renderer shapes follow Telluride 51 (FrostWire
//! LLC, MIT), commit fb9abead916254a1d86c8179d23deabffd29cc87. See TELLURIDE-MIT.txt.

use crate::{telluride_adapter, text::validate_text, youtube, youtube_public};
use serde_json::{json, Value};
use std::{collections::HashSet, time::Duration};

const PAGE_LIMIT: u64 = 8 * 1024 * 1024;
const SEARCH_LIMIT: usize = 5;
const PLAYLIST_LIMIT: usize = 50;
const CONSENT_REQUIRED: &str = "YouTube richiede il consenso del browser per mostrare questa pagina.";
// Matches the AppUserModelID registered by VoiceFollowing's Windows launcher.
const EMBEDDER_REFERRER: &str = "https://voicefollowing.desktop/";

/// JSON with `videoId`, `youtubeUrl`, `title`, `author` and `durationSeconds`.
/// An unknown author is an empty string, and an unknown duration is null.
pub type Video = Value;

/// JSON with `playlistId`, `title`, `videos` and `truncated`.
pub type Playlist = Value;

/// Ordered video candidates for the user to confirm.
pub fn search(query: &str) -> Result<Vec<Video>, String> {
    let url = telluride_adapter::search_url(query)?;
    let data = listing_data(&public_page(&url, false)?)?;
    search_results(&data)
}

/// The first part of a public playlist, preserving order and repeated entries.
pub fn playlist(url: &str) -> Result<Playlist, String> {
    let id = youtube::playlist_id(url).ok_or("Collegamento playlist YouTube non valido.")?;
    let url = format!("https://www.youtube.com/playlist?list={id}");
    match public_page(&url, false) {
        Ok(page) => playlist_results(&listing_data(&page)?, &id),
        Err(error) if error == CONSENT_REQUIRED => {
            let url = format!("https://www.youtube.com/embed/videoseries?list={id}");
            let page = public_page(&url, true)?;
            embedded_playlist_results(&page, &id)
        }
        Err(error) => Err(error),
    }
}

/// Title and author for one explicit, public YouTube watch link.
pub fn video(url: &str) -> Result<Video, String> {
    let url = youtube::canonical_single_url(url).ok_or("Serve un solo collegamento video YouTube.")?;
    let id = youtube::video_id(&url).ok_or("Identificativo video YouTube non valido.")?;
    let data = youtube_public::watch_response(&public_page(&url, false)?)
        .ok_or("YouTube non ha fornito i dati pubblici del video.")?;
    video_details(&data, &id)
}

fn public_page(url: &str, embed: bool) -> Result<String, String> {
    let client = youtube_public::agent(Duration::from_secs(25));
    let mut request = client.get(url)
        .header("User-Agent", "VoiceFollowing/YouTube-public")
        .header("Accept", "text/html");
    if embed {
        request = request.header("Referer", EMBEDDER_REFERRER);
    }
    let mut response = request.call().map_err(|_| "Pagina YouTube non disponibile.")?;
    let consent_required = response.status().is_redirection()
        && response.headers().get("Location").and_then(|value| value.to_str().ok())
            .is_some_and(|location| location.starts_with("https://consent.youtube.com/"));
    if consent_required {
        return Err(CONSENT_REQUIRED.into());
    }
    if response.status() != 200 {
        return Err("Pagina YouTube non disponibile.".into());
    }
    response.body_mut().with_config().limit(PAGE_LIMIT).read_to_string()
        .map_err(|_| "Pagina YouTube non valida o troppo grande.".into())
}

fn listing_data(html: &str) -> Result<Value, String> {
    let data = html.split("ytInitialData").skip(1).find_map(|tail| {
        let tail = tail.strip_prefix("\"]").or_else(|| tail.strip_prefix("']")).unwrap_or(tail);
        youtube_public::json_object_at(tail.trim_start().strip_prefix('=')?)
    }).ok_or("YouTube non ha fornito l’elenco pubblico.")?;
    if data["alerts"].as_array().into_iter().flatten().any(|alert| alert["alertRenderer"]["type"] == "ERROR") {
        return Err("YouTube non rende disponibile questo elenco pubblico.".into());
    }
    Ok(data)
}

fn search_results(data: &Value) -> Result<Vec<Video>, String> {
    let primary = data.pointer("/contents/twoColumnSearchResultsRenderer/primaryContents")
        .ok_or("YouTube non ha restituito una pagina di ricerca riconoscibile.")?;
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    visit_listing(primary, &mut |key, entry| {
        if !matches!(key, "videoRenderer" | "lockupViewModel") || results.len() >= SEARCH_LIMIT {
            return;
        }
        let Some(video) = renderer_video(key, entry) else {
            return;
        };
        if seen.insert(video["videoId"].as_str().unwrap_or_default().to_owned()) {
            results.push(video);
        }
    });
    Ok(results)
}

fn playlist_results(data: &Value, id: &str) -> Result<Playlist, String> {
    let privacy = data.pointer("/header/playlistHeaderRenderer/privacy").and_then(Value::as_str);
    if privacy == Some("PRIVATE") {
        return Err("YouTube non rende disponibile questo elenco pubblico.".into());
    }
    let title = [
        "/metadata/playlistMetadataRenderer/title",
        "/header/playlistHeaderRenderer/title",
        "/header/pageHeaderRenderer/pageTitle",
    ].into_iter()
        .find_map(|path| data.pointer(path).and_then(text))
        .ok_or("YouTube non ha fornito il titolo della playlist pubblica.")?;
    let tabs = data.pointer("/contents/twoColumnBrowseResultsRenderer/tabs").and_then(Value::as_array)
        .ok_or("YouTube non ha restituito una pagina di playlist riconoscibile.")?;
    let tab = tabs.iter().map(|tab| &tab["tabRenderer"])
        .find(|tab| tab["selected"] == true)
        .or_else(|| (tabs.len() == 1).then(|| &tabs[0]["tabRenderer"]))
        .ok_or("YouTube non ha restituito i contenuti della playlist pubblica.")?;

    let mut videos = Vec::new();
    let mut truncated = false;
    let mut found = false;
    visit_listing(&tab["content"], &mut |key, list| {
        if key != "playlistVideoListRenderer" {
            return;
        }
        let Some(items) = list["contents"].as_array() else {
            return;
        };
        found = true;
        for item in items {
            truncated |= item.get("continuationItemRenderer").is_some();
            let Some(entry) = item.get("playlistVideoRenderer") else { continue; };
            if let Some(video) = renderer_video("playlistVideoRenderer", entry) {
                if videos.len() < PLAYLIST_LIMIT {
                    videos.push(video);
                } else {
                    truncated = true;
                }
            }
        }
    });
    if !found {
        return Err("YouTube non ha restituito i contenuti della playlist pubblica.".into());
    }
    Ok(json!({"playlistId": id, "title": title, "videos": videos, "truncated": truncated}))
}

fn embedded_playlist_results(html: &str, id: &str) -> Result<Playlist, String> {
    let data: Value = html.split("\"embedded_player_response\"").skip(1).find_map(|tail| {
        let value = tail.trim_start().strip_prefix(':')?.trim_start();
        let response = serde_json::Deserializer::from_str(value)
            .into_iter::<String>().next()?.ok()?;
        serde_json::from_str(&response).ok()
    }).ok_or("YouTube non ha fornito i dati della playlist nel lettore incorporato.")?;
    if data.pointer("/previewPlayabilityStatus/status").and_then(Value::as_str) != Some("OK") {
        return Err("YouTube non rende disponibile questa playlist nel lettore incorporato.".into());
    }
    let panel = data.pointer("/embedPreview/thumbnailPreviewRenderer/playlist/playlistPanelRenderer")
        .filter(|panel| panel["playlistId"] == id)
        .ok_or("YouTube non ha fornito la playlist richiesta nel lettore incorporato.")?;
    let title = text(&panel["titleText"]).or_else(|| text(&panel["title"]))
        .ok_or("YouTube non ha fornito il titolo della playlist.")?;
    let items = panel["contents"].as_array()
        .ok_or("YouTube non ha restituito i contenuti della playlist.")?;
    let rows = items.iter().filter_map(|item| item.get("playlistPanelVideoRenderer"));
    let announced_total = positive_number(&panel["totalVideos"]);
    let videos = rows.clone().filter_map(|entry| renderer_video("playlistPanelVideoRenderer", entry))
        .take(PLAYLIST_LIMIT + 1).collect::<Vec<_>>();
    let truncated = videos.len() > PLAYLIST_LIMIT
        || announced_total.is_some_and(|total| total > rows.count() as u64)
        || items.iter().any(|item| item.get("continuationItemRenderer").is_some())
        || panel["continuations"].as_array().is_some_and(|items| !items.is_empty());
    let videos = videos.into_iter().take(PLAYLIST_LIMIT).collect::<Vec<_>>();
    Ok(json!({"playlistId": id, "title": title, "videos": videos, "truncated": truncated}))
}

fn visit_listing(node: &Value, visit: &mut impl FnMut(&str, &Value)) {
    match node {
        Value::Array(items) => {
            for item in items { visit_listing(item, visit); }
        }
        Value::Object(map) => {
            for (key, value) in map {
                match key.as_str() {
                    "videoRenderer" | "lockupViewModel" | "playlistVideoListRenderer" => visit(key, value),
                    "shelfRenderer" | "reelShelfRenderer" | "horizontalCardListRenderer" => {},
                    _ => visit_listing(value, visit),
                }
            }
        }
        _ => {},
    }
}

fn renderer_video(key: &str, entry: &Value) -> Option<Video> {
    if entry["isPlayable"] == false || entry["isPrivate"] == true || entry.get("upcomingEventData").is_some() {
        return None;
    }
    if key == "lockupViewModel" {
        if entry["contentType"] != "LOCKUP_CONTENT_TYPE_VIDEO" { return None; }
        let id = entry["contentId"].as_str()?;
        let title = text(entry.pointer("/metadata/lockupMetadataViewModel/title/content")?)?;
        let author = entry.pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content").and_then(text);
        let duration = entry.pointer("/contentImage/thumbnailViewModel/overlays")
            .and_then(Value::as_array).into_iter().flatten()
            .flat_map(|overlay| ["/thumbnailBottomOverlayViewModel/badges", "/thumbnailOverlayBadgeViewModel/thumbnailBadges"].into_iter()
                .filter_map(move |path| overlay.pointer(path).and_then(Value::as_array)).flatten())
            .find_map(|badge| clock_text(badge.pointer("/thumbnailBadgeViewModel/text")?));
        return video_value(id, title, author, duration);
    }

    let overlays = entry["thumbnailOverlays"].as_array().into_iter().flatten();
    if overlays.clone().any(|overlay| matches!(overlay["thumbnailOverlayTimeStatusRenderer"]["style"].as_str(), Some("LIVE" | "UPCOMING"))) {
        return None;
    }
    let id = entry["videoId"].as_str()?;
    let title = text(&entry["title"])?;
    let author = ["ownerText", "shortBylineText", "longBylineText"].into_iter()
        .find_map(|key| text(&entry[key]));
    let duration = positive_number(&entry["lengthSeconds"])
        .or_else(|| clock_text(&entry["lengthText"]))
        .or_else(|| overlays.filter_map(|overlay| overlay.pointer("/thumbnailOverlayTimeStatusRenderer/text")).find_map(clock_text));
    video_value(id, title, author, duration)
}

fn video_details(data: &Value, id: &str) -> Result<Video, String> {
    let details = &data["videoDetails"];
    let status = &data["playabilityStatus"];
    if details["videoId"] != id || status["status"] != "OK"
        || status.get("desktopLegacyAgeGateReason").is_some()
        || details["isPrivate"] == true || details["isLive"] == true || details["isUpcoming"] == true
        || data.pointer("/microformat/playerMicroformatRenderer/isUnlisted").and_then(Value::as_bool) == Some(true)
    {
        return Err("YouTube non rende disponibili i dati di questo video pubblico.".into());
    }
    let title = text(&details["title"]).ok_or("YouTube non ha fornito il titolo pubblico del video.")?;
    video_value(id, title, text(&details["author"]), positive_number(&details["lengthSeconds"]))
        .ok_or_else(|| "Identificativo video YouTube non valido.".into())
}

fn video_value(id: &str, title: String, author: Option<String>, duration: Option<u64>) -> Option<Video> {
    let url = format!("https://www.youtube.com/watch?v={id}");
    if youtube::video_id(&url).as_deref() != Some(id) { return None; }
    Some(json!({"videoId": id, "youtubeUrl": url, "title": title,
        "author": author.unwrap_or_default(), "durationSeconds": duration}))
}

fn text(value: &Value) -> Option<String> {
    let value = value.as_str().or_else(|| value["simpleText"].as_str()).map(str::to_owned)
        .or_else(|| value["runs"].as_array().map(|runs| {
            runs.iter().filter_map(|run| run["text"].as_str()).collect::<String>()
        }))?;
    let value = value.trim();
    if value.is_empty() || validate_text(value, 500, false).is_err() { return None; }
    Some(value.to_owned())
}

fn positive_number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok()).filter(|seconds| *seconds > 0)
}

fn clock_text(value: &Value) -> Option<u64> {
    let value = text(value)?;
    let pieces: Vec<_> = value.split(':').collect();
    if !(2..=3).contains(&pieces.len()) || pieces.iter().any(|piece| {
        piece.is_empty() || piece.len() > 3 || !piece.bytes().all(|byte| byte.is_ascii_digit())
    }) { return None; }
    let mut seconds = 0;
    for (index, piece) in pieces.into_iter().enumerate() {
        let unit: u64 = piece.parse().ok()?;
        if index > 0 && unit >= 60 { return None; }
        seconds = seconds * 60 + unit;
    }
    (seconds > 0).then_some(seconds)
}
