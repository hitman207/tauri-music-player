use crate::models::{Track, TrackSource};
use serde_json::Value;
use tauri::command;
use tokio::process::Command;

#[command]
pub async fn search(query: String) -> Result<Vec<Track>, String> {
    search_youtube(&query).await
}

#[command]
pub async fn search_soundcloud(query: String) -> Result<Vec<Track>, String> {
    search_soundcloud_impl(&query).await
}

async fn search_youtube(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp")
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
    let output = Command::new("yt-dlp")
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

fn parse_youtube_result(json: &Value) -> Option<Track> {
    let id = json.get("id")?.as_str()?.to_string();
    let title = json.get("title")?.as_str()?.to_string();
    let artist = json
        .get("uploader")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();
    let url = format!("https://www.youtube.com/watch?v={}", id);
    let thumbnail = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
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
    let id = json.get("id")?.as_str()?.to_string();
    let title = json.get("title")?.as_str()?.to_string();
    let artist = json
        .get("uploader")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();
    let url = json.get("webpage_url")?.as_str()?.to_string();
    let thumbnail = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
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