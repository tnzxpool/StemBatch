//! Offline validation of the YouTube URLs accepted by StemBatch.
//! This module never follows redirects or makes network requests.

const VIDEO_HOSTS: &[&str] = &["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"];
const PLAYLIST_HOSTS: &[&str] = &[
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtu.be",
];

struct UrlParts<'a> {
    host: String,
    path: &'a str,
    query: &'a str,
}

fn parts(url: &str) -> Option<UrlParts<'_>> {
    let rest = url.strip_prefix("https://")?;
    if rest.contains('#') || rest.contains('\\') || rest.chars().any(char::is_whitespace) {
        return None;
    }
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains(['@', ':', '%']) || !authority.is_ascii() {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    let remainder = &rest[end..];
    let (path, query) = match remainder.split_once('?') {
        Some((path, query)) => (path, query),
        None => (remainder, ""),
    };
    Some(UrlParts { host, path, query })
}

fn decode_query_value(value: &str) -> Option<String> {
    let mut decoded = Vec::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hi = bytes.get(i + 1)?.to_ascii_lowercase();
                let lo = bytes.get(i + 2)?.to_ascii_lowercase();
                let hex = |b| match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    _ => None,
                };
                decoded.push(hex(hi)? * 16 + hex(lo)?);
                i += 3;
            }
            b'+' => {
                decoded.push(b' ');
                i += 1;
            }
            byte => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|field| field.split_once('='))
        .filter(|(name, value)| *name == key && !value.is_empty())
        .find_map(|(_, value)| decode_query_value(value))
}

fn valid_id(id: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn video_id(url: &str) -> Option<String> {
    if url.len() > 2048 { return None; }
    let parsed = parts(url)?;
    let id = if VIDEO_HOSTS.contains(&parsed.host.as_str()) {
        if parsed.path != "/watch" {
            let id = ["/shorts/", "/live/"].into_iter().find_map(|prefix| parsed.path.strip_prefix(prefix))?;
            return valid_id(id, 11, 11).then(|| id.to_owned());
        }
        let mut ids = Vec::new();
        for field in parsed.query.split('&') {
            let (name, value) = field.split_once('=').unwrap_or((field, ""));
            if decode_query_value(name).as_deref() == Some("v") {
                ids.push(decode_query_value(value)?);
            }
        }
        if ids.len() != 1 { return None; }
        ids.pop()?
    } else if parsed.host == "youtu.be" {
        if parsed.query.split('&').any(|field| {
            let name = field.split_once('=').map_or(field, |(name, _)| name);
            decode_query_value(name).as_deref() == Some("v")
        }) { return None; }
        parsed.path.strip_prefix('/')?.to_owned()
    } else {
        return None;
    };
    valid_id(&id, 11, 11).then_some(id)
}

/// One confirmed video, without playlist, time, or tracking parameters.
pub fn canonical_single_url(url: &str) -> Option<String> {
    let parsed = parts(url)?;
    if parsed.query.split('&').any(|item| {
        let name = item.split_once('=').map_or(item, |(name, _)| name);
        decode_query_value(name).as_deref() == Some("list")
    }) {
        return None;
    }
    let id = video_id(url)?;
    Some(format!("https://www.youtube.com/watch?v={id}"))
}

pub fn playlist_id(url: &str) -> Option<String> {
    if url.chars().count() > 2048 {
        return None;
    }
    let parsed = parts(url)?;
    if !PLAYLIST_HOSTS.contains(&parsed.host.as_str()) || (parsed.host=="youtu.be" && video_id(url).is_none()) {
        return None;
    }
    let id = query_value(parsed.query, "list")?;
    valid_id(&id, 2, 128).then_some(id)
}
