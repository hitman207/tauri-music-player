use crate::commands::library::{add_file_to_library_with_meta, LibraryDb};
use crate::models::{DownloadProgress, DownloadStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Download DASH/HLS fragments in parallel — the single biggest speed win.
const CONCURRENT_FRAGMENTS: &str = "8";
/// Cap on retained stderr text for error reporting (bytes).
const STDERR_TAIL_BYTES: usize = 4096;

type DownloadManager = Arc<StdMutex<HashMap<String, DownloadData>>>;

pub struct DownloadData {
    pub progress: DownloadProgress,
}

pub fn init_download_manager(app: &AppHandle) {
    app.manage(DownloadManager::default());
}

const AUDIO_EXTENSIONS: [&str; 7] = ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn get_default_download_dir() -> PathBuf {
    // Downloaded songs live in the same app-managed saves folder as imports.
    crate::commands::library::get_saves_dir()
}

#[tauri::command]
pub async fn download(
    url: String,
    path: String,
    quality: String,
    // Optional metadata captured from yt-dlp before the download. Downloaded
    // files have no embedded tags, so these supply the real title/artist.
    // They are Option so the existing 3-arg invoke (url/path/quality) keeps
    // working — Tauri maps invoke args by name, missing ones become None.
    title: Option<String>,
    artist: Option<String>,
    app: AppHandle,
    manager: State<'_, DownloadManager>,
    db: State<'_, LibraryDb>,
) -> Result<String, String> {
    let download_id = uuid::Uuid::new_v4().to_string();
    
    let progress = DownloadProgress {
        url: url.clone(),
        progress: 0.0,
        status: DownloadStatus::Starting,
        speed: None,
        eta: None,
    };
    
    // Store initial download data
    {
        let mut mgr = manager.lock().unwrap();
        mgr.insert(download_id.clone(), DownloadData { progress: progress.clone() });
    }
    
    // Emit initial progress
    let _ = app.emit("download-progress", &progress);
    
    // Resolve download directory
    let download_dir = if path.is_empty() {
        let default_dir = get_default_download_dir();
        std::fs::create_dir_all(&default_dir).map_err(|e| format!("Failed to create download directory: {}", e))?;
        default_dir
    } else {
        PathBuf::from(&path)
    };
    
    // Record start time for finding new files
    let start_time = SystemTime::now();
    let start_time_nanos = start_time
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as i64;
    
    // Prefer sources that are already mp3: extraction becomes a stream copy
    // instead of a full decode + LAME re-encode, which is the biggest speed win.
    let (quality_format, audio_quality) = match quality.as_str() {
        "best" => ("bestaudio[ext=mp3]/bestaudio/best", "2"),
        "high" => ("bestaudio[ext=mp3]/bestaudio/best", "4"),
        "medium" => ("bestaudio[ext=mp3]/bestaudio/best", "6"),
        "low" => ("worstaudio[ext=mp3]/worstaudio/worst", "8"),
        _ => ("bestaudio[ext=mp3]/bestaudio/best", "2"),
    };

    let output_template = format!("{}/%(title)s.%(ext)s", download_dir.display());

    let mut child = Command::new("yt-dlp").creation_flags(CREATE_NO_WINDOW)
        .args([
            "-f", quality_format,
            "-o", &output_template,
            "--extract-audio",
            "--audio-format", "mp3",
            "--audio-quality", audio_quality,
            // No --add-metadata: it forces an extra full-file ffmpeg pass.
            // library.rs falls back to the filename when tags are absent.
            "--concurrent-fragments", CONCURRENT_FRAGMENTS,
            "--socket-timeout", "10",
            "--retries", "2",
            "--no-playlist",
            "--progress",
            "--newline",
            &url,
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn yt-dlp: {}", e))?;

    let stdout = match child.stdout.take() {
        Some(s) => s,
        None => return Err("Failed to capture stdout".to_string()),
    };
    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => return Err("Failed to capture stderr".to_string()),
    };

    let app_progress = app.clone();
    let download_id_progress = download_id.clone();
    let manager_progress = manager.inner().clone();
    let manager_result = manager.inner().clone();
    let download_id_result = download_id.clone();
    let app_result = app.clone();

    // yt-dlp writes [download] progress lines to STDERR, not stdout. Both
    // streams are drained concurrently: a full stderr pipe that is only read
    // after child.wait() blocks the process and leaves progress stuck at 0%.
    let stderr_buf: Arc<StdMutex<String>> = Arc::new(StdMutex::new(String::new()));

    fn apply_update(
        update: DownloadProgress,
        mgr: &DownloadManager,
        id: &str,
        app: &AppHandle,
    ) {
        let mut mgr = mgr.lock().unwrap();
        if let Some(data) = mgr.get_mut(id) {
            data.progress.progress = update.progress;
            data.progress.status = update.status;
            data.progress.speed = update.speed.clone();
            data.progress.eta = update.eta.clone();
            let _ = app.emit("download-progress", &data.progress);
        }
    }

    let stdout_app = app_progress.clone();
    let stdout_mgr = manager_progress.clone();
    let stdout_id = download_id_progress.clone();
    let stdout_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(update) = parse_progress(&line) {
                apply_update(update, &stdout_mgr, &stdout_id, &stdout_app);
            }
        }
    });

    let stderr_app = app_progress.clone();
    let stderr_mgr = manager_progress.clone();
    let stderr_id = download_id_progress.clone();
    let stderr_buf_task = stderr_buf.clone();
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            {
                // Keep only a rolling tail — with --progress --newline a long
                // download emits a line per second; never let this grow freely.
                let mut buf = stderr_buf_task.lock().unwrap();
                buf.push_str(&line);
                buf.push('\n');
                if buf.len() > STDERR_TAIL_BYTES {
                    let start = buf.len() - STDERR_TAIL_BYTES;
                    let mut cut = start;
                    while cut < buf.len() && !buf.is_char_boundary(cut) {
                        cut += 1;
                    }
                    *buf = buf[cut..].to_string();
                }
            }
            if let Some(update) = parse_progress(&line) {
                apply_update(update, &stderr_mgr, &stderr_id, &stderr_app);
            }
        }
    });

    // Wait for completion while both reader tasks keep the pipes drained.
    let status = match child.wait().await {
        Ok(s) => s,
        Err(e) => {
            let _ = app.emit("download-error", &format!("Process error: {}", e));
            std::process::ExitStatus::default()
        }
    };

    // Readers finish once the child exits and the pipes reach EOF.
    let _ = stdout_task.await;
    let _ = stderr_task.await;
    let stderr_str = stderr_buf.lock().unwrap().clone();
    

    // Find newly downloaded audio files (no await while holding the manager lock)
    let download_succeeded;
    let mut new_files;
    {
        let mut mgr = manager_result.lock().unwrap();
        if let Some(mut data) = mgr.remove(&download_id_result) {
            if status.success() {
                new_files = Vec::new();
                if let Ok(entries) = std::fs::read_dir(&download_dir) {
                    for entry in entries.flatten() {
                        let entry_path = entry.path();
                        if entry_path.is_file() && is_audio_file(&entry_path) {
                            // Check if file was created after we started downloading
                            if let Ok(metadata) = entry_path.metadata() {
                                if let Ok(modified) = metadata.modified() {
                                    let modified_nanos = modified
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_nanos() as i64;
                                    if modified_nanos > start_time_nanos {
                                        new_files.push(entry_path);
                                    }
                                }
                            }
                        }
                    }
                }
                
                data.progress.status = DownloadStatus::Complete;
                data.progress.progress = 100.0;
                let _ = app_result.emit("download-progress", &data.progress);
                let _ = app_result.emit("download-complete", &data.progress);
                download_succeeded = Some(Ok(data.progress.url.clone()));
            } else {
                new_files = Vec::new();
                data.progress.status = DownloadStatus::Failed;
                let _ = app_result.emit("download-progress", &data.progress);
                download_succeeded = Some(Err(format!("Download failed: {}", stderr_str)));
            }
        } else {
            new_files = Vec::new();
            download_succeeded = Some(Err("Download handle not found".to_string()));
        }
    }
    
    // Add downloaded files to library (after the manager lock is released).
    // Acquire the pool only here, after the terminal progress/complete
    // events above: a missing DB must not suppress those events or skip
    // manager cleanup. It only gates insertion into the library.
    if let Some(Ok(_)) = &download_succeeded {
        let pool_opt = {
            let db_guard = db.lock().unwrap();
            db_guard.as_ref().cloned()
        };
        match pool_opt {
            Some(pool) => {
                for file_path in new_files {
                    // Pass yt-dlp's real title/artist so the DB row is not
                    // stuck with "Unknown Artist" from the untagged mp3.
                    match add_file_to_library_with_meta(
                        &pool,
                        &file_path,
                        title.clone(),
                        artist.clone(),
                    )
                    .await
                    {
                        Ok(song) => {
                            let _ = app_result.emit("library-updated", &song);
                        }
                        Err(e) => {
                            eprintln!(
                                "Failed to add downloaded file {}: {}",
                                file_path.display(),
                                e
                            );
                        }
                    }
                }
            }
            None => {
                let msg = "Database not initialized — file downloaded but not added to library".to_string();
                eprintln!("{}", msg);
                let _ = app_result.emit("download-error", &msg);
            }
        }
    }
    
    download_succeeded.unwrap_or_else(|| Err("Download handle not found".to_string()))
}

#[tauri::command]
pub async fn cancel_download(
    download_id: String,
    app: AppHandle,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    let mut mgr = manager.lock().unwrap();
    if let Some(mut data) = mgr.remove(&download_id) {
        // Note: We can't actually kill the process here without storing the child handle
        // For now, just emit the cancelled status
        data.progress.status = DownloadStatus::Cancelled;
        let _ = app.emit("download-progress", &data.progress);
        Ok(())
    } else {
        Err("Download not found".to_string())
    }
}

#[tauri::command]
pub async fn get_downloads(
    manager: State<'_, DownloadManager>,
) -> Result<Vec<DownloadProgress>, String> {
    let mgr = manager.lock().unwrap();
    let downloads: Vec<DownloadProgress> = mgr.values().map(|h| h.progress.clone()).collect();
    Ok(downloads)
}

const PREVIEW_SECTION: &str = "*0-18";
const PREVIEW_TIMEOUT_SECS: u64 = 25;
/// Native downloads fetch a whole track (no --download-sections), so they
/// regularly exceed the short section-cut timeout. Give that step its own,
/// longer budget; the local ffmpeg trim still uses PREVIEW_TIMEOUT_SECS.
const PREVIEW_DOWNLOAD_TIMEOUT_SECS: u64 = 60;
const PREVIEW_EXT: &str = "mp3";
const PREVIEW_MIN_BYTES: u64 = 10_000;
const PREVIEW_CACHE_MAX_FILES: usize = 20;
const PREVIEW_TMP_STALE_SECS: u64 = 60;
const PREVIEW_KEY_MAX_LEN: usize = 80;
/// Max chars of error text returned to the UI (signed CDN URLs are redacted).
const PREVIEW_ERROR_MAX_CHARS: usize = 300;

fn remove_preview_partials(dir: &Path, stem: &str) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(stem) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn sanitize_preview_component(input: &str, max_len: usize) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        let mapped = if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            ch
        } else {
            '-'
        };
        if mapped == '-' && out.ends_with('-') {
            continue;
        }
        out.push(mapped);
    }
    let trimmed = out.trim_matches('-');
    let truncated: String = trimmed.chars().take(max_len).collect();
    truncated.trim_end_matches('-').to_string()
}

fn fnv1a64_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hash)
}

/// Lowercased host (no port) from `scheme://host/...` or bare `host/...`.
fn preview_url_host(url: &str) -> String {
    let trimmed = url.trim();
    let after_scheme = match trimmed.find("://") {
        Some(idx) => &trimmed[idx + 3..],
        None => trimmed,
    };
    let authority = after_scheme
        .split(&['/', '?', '#', '\\'][..])
        .next()
        .unwrap_or("");
    authority.split(':').next().unwrap_or("").to_lowercase()
}

/// Niconico/Bilibili resolve to signed CDN URLs that yt-dlp's internal ffmpeg
/// reaches with the extractor's cookies/headers. A bare ffmpeg gets 403, so
/// download natively with yt-dlp and trim a LOCAL copy instead.
fn needs_native_preview_download(url: &str) -> bool {
    let host = preview_url_host(url);
    ["nicovideo.jp", "niconico.jp", "bilibili.com"]
        .iter()
        .copied()
        .any(|domain| {
            host == domain
                || host
                    .strip_suffix(domain)
                    .map(|prefix| prefix.ends_with('.'))
                    .unwrap_or(false)
        })
}

/// Bilibili-only proxy workaround, mirroring search.rs: this machine's proxy
/// (HTTP_PROXY/HTTPS_PROXY/FOCUSCODE_PROXY -> http://127.0.0.1:40000) makes
/// api.bilibili.com return HTTP 412/timeouts. Only the Bilibili child process
/// has these cleared; Niconico previews keep the proxy env intact.
fn is_bilibili_host(url: &str) -> bool {
    let host = preview_url_host(url);
    const DOMAIN: &str = "bilibili.com";
    host == DOMAIN
        || host
            .strip_suffix(DOMAIN)
            .map(|prefix| prefix.ends_with('.'))
            .unwrap_or(false)
}

/// Find the file a native yt-dlp download produced. yt-dlp appends the real
/// extension, so scan by stem and skip its `.part` / `.ytdl` fragment files.
fn find_native_media(dir: &Path, stem: &str) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(stem) {
            continue;
        }
        let lower = name.to_lowercase();
        if lower.contains(".part") || lower.contains(".ytdl") || lower.contains(".temp") {
            continue;
        }
        let path = entry.path();
        if !path.is_file()
            || path.extension().and_then(|e| e.to_str()).unwrap_or("").is_empty()
        {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if best.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
            best = Some((mtime, path));
        }
    }
    best.map(|(_, path)| path)
}

/// Redact URL query strings (signed tokens) and cap total length so raw CDN
/// URLs never reach the UI error banner.
fn sanitize_preview_error(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '?' {
            out.push_str("?<redacted>");
            while let Some(&next) = chars.peek() {
                if next.is_whitespace()
                    || matches!(next, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | ',' | ';')
                {
                    break;
                }
                chars.next();
            }
        } else {
            out.push(ch);
        }
    }
    let count = out.chars().count();
    if count > PREVIEW_ERROR_MAX_CHARS {
        let capped: String = out.chars().take(PREVIEW_ERROR_MAX_CHARS).collect();
        format!("{}...", capped)
    } else {
        out
    }
}

fn preview_cache_key(url: &str) -> String {
    fn strip_one_prefix<'a>(s: &'a str, prefixes: &[&str]) -> &'a str {
        for prefix in prefixes {
            if let Some(rest) = s.strip_prefix(prefix) {
                return rest;
            }
        }
        s
    }

    fn truncate_key(key: String) -> String {
        let truncated: String = key.chars().take(PREVIEW_KEY_MAX_LEN).collect();
        truncated.trim_end_matches('-').to_string()
    }

    let trimmed = url.trim();
    let after_scheme = match trimmed.find("://") {
        Some(idx) => &trimmed[idx + 3..],
        None => trimmed,
    };

    let query: Option<&str> = after_scheme.find('?').map(|idx| {
        let q = &after_scheme[idx + 1..];
        match q.find('#') {
            Some(frag_idx) => &q[..frag_idx],
            None => q,
        }
    });

    let before_query = match after_scheme.find('?') {
        Some(idx) => &after_scheme[..idx],
        None => after_scheme,
    };
    let host_path = match before_query.find('#') {
        Some(idx) => &before_query[..idx],
        None => before_query,
    };

    let (host_raw, path_raw) = match host_path.find('/') {
        Some(idx) => (&host_path[..idx], &host_path[idx + 1..]),
        None => (host_path, ""),
    };

    let host_lower = host_raw.to_lowercase();
    let host_no_port = host_lower.split(':').next().unwrap_or("");
    let host = host_no_port.strip_prefix("www.").unwrap_or(host_no_port);

    let segments: Vec<&str> = path_raw
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    // YouTube
    let bare_youtube = strip_one_prefix(host, &["music.", "m.", "www."]);
    if bare_youtube == "youtube.com" {
        if segments.first() == Some(&"watch") {
            if let Some(q) = query {
                for pair in q.split('&') {
                    if let Some(value) = pair.strip_prefix("v=") {
                        let id = sanitize_preview_component(value, 32);
                        if !id.is_empty() {
                            return truncate_key(format!("yt-{}", id));
                        }
                    }
                }
            }
        } else if segments.len() >= 2 && matches!(segments[0], "shorts" | "embed" | "live") {
            let id = sanitize_preview_component(segments[1], 32);
            if !id.is_empty() {
                return truncate_key(format!("yt-{}", id));
            }
        }
    }
    if host == "youtu.be" && !segments.is_empty() {
        let id = sanitize_preview_component(segments[0], 32);
        if !id.is_empty() {
            return truncate_key(format!("yt-{}", id));
        }
    }

    // SoundCloud
    let bare_soundcloud = strip_one_prefix(host, &["www.", "m."]);
    if bare_soundcloud == "soundcloud.com" {
        const RESERVED: [&str; 9] = [
            "discover", "you", "settings", "upload", "stream", "charts", "tags", "pages",
            "legal",
        ];
        if segments.len() >= 2 && !RESERVED.contains(&segments[0].to_lowercase().as_str()) {
            let artist = sanitize_preview_component(segments[0], 30).to_lowercase();
            let seg1_lower = segments[1].to_lowercase();
            if segments.len() >= 3 && matches!(seg1_lower.as_str(), "sets" | "albums" | "tracks") {
                return truncate_key(format!(
                    "sc-{}-{}-{}",
                    artist,
                    sanitize_preview_component(segments[1], 20).to_lowercase(),
                    sanitize_preview_component(segments[2], 40).to_lowercase()
                ));
            }
            if seg1_lower == "sets" {
                // Fall through to hash fallback.
            } else {
                let track = sanitize_preview_component(segments[1], 50).to_lowercase();
                if !artist.is_empty() && !track.is_empty() {
                    return truncate_key(format!("sc-{}-{}", artist, track));
                }
            }
        }
    }

    truncate_key(format!("h-{}", fnv1a64_hex(trimmed)))
}

fn evict_preview_cache(dir: &Path, protect: &Path) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let now = SystemTime::now();
    let mut finals: Vec<(SystemTime, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        if name.contains(".tmp-") {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    let stale = now
                        .duration_since(modified)
                        .map(|d| d > Duration::from_secs(PREVIEW_TMP_STALE_SECS))
                        .unwrap_or(false);
                    if stale {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
            continue;
        }

        if name.starts_with("preview-") && (name.ends_with(".mp3") || name.ends_with(".opus")) {
            if name.starts_with("preview-yt-")
                || name.starts_with("preview-sc-")
                || name.starts_with("preview-h-")
            {
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                finals.push((mtime, path));
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    finals.sort();
    finals.reverse();
    for (_mtime, path) in finals.into_iter().skip(PREVIEW_CACHE_MAX_FILES) {
        if path.as_path() != protect {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Run a preview subprocess with stderr drained concurrently (a full pipe
/// would otherwise block it) and kill it if it exceeds `timeout_secs`.
/// Returns (exit status, last ~500 chars of stderr).
async fn run_preview_process(
    mut command: Command,
    timeout_secs: u64,
) -> Result<(std::process::ExitStatus, String), String> {
    let mut child = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn process: {}", e))?;

    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => return Err("Failed to capture stderr".to_string()),
    };

    const STDERR_TAIL_CHARS: usize = 500;
    let stderr_buf: Arc<StdMutex<String>> = Arc::new(StdMutex::new(String::new()));
    let task_buf = stderr_buf.clone();
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let mut buf = task_buf.lock().unwrap();
            buf.push_str(&line);
            buf.push('\n');
            let count = buf.chars().count();
            if count > STDERR_TAIL_CHARS {
                let skip = count - STDERR_TAIL_CHARS;
                *buf = buf.chars().skip(skip).collect();
            }
        }
    });

    let status = match tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => {
            stderr_task.abort();
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(format!("Preview process error: {}", e));
        }
        Err(_) => {
            stderr_task.abort();
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(format!("Preview timed out after {}s", timeout_secs));
        }
    };

    let _ = stderr_task.await;
    let raw = stderr_buf.lock().unwrap().clone();
    let trimmed = raw.trim();
    let tail: String = {
        let count = trimmed.chars().count();
        if count > STDERR_TAIL_CHARS {
            trimmed.chars().skip(count - STDERR_TAIL_CHARS).collect()
        } else {
            trimmed.to_string()
        }
    };
    Ok((status, tail))
}

#[tauri::command]
pub async fn preview_track(url: String) -> Result<String, String> {
    if url.trim().is_empty() {
        return Err("empty url".to_string());
    }

    let preview_dir = std::env::temp_dir().join("tauri-music-player-previews");
    std::fs::create_dir_all(&preview_dir)
        .map_err(|e| format!("Failed to create preview directory: {}", e))?;

    let key = preview_cache_key(&url);
    let final_stem = format!("preview-{}", key);
    let final_path = preview_dir.join(format!("{}.{}", final_stem, PREVIEW_EXT));

    // Cache hit first, before any cleanup or deletion.
    if final_path.is_file() {
        if let Ok(meta) = std::fs::metadata(&final_path) {
            if meta.len() > PREVIEW_MIN_BYTES {
                return Ok(final_path.to_string_lossy().into_owned());
            }
        }
    }

    let uuid = uuid::Uuid::new_v4().to_string();
    let tmp_stem = format!("{}.tmp-{}", final_stem, uuid);
    let output_template = format!("{}/{}.%(ext)s", preview_dir.display(), tmp_stem);
    let tmp_path = preview_dir.join(format!("{}.mp3", tmp_stem));
    // Distinct .tmp-native stem: yt-dlp's media file must never be mistaken
    // for a cached final preview by evict_preview_cache.
    let native_stem = format!("{}.tmp-native-{}", final_stem, uuid);
    let native_template = format!("{}/{}.%(ext)s", preview_dir.display(), native_stem);

    let (status, tail) = if needs_native_preview_download(&url) {
        // Niconico/Bilibili: let yt-dlp fetch the stream itself so its
        // extractor cookies/headers reach the CDN. No --download-sections and
        // no -x/--audio-format on this step.
        let mut native_cmd = Command::new("yt-dlp");
        native_cmd.creation_flags(CREATE_NO_WINDOW);
        // Bilibili hits HTTP 412/timeouts through this machine's proxy — the
        // same workaround search.rs applies. Scope it to this child process
        // only; Niconico previews still inherit the proxy env.
        if is_bilibili_host(&url) {
            for var in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "FTP_PROXY",
                "FOCUSCODE_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
                "ftp_proxy",
                "focuscode_proxy",
            ] {
                native_cmd.env_remove(var);
            }
        }
        native_cmd.args([
            "-f", "bestaudio/best",
            "-o", &native_template,
            "--concurrent-fragments", CONCURRENT_FRAGMENTS,
            "--socket-timeout", "10",
            "--retries", "2",
            "--no-warnings",
            "--no-playlist",
            &url,
        ]);

        // Whole-track download: use the longer dedicated timeout.
        let (native_status, native_tail) =
            match run_preview_process(native_cmd, PREVIEW_DOWNLOAD_TIMEOUT_SECS).await {
                Ok(result) => result,
                Err(e) => {
                    remove_preview_partials(&preview_dir, &tmp_stem);
                    remove_preview_partials(&preview_dir, &native_stem);
                    return Err(sanitize_preview_error(&e));
                }
            };
        if !native_status.success() {
            remove_preview_partials(&preview_dir, &tmp_stem);
            remove_preview_partials(&preview_dir, &native_stem);
            return Err(sanitize_preview_error(&format!(
                "yt-dlp preview failed: {}",
                native_tail
            )));
        }

        let local_media = match find_native_media(&preview_dir, &native_stem) {
            Some(path) => path,
            None => {
                remove_preview_partials(&preview_dir, &tmp_stem);
                remove_preview_partials(&preview_dir, &native_stem);
                return Err(sanitize_preview_error(&format!(
                    "Preview media was not created: {}",
                    native_tail
                )));
            }
        };

        // Trim a LOCAL file: no remote URL, so no 403 from a header-less ffmpeg.
        let media_arg = local_media.to_string_lossy().into_owned();
        let out_arg = tmp_path.to_string_lossy().into_owned();
        let mut ffmpeg_cmd = Command::new("ffmpeg");
        ffmpeg_cmd.creation_flags(CREATE_NO_WINDOW);
        ffmpeg_cmd.args([
            "-y",
            "-ss", "0",
            "-t", "18",
            "-i", &media_arg,
            "-vn",
            "-c:a", "libmp3lame",
            "-q:a", "4",
            &out_arg,
        ]);

        match run_preview_process(ffmpeg_cmd, PREVIEW_TIMEOUT_SECS).await {
            Ok((ffmpeg_status, ffmpeg_tail)) => {
                if !ffmpeg_status.success() {
                    remove_preview_partials(&preview_dir, &tmp_stem);
                    remove_preview_partials(&preview_dir, &native_stem);
                    return Err(sanitize_preview_error(&format!(
                        "ffmpeg preview failed: {}",
                        ffmpeg_tail
                    )));
                }
                (ffmpeg_status, ffmpeg_tail)
            }
            Err(e) => {
                remove_preview_partials(&preview_dir, &tmp_stem);
                remove_preview_partials(&preview_dir, &native_stem);
                return Err(sanitize_preview_error(&e));
            }
        }
    } else {
        // YouTube/SoundCloud fast path: yt-dlp cuts the 18s section itself.
        let mut quick_cmd = Command::new("yt-dlp");
        quick_cmd.creation_flags(CREATE_NO_WINDOW);
        quick_cmd.args([
            "-f", "bestaudio/best",
            "--download-sections", PREVIEW_SECTION,
            "-x",
            "--audio-format", "mp3",
            "--audio-quality", "0",
            "--concurrent-fragments", CONCURRENT_FRAGMENTS,
            "-o", &output_template,
            "--socket-timeout", "10",
            "--retries", "2",
            "--no-warnings",
            "--no-playlist",
            &url,
        ]);
        match run_preview_process(quick_cmd, PREVIEW_TIMEOUT_SECS).await {
            Ok(result) => result,
            Err(e) => {
                remove_preview_partials(&preview_dir, &tmp_stem);
                return Err(sanitize_preview_error(&e));
            }
        }
    };

    if !status.success() {
        remove_preview_partials(&preview_dir, &tmp_stem);
        remove_preview_partials(&preview_dir, &native_stem);
        return Err(sanitize_preview_error(&format!("yt-dlp preview failed: {}", tail)));
    }

    let tmp_valid = tmp_path.is_file()
        && std::fs::metadata(&tmp_path)
            .map(|m| m.len() > PREVIEW_MIN_BYTES)
            .unwrap_or(false);
    if !tmp_valid {
        remove_preview_partials(&preview_dir, &tmp_stem);
        remove_preview_partials(&preview_dir, &native_stem);
        return Err(sanitize_preview_error(&format!("Preview file was not created: {}", tail)));
    }

    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }

    match std::fs::rename(&tmp_path, &final_path) {
        Ok(()) => {
            // The 18s mp3 is finalized; drop the full native source.
            remove_preview_partials(&preview_dir, &native_stem);
            evict_preview_cache(&preview_dir, &final_path);
            Ok(final_path.to_string_lossy().into_owned())
        }
        Err(e) => {
            let final_valid = final_path.is_file()
                && std::fs::metadata(&final_path)
                    .map(|m| m.len() > PREVIEW_MIN_BYTES)
                    .unwrap_or(false);
            remove_preview_partials(&preview_dir, &tmp_stem);
            remove_preview_partials(&preview_dir, &native_stem);
            if final_valid {
                Ok(final_path.to_string_lossy().into_owned())
            } else {
                Err(sanitize_preview_error(&format!("Failed to finalize preview: {}", e)))
            }
        }
    }
}

fn parse_progress(line: &str) -> Option<DownloadProgress> {
    // yt-dlp progress line format: [download]  50.0% of 10.00MiB at 1.00MiB/s ETA 00:05
    // Sits on stderr. Tokens after the percentage are optional and vary by
    // version, so find the percentage token rather than using fixed indices.
    if line.contains("[download]") {
        if let Some(pct_token) = line.split_whitespace().find(|t| t.ends_with('%')) {
            let progress_str = pct_token.trim_end_matches('%');
            if let Ok(progress) = progress_str.parse::<f32>() {
                let tokens: Vec<&str> = line.split_whitespace().collect();
                let speed = tokens
                    .iter()
                    .find(|t| t.contains("/s"))
                    .map(|s| s.to_string());
                let eta = tokens
                    .iter()
                    .position(|t| *t == "ETA")
                    .and_then(|i| tokens.get(i + 1))
                    .map(|s| s.to_string());
                return Some(DownloadProgress {
                    url: String::new(),
                    progress,
                    status: DownloadStatus::Downloading,
                    speed,
                    eta,
                });
            }
        }
    }

    // Check for processing status
    if line.contains("[ffmpeg]") || line.contains("[ExtractAudio]") {
        return Some(DownloadProgress {
            url: String::new(),
            progress: 99.0,
            status: DownloadStatus::Processing,
            speed: None,
            eta: None,
        });
    }

    None
}