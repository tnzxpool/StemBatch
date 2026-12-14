//! LRCLIB song matching and local text persistence.

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;
use unicode_casefold::UnicodeCaseFold;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Debug, Clone, PartialEq)]
pub struct LyricChoice {
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub instrumental: bool,
    pub source: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveStatus {
    AlreadyPresent,
    Instrumental,
    Saved { plain: bool, synced: bool },
}

pub const REVIEW_MISSING: &str =
    "Nessun testo LRCLIB con corrispondenza affidabile; aggiungere il testo manualmente.\n";
pub const REVIEW_RETRY_PREFIX: &str = "Recupero LRCLIB da riprovare:";
pub const REVIEW_INSTRUMENTAL: &str = "LRCLIB indica una registrazione strumentale.\n";

pub fn fetch_for_job(root: &Path, folder: &Path, job_id: &str, artist: &str,
                     title: &str, audio_seconds: f64) -> Result<(), String> {
    let handoff = crate::storage::within(
        root, &root.join(".runtime").join("vf-export").join(job_id).join("vf-handoff.json"),
    )?;
    // The exported report is immutable. A resumed job must reproduce it exactly.
    if handoff.is_file() {
        return Ok(());
    }
    fetch_to_folder(root, folder, artist, title, audio_seconds)
}

/// Central lookup for imported media and YouTube. Keep any local edits and let
/// the audio job complete when LRCLIB is unavailable.
fn fetch_to_folder(root: &Path, folder: &Path, artist: &str, title: &str,
                   audio_seconds: f64) -> Result<(), String> {
    let (root, folder) = checked_folder(root, folder)?;
    let review = crate::storage::within(&root, &folder.join("lyrics-review.txt"))?;
    let previous_review = match fs::read_to_string(&review) {
        Ok(value) => Some(value),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.to_string()),
    };
    let automatic_review = previous_review.as_deref().is_none_or(|value|
        value == REVIEW_MISSING || value == REVIEW_INSTRUMENTAL || value.starts_with(REVIEW_RETRY_PREFIX));
    let has_text = checked_existing(&root, &folder.join("lyrics.txt"))?
        || checked_existing(&root, &folder.join("lyrics.lrc"))?;
    let note = if has_text || source_complete(&root, &folder)? {
        None
    } else {
        match crate::http::lookup_lrclib(artist, title, audio_seconds) {
            Ok(Some(choice)) => match save_choice(&root, &folder, &choice) {
                Ok(SaveStatus::Instrumental) => Some(REVIEW_INSTRUMENTAL.into()),
                Ok(_) => None,
                Err(error) => Some(format!("{REVIEW_RETRY_PREFIX} {error}\n")),
            },
            Ok(None) => Some(REVIEW_MISSING.into()),
            Err(error) => Some(format!("{REVIEW_RETRY_PREFIX} {error}\n")),
        }
    };
    if automatic_review && note != previous_review {
        if let Some(note) = note {
            crate::storage::atomic_write(&root, &review, note.as_bytes())?;
        } else if previous_review.is_some() {
            fs::remove_file(&review).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn checked_folder(
    root: &Path,
    folder: &Path,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    if !folder.is_dir() || !folder.starts_with(&root) {
        return Err("Cartella testi fuori dal progetto".into());
    }
    Ok((root, folder))
}

fn checked_existing(root: &Path, path: &Path) -> Result<bool, String> {
    if fs::symlink_metadata(path).is_err() {
        return Ok(false);
    }
    if !path
        .canonicalize()
        .map_err(|error| error.to_string())?
        .starts_with(root)
    {
        return Err("Percorso testi fuori dal progetto".into());
    }
    Ok(true)
}

fn matches_existing(path: &Path, expected: Option<&String>, exists: bool) -> Result<bool, String> {
    if !exists {
        return Ok(true);
    }
    let Some(expected) = expected else {
        return Ok(false);
    };
    Ok(fs::read(path).map_err(|error| error.to_string())? == expected.as_bytes())
}

/// A durable source record is written last. Missing or damaged records mean a
/// previous attempt may need to be resumed, even if one text file exists.
pub fn source_complete(root: &Path, folder: &Path) -> Result<bool, String> {
    let (root, folder) = checked_folder(root, folder)?;
    let source = folder.join("lyrics-source.json");
    if !checked_existing(&root, &source)? {
        return Ok(false);
    }
    let raw = fs::read(&source).map_err(|error| error.to_string())?;
    let Ok(value) = serde_json::from_slice::<Value>(&raw) else {
        return Ok(false);
    };
    if value.get("provider").and_then(Value::as_str) != Some("LRCLIB") {
        return Ok(false);
    }
    if value.get("plain_saved").and_then(Value::as_bool) == Some(true)
        && !checked_existing(&root, &folder.join("lyrics.txt"))?
    {
        return Ok(false);
    }
    if value.get("sync_saved").and_then(Value::as_bool) == Some(true)
        && !checked_existing(&root, &folder.join("lyrics.lrc"))?
    {
        return Ok(false);
    }
    Ok(true)
}

fn store_new(path: &Path, content: &str) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(content.as_bytes())
        .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(())
}

/// Persist a chosen LRCLIB response in a pre-existing song folder. Existing
/// text is never replaced, and instrumental tracks get no invented lyrics.
pub fn save_choice(root: &Path, folder: &Path, choice: &LyricChoice) -> Result<SaveStatus, String> {
    let (root, folder) = checked_folder(root, folder)?;
    let plain = folder.join("lyrics.txt");
    let lrc = folder.join("lyrics.lrc");
    let source = folder.join("lyrics-source.json");
    let plain_exists = checked_existing(&root, &plain)?;
    let lrc_exists = checked_existing(&root, &lrc)?;
    let source_exists = checked_existing(&root, &source)?;
    if choice.instrumental {
        return Ok(if plain_exists || lrc_exists {
            SaveStatus::AlreadyPresent
        } else {
            SaveStatus::Instrumental
        });
    }
    let plain_content = choice
        .plain
        .as_ref()
        .map(|value| format!("{}\n", value.trim_end()));
    let synced_content = choice
        .synced
        .as_ref()
        .map(|value| format!("{}\n", value.trim_end()));
    let source_content =
        serde_json::to_string_pretty(&choice.source).map_err(|error| error.to_string())? + "\n";
    if !matches_existing(&plain, plain_content.as_ref(), plain_exists)?
        || !matches_existing(&lrc, synced_content.as_ref(), lrc_exists)?
    {
        return Ok(SaveStatus::AlreadyPresent);
    }
    if source_exists
        && fs::read(&source).map_err(|error| error.to_string())? != source_content.as_bytes()
    {
        return Err("lyrics-source.json esistente e diverso".into());
    }
    if !plain_exists {
        if let Some(content) = &plain_content {
            store_new(&plain, content)?;
        }
    }
    if !lrc_exists {
        if let Some(content) = &synced_content {
            store_new(&lrc, content)?;
        }
    }
    if !source_exists {
        store_new(&source, &source_content)?;
    }
    if plain_exists && (lrc_exists || synced_content.is_none()) && source_exists {
        Ok(SaveStatus::AlreadyPresent)
    } else {
        Ok(SaveStatus::Saved {
            plain: plain_content.is_some(),
            synced: synced_content.is_some(),
        })
    }
}

fn encode_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// URL to fetch with a fixed User-Agent and JSON Accept header.
pub fn search_url(artist: &str, title: &str) -> String {
    format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        encode_query(title),
        encode_query(artist)
    )
}

pub fn broad_search_url(artist: &str, title: &str) -> String {
    format!("https://lrclib.net/api/search?q={}", encode_query(&format!("{artist} {title}")))
}

pub(crate) fn title_search_url(title: &str) -> String {
    format!("https://lrclib.net/api/search?track_name={}", encode_query(title))
}

fn video_label(value: &str) -> bool {
    let label = normalized(value);
    matches!(label.as_str(),
        "official" | "official audio" | "official video" | "official music video"
        | "official lyric video" | "official lyrics video" | "music video" | "lyric video"
        | "lyrics video" | "lyrics" | "testo" | "video ufficiale" | "audio ufficiale"
        | "hd" | "4k" | "remaster" | "remastered")
        || label.split_once(' ').is_some_and(|(first, rest)| {
            let year = |value: &str| value.len() == 4 && value.bytes().all(|c| c.is_ascii_digit());
            (year(first) && matches!(rest, "remaster" | "remastered"))
                || (matches!(first, "remaster" | "remastered") && year(rest))
        })
}

/// Remove presentation labels only. Preserve qualifiers such as Live, Remix,
/// or Part II because they can identify different recordings or songs.
pub fn clean_title(value: &str) -> String {
    let decoded = html_escape::decode_html_entities(value);
    let mut title = decoded.trim();
    loop {
        let trailing_bracket = title.strip_suffix(')').and_then(|part| part.rsplit_once('('))
            .or_else(|| title.strip_suffix(']').and_then(|part| part.rsplit_once('[')));
        let stripped = trailing_bracket.filter(|(_, suffix)| video_label(suffix)).or_else(||
            [" - ", " – ", " — ", " | "].into_iter()
                .filter_map(|separator| title.rsplit_once(separator))
                .find(|(_, suffix)| video_label(suffix)));
        match stripped {
            Some((head, _)) if !head.trim().is_empty() => title = head.trim(),
            _ => break,
        }
    }
    title.to_owned()
}

pub fn clean_artist(value: &str) -> String {
    let decoded = html_escape::decode_html_entities(value);
    let artist = decoded.trim();
    if let Some((head, suffix)) = artist.rsplit_once(" - ") {
        if !head.trim().is_empty() && suffix.eq_ignore_ascii_case("Topic") {
            return head.trim().to_owned();
        }
    }
    artist.to_owned()
}

fn latin_letter(ch: char) -> bool {
    let cp = ch as u32;
    ch.is_alphabetic()
        && (ch.is_ascii_alphabetic()
            || (0x00c0..=0x024f).contains(&cp)
            || (0x1e00..=0x1eff).contains(&cp)
            || (0x2c60..=0x2c7f).contains(&cp)
            || (0xa720..=0xa7ff).contains(&cp)
            || (0xab30..=0xab6f).contains(&cp))
}

// Python checks Unicode character names for LATIN. These ranges cover common
// Latin scripts; uncommon Latin code points outside them remain a known gap.
fn normalized(value: &str) -> String {
    let mut result = String::new();
    let mut space = true;
    let mut last_latin = false;
    let folded: String = value.case_fold().collect::<String>().nfc().collect();
    for mut ch in folded.chars() {
        let first = ch.nfd().next().unwrap_or(ch);
        if latin_letter(first) {
            ch = first;
        }
        let mark = is_combining_mark(ch);
        if mark && last_latin {
            continue;
        }
        if ch.is_alphanumeric() || mark || ch == '_' {
            result.push(ch);
            space = false;
            if !mark {
                last_latin = latin_letter(ch);
            }
        } else if !space {
            result.push(' ');
            space = true;
            last_latin = false;
        }
    }
    result.trim_end().to_owned()
}

fn duration(item: &Value) -> Option<f64> {
    item.get("duration")
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn text(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
}

/// Extract words from timestamped LRC lines without treating metadata as lyrics.
/// Timing is discarded; this remains useful when the recording duration differs.
pub fn plain_from_lrc(lrc: &str) -> Option<String> {
    fn timestamp(value: &str) -> bool {
        let Some((minutes, seconds)) = value.split_once(':') else { return false; };
        if minutes.is_empty() || minutes.len() > 3 || !minutes.bytes().all(|c| c.is_ascii_digit()) { return false; }
        let (whole, fraction) = match seconds.split_once(['.', ':']) {
            Some((whole, fraction)) => (whole, Some(fraction)), None => (seconds, None),
        };
        whole.len() == 2 && whole.bytes().all(|c| c.is_ascii_digit()) &&
            whole.parse::<u8>().is_ok_and(|s| s < 60) && fraction.is_none_or(|f|
                !f.is_empty() && f.len() <= 3 && f.bytes().all(|c| c.is_ascii_digit()))
    }
    let mut lines = Vec::new();
    for line in lrc.lines() {
        let mut tail = line.trim_start();
        let mut found = false;
        while let Some(rest) = tail.strip_prefix('[') {
            let Some((tag, after)) = rest.split_once(']') else { break; };
            if !timestamp(tag.trim()) { break; }
            found = true; tail = after.trim_start();
        }
        if found && !tail.trim().is_empty() { lines.push(tail.trim_end()); }
    }
    if lines.is_empty() { None } else { Some(lines.join("\n")) }
}

/// Require a normalized title and a known artist. Rank editions of that song
/// by text availability, artist identity, duration and usable timing.
pub fn choose_response(
    response: &Value,
    artist: &str,
    title: &str,
    aliases: &[&str],
    audio_seconds: f64,
) -> Result<Option<LyricChoice>, String> {
    let rows = response.as_array().ok_or("Risposta LRCLIB non valida")?;
    let artists: Vec<_> = std::iter::once(artist)
        .chain(aliases.iter().copied())
        .map(|artist| normalized(&clean_artist(artist)))
        .collect();
    let wanted = normalized(&clean_title(title));
    if wanted.is_empty() || artists.iter().all(String::is_empty) { return Ok(None); }
    let mut best: Option<(LyricChoice, f64, f64)> = None;
    for row in rows {
        let Some(track) = row.get("trackName").and_then(Value::as_str) else {
            continue;
        };
        let Some(performer) = row.get("artistName").and_then(Value::as_str) else {
            continue;
        };
        if normalized(&clean_title(track)) != wanted { continue; }
        let performer = normalized(&clean_artist(performer));
        let Some(artist_match) = artists.iter().position(|candidate| candidate == &performer)
            else { continue; };
        let delta = duration(row).filter(|_| audio_seconds.is_finite() && audio_seconds > 0.0)
            .map(|seconds| (seconds - audio_seconds).abs());
        let close = delta.is_some_and(|delta| delta <= 8.0);
        let instrumental = row.get("instrumental").and_then(Value::as_bool) == Some(true);
        let synced_raw = text(row, "syncedLyrics");
        let synced_words = synced_raw.as_deref().and_then(plain_from_lrc);
        let synced = if !instrumental && close && synced_words.is_some() { synced_raw } else { None };
        let plain = if instrumental { None } else { text(row, "plainLyrics").or(synced_words) };
        if (instrumental && !close) || (!instrumental && plain.is_none()) {
            continue;
        }
        let distance = delta.unwrap_or(f64::INFINITY);
        let recording_score = if close { 20.0 - 2.0 * distance } else { 4.0 / (1.0 + distance) };
        let score = if instrumental { 0.0 } else { 100.0 } + recording_score
            + if artist_match == 0 { 4.0 } else { 0.0 }
            + if synced.is_some() { 2.0 } else { 0.0 };
        if best.as_ref().is_some_and(|(_, seen_score, seen_distance)|
            score < *seen_score || (score == *seen_score && distance >= *seen_distance)) {
            continue;
        }
        let source = json!({
            "provider": "LRCLIB", "record_id": row.get("id"),
            "track_name": row.get("trackName"), "artist_name": row.get("artistName"),
            "record_duration": row.get("duration"),
            "sync_duration_delta_seconds": delta.map(|delta| (delta * 100.0).round() / 100.0),
            "plain_saved": plain.is_some(),
            "sync_saved": synced.is_some()
        });
        best = Some((LyricChoice { plain, synced, instrumental, source }, score, distance));
    }
    Ok(best.map(|(choice, _, _)| choice))
}
