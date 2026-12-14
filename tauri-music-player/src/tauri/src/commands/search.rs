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

fn parse_youtube_result(json: &Value) -> Option<Track> {
    let id = json.get("id")?.as_str()?.to_string();
    let title = json.get("title")?.as_str()?.to_string();
    let artist = json
        .get("uploader")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();
    let url = format!("https://www.youtube.com/watch?v={}", id);
    let thumbnail = pick_thumbnail(json, false);
    let duration = json.get("duration").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::YouTube,
    })
}

fn parse_soundcloud_result(json: &Value) -> Option<Track> {
    let id = json.get("id").and_then(|v| {
        v.as_str()
            .map(|s| s.to_string())
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    })?;
    let title = json.get("title")?.as_str()?.to_string();
    let artist = json
        .get("uploader")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();
    let url = json.get("webpage_url")?.as_str()?.to_string();
    let thumbnail = pick_thumbnail(json, true);
    let duration = json.get("duration").and_then(|v| v.as_u64());

    Some(Track {
        id,
        title,
        artist,
        url,
        thumbnail,
        duration,
        source: TrackSource::SoundCloud,
    })
}