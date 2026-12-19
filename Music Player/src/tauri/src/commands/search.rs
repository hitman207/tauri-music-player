use crate::models::{Track, TrackSource};
use serde_json::Value;
use tauri;
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[tauri::command]
pub async fn search(query: String) -> Result<Vec<Track>, String> {
    search_youtube(&query).await
}

#[tauri::command]
pub async fn search_soundcloud(query: String) -> Result<Vec<Track>, String> {
    search_soundcloud_impl(&query).await
}

async fn search_youtube(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp").creation_flags(CREATE_NO_WINDOW)
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            &format!("ytsearch10:{}", query),
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            if let Some(track) = parse_youtube_result(&json) {
                tracks.push(track);
            }
        }
    }

    Ok(tracks)
}

async fn search_soundcloud_impl(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp").creation_flags(CREATE_NO_WINDOW)
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            &format!("scsearch10:{}", query),
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            if let Some(track) = parse_soundcloud_result(&json) {
                tracks.push(track);
            }
        }
    }

    Ok(tracks)
}

fn pick_thumbnail(json: &Value, soundcloud: bool) -> Option<String> {
    let thumbnails = json.get("thumbnails").and_then(|v| v.as_array());

    if !soundcloud {
        // YouTube: widest entry in thumbnails[] (missing width counts as 0,
        // url used verbatim), then top-level thumbnail, then synthesized
        // hqdefault from the id.
        if let Some(entries) = thumbnails {
            let best = entries
                .iter()
                .filter_map(|e| {
                    let url = e
                        .get("url")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())?;
                    let width = e.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
                    Some((width, url))
                })
                .max_by_key(|(width, _)| *width);
            if let Some((_, url)) = best {
                return Some(url.to_string());
            }
        }
        if let Some(url) = json
            .get("thumbnail")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            return Some(url.to_string());
        }
        let id = json
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())?;
        return Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id));
    }

    // SoundCloud: t500x500 entry, else widest sized entry, then
    // artwork_url / thumbnail upgraded to t500x500.
    if let Some(entries) = thumbnails {
        fn valid_url<'a>(e: &'a Value) -> Option<&'a str> {
            e.get("url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
        }

        if let Some(entry) = entries.iter().find(|e| {
            e.get("id").and_then(|v| v.as_str()) == Some("t500x500") && valid_url(e).is_some()
        }) {
            return valid_url(entry).map(|s| s.to_string());
        }

        // Max width among sized entries; dimension-less entries (no width)
        // are excluded unless one is the sole valid option.
        let best_sized = entries
            .iter()
            .filter_map(|e| {
                let url = valid_url(e)?;
                let width = e.get("width").and_then(|v| v.as_u64()).filter(|w| *w > 0)?;
                Some((width, url))
            })
            .max_by_key(|(width, _)| *width);
        if let Some((_, url)) = best_sized {
            return Some(url.to_string());
        }

        let valid: Vec<&str> = entries.iter().filter_map(|e| valid_url(e)).collect();
        if valid.len() == 1 {
            return Some(valid[0].to_string());
        }
    }

    if let Some(url) = json
        .get("artwork_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(upgrade_soundcloud_thumbnail(url));
    }
    if let Some(url) = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Some(upgrade_soundcloud_thumbnail(url));
    }
    None
}

fn upgrade_soundcloud_thumbnail(url: &str) -> String {
    const SIZE_TOKENS: [&str; 8] = [
        "mini",
        "tiny",
        "small",
        "badge",
        "t67x67",
        "large",
        "t300x300",
        "crop",
    ];
    let dot = match url.rfind('.') {
        Some(dot) => dot,
        None => return url.to_string(),
    };
    if !url[dot..].eq_ignore_ascii_case(".jpg") {
        return url.to_string();
    }
    let dash = match url[..dot].rfind('-') {
        Some(dash) => dash,
        None => return url.to_string(),
    };
    let token = &url[dash + 1..dot];
    if SIZE_TOKENS.contains(&token) {
        format!("{}-t500x500{}", &url[..dash], &url[dot..])
    } else {
        url.to_string()
    }
}

/// Pick the artist from whichever key yt-dlp populated. Flat-playlist search
/// results use `channel` (YouTube) or `artist`/`user` (SoundCloud), often with
/// no `uploader` at all — reading only `uploader` yields "Unknown Artist".
fn pick_artist(json: &Value) -> String {
    const KEYS: [&str; 6] = [
        "uploader", "channel", "artist", "creator", "uploader_id", "user",
    ];
    for key in KEYS {
        if let Some(v) = json.get(key).and_then(|v| v.as_str()) {
            let s = v.trim();
            if !s.is_empty()
                && !s.eq_ignore_ascii_case("unknown artist")
                && !s.eq_ignore_ascii_case("unknown")
            {
                return s.to_string();
            }
        }
    }
    // Last resort: many titles are "Artist - Song" / "Artist – Song".
    if let Some(title) = json.get("title").and_then(|v| v.as_str()) {
        for sep in [" - ", " – ", " — "] {
            if let Some((artist, song)) = title.split_once(sep) {
                if !artist.trim().is_empty() && !song.trim().is_empty() {
                    return artist.trim().to_string();
                }
            }
        }
    }
    "Unknown Artist".to_string()
}

fn parse_youtube_result(json: &Value) -> Option<Track> {
    let id = json.get("id")?.as_str()?.to_string();
    let title = json.get("title")?.as_str()?.to_string();
    let artist = pick_artist(json);
    let url = format!("https://www.youtube.com/watch?v={}", id);
    let thumbnail = pick_thumbnail(json, false);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::YouTube,
        upload_date,
        view_count,
    })
}

fn parse_soundcloud_result(json: &Value) -> Option<Track> {
    let id = json.get("id").and_then(|v| {
        v.as_str()
            .map(|s| s.to_string())
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    })?;
    let title = json.get("title")?.as_str()?.to_string();
    let artist = pick_artist(json);
    let url = json.get("webpage_url")?.as_str()?.to_string();
    let thumbnail = pick_thumbnail(json, true);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::SoundCloud,
        upload_date,
        view_count,
    })
}

/// Parse a flat-playlist search entry from sources whose results are
/// `url_result` stubs (id/title/url, optional uploader/thumbnail/duration).
/// Bilibili and Niconico search results use this shape.
fn parse_generic_result(json: &Value, source: TrackSource) -> Option<Track> {
    let id = json.get("id").and_then(|v| {
        v.as_str()
            .map(|s| s.to_string())
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    })?;
    // Search stubs (bilisearch/nicosearch) often carry only id + url; fall
    // back to the id for the title so the entry is not silently dropped.
    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let url = json
        .get("webpage_url")
        .or_else(|| json.get("url"))
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let artist = pick_artist(json);
    let thumbnail = pick_thumbnail(json, false);
    let duration = json.get("duration").and_then(|v| v.as_u64());
    let upload_date = json
        .get("upload_date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let view_count = json.get("view_count").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source,
        upload_date,
        view_count,
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOptions {
    pub limit: Option<u32>,
    pub date_after: Option<String>,
    pub language: Option<String>,
    pub region: Option<String>,
    pub music_only: Option<bool>,
    pub safe_search: Option<bool>,
}

#[tauri::command]
pub async fn search_query(
    command: String,
    query: String,
    options: Option<SearchOptions>,
) -> Result<Vec<Track>, String> {
    // The command slot is a fixed prefix whitelist, never a free-form CLI value.
    // Each prefix maps to the parser that understands its result shape.
    enum Kind { YouTube, SoundCloud, Bilibili, Niconico }
    let (kind, is_youtube) = match command.as_str() {
        "ytsearch" | "ytsearchdate" => (Kind::YouTube, true),
        "scsearch" => (Kind::SoundCloud, false),
        "bilisearch" => (Kind::Bilibili, false),
        "nicosearch" | "nicosearchdate" => (Kind::Niconico, false),
        _ => return Err(format!("Unsupported search command: {}", command)),
    };

    if query.trim().is_empty() {
        return Err("Search query is empty".to_string());
    }
    let query: String = query.chars().take(200).collect();
    // yt-dlp search URLs need a colon between prefix and term: "nicosearch:music".
    let target = format!("{}:{}", command, query);

    let mut optional: Vec<String> = Vec::new();
    if let Some(opts) = &options {
        if let Some(limit) = opts.limit {
            optional.push("--playlist-end".to_string());
            optional.push(limit.clamp(1, 50).to_string());
        }
        if let Some(date) = &opts.date_after {
            if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) {
                optional.push("--dateafter".to_string());
                optional.push(date.clone());
            }
        }
        if let Some(lang) = &opts.language {
            if is_youtube && lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_alphabetic()) {
                optional.push("--extractor-args".to_string());
                optional.push(format!("youtube:lang={}", lang));
            }
        }
        if let Some(region) = &opts.region {
            if region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()) {
                optional.push("--geo-bypass-country".to_string());
                optional.push(region.clone());
            }
        }
        if opts.music_only == Some(true) {
            optional.push("--match-filters".to_string());
            optional.push("duration<?3600&duration>?30".to_string());
        }
        if opts.safe_search == Some(true) {
            optional.push("--age-limit".to_string());
            optional.push("21".to_string());
        }
    }

    let mut output = run_ytdlp(&optional, &target).await?;
    // Optional flags vary by yt-dlp build; retry on base args rather than
    // failing the whole search when one is rejected.
    if !output.status.success() && !optional.is_empty() {
        output = run_ytdlp(&[], &target).await?;
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp error: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(line) {
            let parsed = match kind {
                Kind::YouTube => parse_youtube_result(&json),
                Kind::SoundCloud => parse_soundcloud_result(&json),
                Kind::Bilibili => parse_generic_result(&json, TrackSource::Bilibili),
                Kind::Niconico => parse_generic_result(&json, TrackSource::Niconico),
            };
            if let Some(track) = parsed {
                tracks.push(track);
            }
        }
    }

    Ok(tracks)
}

async fn run_ytdlp(extra: &[String], target: &str) -> Result<std::process::Output, String> {
    let mut cmd = Command::new("yt-dlp");
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("--flat-playlist")
        .arg("--dump-json")
        .arg("--no-warnings")
        .arg("--ignore-errors");
    for arg in extra {
        cmd.arg(arg);
    }
    cmd.arg(target);
    cmd.output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {}", e))
}