use crate::models::{Song, TrackSource};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Pool, Sqlite, Row};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use symphonia::core::meta::{StandardVisualKey, Tag, Visual};
use tauri::{AppHandle, Emitter, Manager, State};
use walkdir::WalkDir;

pub type LibraryDb = Mutex<Option<Pool<Sqlite>>>;
type LibraryWatcher = Mutex<Option<RecommendedWatcher>>;

pub fn init_library_watcher(app: &AppHandle) {
    let db_result = tauri::async_runtime::block_on(async { init_database().await });
    let db = db_result.ok();
    app.manage(LibraryDb::new(db));
    app.manage(LibraryWatcher::new(None));
}

async fn init_database() -> Result<Pool<Sqlite>, sqlx::Error> {
    let db_path = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tauri-music-player")
        .join("library.db");
    
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new().connect_with(options).await?;
    
    // Run migrations
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS songs (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            path TEXT NOT NULL UNIQUE,
            duration INTEGER,
            source TEXT NOT NULL,
            downloaded_at TEXT
        )
        "#
    )
    .execute(&pool)
    .await?;
    
    Ok(pool)
}

/// Re-resolve the artist for library songs still marked "Unknown Artist".
/// Downloaded mp3s are intentionally untagged (no --add-metadata for speed),
/// so the file itself has no artist to re-read. We query yt-dlp by the stored
/// title and take the top result's uploader/channel/artist. Network failures
/// leave the row untouched; the caller can retry later.
#[tauri::command]
pub async fn backfill_unknown_artists(pool: State<'_, LibraryDb>) -> Result<usize, String> {
    let pool = {
        let guard = pool.lock().unwrap();
        guard.as_ref().cloned().ok_or_else(|| "Database not initialized".to_string())?
    };

    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, title FROM songs WHERE artist = 'Unknown Artist' OR artist = '' OR artist = 'Unknown' ORDER BY title LIMIT 50"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut updated = 0usize;
    for (id, title) in rows {
        let clean = title.trim();
        if clean.is_empty() {
            continue;
        }
        let query = format!("ytsearch3:{}", clean.chars().take(150).collect::<String>());
        let child = tokio::process::Command::new("yt-dlp")
            .creation_flags(0x0800_0000)
            .args(["--flat-playlist", "--dump-json", "--no-warnings", "--ignore-errors", &query])
            .output()
            .await;
        let output = match child {
            Ok(o) if o.status.success() => o,
            _ => continue, // network/yt-dlp failure: leave row untouched
        };
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut best: Option<String> = None;
        for line in stdout.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(line) {
                for key in ["uploader", "channel", "artist", "creator", "uploader_id", "user"] {
                    if let Some(v) = json.get(key).and_then(|v| v.as_str()) {
                        let s = v.trim();
                        if !s.is_empty()
                            && !s.eq_ignore_ascii_case("unknown artist")
                            && !s.eq_ignore_ascii_case("unknown")
                        {
                            best = Some(s.to_string());
                            break;
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        if let Some(artist) = best {
            let _ = sqlx::query("UPDATE songs SET artist = ? WHERE id = ?")
                .bind(&artist)
                .bind(&id)
                .execute(&pool)
                .await;
            updated += 1;
        }
    }
    Ok(updated)
}

#[tauri::command]
pub async fn scan_folder(
    path: String,
    app: AppHandle,
    db: State<'_, LibraryDb>,
) -> Result<Vec<Song>, String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };
    
    let folder = Path::new(&path);
    if !folder.exists() || !folder.is_dir() {
        return Err("Invalid folder path".to_string());
    }
    
    let mut songs = Vec::new();
    let audio_extensions = ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];
    
    for entry in WalkDir::new(folder).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if audio_extensions.contains(&ext.to_lowercase().as_str()) {
                    if let Ok(song) = extract_metadata(path, &pool).await {
                        songs.push(song);
                    }
                }
            }
        }
    }
    
    // Start watching this folder
    start_watching(Path::new(&path), app, pool).await;
    
    Ok(songs)
}

/// App-managed folder where every imported/downloaded song file is stored,
/// so library entries never depend on the file's original location.
pub fn get_saves_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tauri-music-player")
        .join("saves")
}

/// Copies a user file into the saves folder (no-op if already there).
/// Name collisions get a ` (n)` suffix; an existing same-size file with the
/// same name is reused (re-import dedupe via the DB path lookup downstream).
pub async fn copy_into_saves(src: &Path) -> Result<PathBuf, String> {
    let saves_dir = get_saves_dir();
    tokio::fs::create_dir_all(&saves_dir)
        .await
        .map_err(|e| format!("Failed to create saves folder: {}", e))?;

    let file_name = src
        .file_name()
        .ok_or_else(|| format!("Invalid file path: {}", src.display()))?;

    // Already inside saves (e.g. re-uploaded from the saves folder) — keep as-is.
    let saves_canonical = saves_dir.canonicalize().unwrap_or_else(|_| saves_dir.clone());
    if let Ok(src_canonical) = src.canonicalize() {
        if src_canonical.starts_with(&saves_canonical) {
            return Ok(src.to_path_buf());
        }
    }

    let src_len = tokio::fs::metadata(src).await.map(|m| m.len()).unwrap_or(0);
    let mut dest = saves_dir.join(file_name);
    if dest.exists() {
        let same_size = tokio::fs::metadata(&dest)
            .await
            .map(|m| m.len() == src_len)
            .unwrap_or(false);
        if same_size {
            return Ok(dest);
        }
        let stem = Path::new(file_name).file_stem().and_then(|s| s.to_str()).unwrap_or("song");
        let ext = Path::new(file_name).extension().and_then(|s| s.to_str()).unwrap_or("");
        for n in 1..1000u32 {
            let candidate = if ext.is_empty() {
                saves_dir.join(format!("{} ({})", stem, n))
            } else {
                saves_dir.join(format!("{} ({}).{}", stem, n, ext))
            };
            if !candidate.exists() {
                dest = candidate;
                break;
            }
        }
    }

    tokio::fs::copy(src, &dest)
        .await
        .map_err(|e| format!("Failed to save {} into app folder: {}", src.display(), e))?;
    Ok(dest)
}

/// Public wrapper so other modules (e.g. downloads) can insert a file into the library.
pub async fn add_file_to_library(pool: &Pool<Sqlite>, path: &Path) -> Result<Song, String> {
    extract_metadata(path, pool).await
}

/// Like [`add_file_to_library`], but applies title/artist overrides gathered
/// from yt-dlp's own metadata. Downloaded files carry no embedded tags (we
/// skip `--add-metadata` for speed), so `read_audio_metadata` falls back to
/// the filename for the title and to `"Unknown Artist"` for the artist. When
/// that happens we substitute the real values supplied by the caller before
/// inserting the row. Existing `add_file_to_library` callers are unaffected.
pub async fn add_file_to_library_with_meta(
    pool: &Pool<Sqlite>,
    path: &Path,
    title_opt: Option<String>,
    artist_opt: Option<String>,
) -> Result<Song, String> {
    // Re-read the file's tags/stream info; this also gives us duration and
    // artwork exactly as the normal import path does.
    let (extracted_title, extracted_artist, duration, artwork) = read_audio_metadata(path).await?;

    // Use a provided value only when the extracted one is missing/unknown.
    fn apply_override(extracted: &str, provided: Option<&String>) -> String {
        let trimmed = extracted.trim();
        let is_missing = trimmed.is_empty() || trimmed == "Unknown" || trimmed == "Unknown Artist";
        if is_missing {
            if let Some(value) = provided {
                let value = value.trim();
                if !value.is_empty() {
                    return value.to_string();
                }
            }
        }
        extracted.to_string()
    }

    let title = apply_override(&extracted_title, title_opt.as_ref());
    let artist = apply_override(&extracted_artist, artist_opt.as_ref());

    let id = uuid::Uuid::new_v4().to_string();
    let source = TrackSource::Local;

    let song = Song {
        id: id.clone(),
        title,
        artist,
        path: path.to_string_lossy().to_string(),
        duration,
        source,
        downloaded_at: Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .to_string(),
        ),
        artwork,
    };

    sqlx::query(
        r#"
        INSERT OR REPLACE INTO songs (id, title, artist, path, duration, source, downloaded_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&song.id)
    .bind(&song.title)
    .bind(&song.artist)
    .bind(&song.path)
    .bind(song.duration.map(|d| d as i64))
    .bind(format!("{:?}", song.source).to_lowercase())
    .bind(&song.downloaded_at)
    .execute(pool)
    .await
    .map_err(|e| format!("Database error: {}", e))?;

    Ok(song)
}

async fn extract_metadata(path: &Path, pool: &Pool<Sqlite>) -> Result<Song, String> {
    // Try to read from database first
    if let Ok(Some(song)) = get_song_from_db(pool, path).await {
        return Ok(song);
    }
    
    // Extract metadata using rodio/symphonia
    let (title, artist, duration, artwork) = read_audio_metadata(path).await?;
    
    let id = uuid::Uuid::new_v4().to_string();
    let source = if path.to_string_lossy().contains("downloads") {
        TrackSource::Local
    } else {
        TrackSource::Local
    };
    
    let song = Song {
        id: id.clone(),
        title,
        artist,
        path: path.to_string_lossy().to_string(),
        duration,
        source,
        downloaded_at: Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .to_string()
        ),
        artwork,
    };
    
    // Insert into database
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO songs (id, title, artist, path, duration, source, downloaded_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&song.id)
    .bind(&song.title)
    .bind(&song.artist)
    .bind(&song.path)
    .bind(song.duration.map(|d| d as i64))
    .bind(format!("{:?}", song.source).to_lowercase())
    .bind(&song.downloaded_at)
    .execute(pool)
    .await
    .map_err(|e| format!("Database error: {}", e))?;
    
    Ok(song)
}

/// Sniff an image MIME type from magic bytes, or `None` if unrecognized.
fn sniff_image_mime(data: &[u8]) -> Option<&'static str> {
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        Some("image/jpeg")
    } else if data.len() >= 4 && data[0] == 0x89 && data[1] == 0x50 && data[2] == 0x4E && data[3] == 0x47 {
        Some("image/png")
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Pick the best visual (front cover first, else first `image/*`) and encode
/// it as a `data:` URL. Only jpeg/png/webp are trusted: the declared
/// media_type is used only if it is one of those, otherwise the type is
/// sniffed from magic bytes; visuals failing both (or exceeding 2 MiB) are
/// skipped.
fn visuals_to_data_url(visuals: &[Visual]) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    const MAX_ARTWORK_BYTES: usize = 2 * 1024 * 1024;

    // Candidate order: all FrontCover visuals in order, then the rest that
    // look like images.
    let front_covers = visuals
        .iter()
        .filter(|v| v.usage == Some(StandardVisualKey::FrontCover));
    let others = visuals.iter().filter(|v| {
        v.usage != Some(StandardVisualKey::FrontCover)
            && v.media_type.to_lowercase().starts_with("image/")
            && !v.data.is_empty()
    });

    for visual in front_covers.chain(others) {
        if visual.data.is_empty() || visual.data.len() > MAX_ARTWORK_BYTES {
            continue;
        }
        let declared = visual
            .media_type
            .to_lowercase()
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        let mime = if matches!(declared.as_str(), "image/jpeg" | "image/png" | "image/webp") {
            declared.as_str()
        } else if let Some(sniffed) = sniff_image_mime(&visual.data) {
            sniffed
        } else {
            continue;
        };
        return Some(format!("data:{};base64,{}", mime, STANDARD.encode(&visual.data)));
    }

    None
}

async fn read_audio_metadata(
    path: &Path,
) -> Result<(String, String, Option<u64>, Option<String>), String> {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let source = std::fs::File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let mss = MediaSourceStream::new(Box::new(source), Default::default());

    let hint = Hint::new();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();

    let mut probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .map_err(|e| format!("Failed to probe format: {}", e))?;

    // Clone probed (chained) metadata BEFORE moving `probed.format` out:
    // for MP3 the ID3v2 metadata lives here, while `format.metadata()` is
    // empty. Owned clones survive the move.
    let mut probed_visuals: Vec<Visual> = Vec::new();
    let mut probed_tags: Vec<Tag> = Vec::new();
    if let Some(metadata) = probed.metadata.get() {
        if let Some(revision) = metadata.current() {
            probed_visuals = revision.visuals().to_vec();
            probed_tags = revision.tags().to_vec();
        }
    }

    let mut format = probed.format;
    let mut title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut artist = "Unknown Artist".to_string();
    let mut duration = None;
    let mut title_found = false;
    let mut artist_found = false;

    // Read metadata, preferring format metadata as before. Cloned so the
    // borrow ends before later `format.metadata()` / `format.tracks()` calls.
    let format_visuals: Vec<Visual> = match format.metadata().current() {
        Some(metadata) => {
            for tag in metadata.tags() {
                // Use tag.key (String) for comparison since StandardTagKey variants may differ
                let key_str = tag.key.to_lowercase();
                if key_str.contains("title") {
                    title = tag.value.to_string();
                    title_found = true;
                } else if key_str.contains("artist") || key_str.contains("performer") {
                    artist = tag.value.to_string();
                    artist_found = true;
                }
            }
            metadata.visuals().to_vec()
        }
        None => Vec::new(),
    };

    // Fall back to probed metadata tags for any field the format lacked.
    if !title_found || !artist_found {
        for tag in &probed_tags {
            let key_str = tag.key.to_lowercase();
            if !title_found && key_str.contains("title") {
                title = tag.value.to_string();
                title_found = true;
            } else if !artist_found
                && (key_str.contains("artist") || key_str.contains("performer"))
            {
                artist = tag.value.to_string();
                artist_found = true;
            }
        }
    }

    // Artwork: probed visuals first, then format visuals.
    let mut all_visuals = probed_visuals;
    all_visuals.extend(format_visuals);
    let artwork = visuals_to_data_url(&all_visuals);

    // Get duration from first audio track
    if let Some(track) = format.tracks().first() {
        if let Some(time_base) = track.codec_params.time_base {
            let n_frames = track.codec_params.n_frames.unwrap_or(0);
            if n_frames > 0 {
                // Calculate duration in milliseconds from time_base
                // time_base.numer/denom gives seconds per frame
                let seconds = (n_frames as f64 * time_base.numer as f64) / time_base.denom as f64;
                duration = Some((seconds * 1000.0) as u64);
            }
        }
    }

    Ok((title, artist, duration, artwork))
}

async fn get_song_from_db(pool: &Pool<Sqlite>, path: &Path) -> Result<Option<Song>, sqlx::Error> {
    let path_str = path.to_string_lossy().to_string();
    let row = sqlx::query(
        "SELECT id, title, artist, path, duration, source, downloaded_at FROM songs WHERE path = ?"
    )
    .bind(&path_str)
    .fetch_optional(pool)
    .await?;
    
    if let Some(row) = row {
        let source_str: String = row.get("source");
        let source = match source_str.as_str() {
            "youtube" => TrackSource::YouTube,
            "soundcloud" => TrackSource::SoundCloud,
            _ => TrackSource::Local,
        };
        
        Ok(Some(Song {
            id: row.get("id"),
            title: row.get("title"),
            artist: row.get("artist"),
            path: row.get("path"),
            duration: row.get::<Option<i64>, _>("duration").map(|d| d as u64),
            source,
            downloaded_at: row.get("downloaded_at"),
            artwork: None,
        }))
    } else {
        Ok(None)
    }
}

async fn start_watching(path: &Path, app: AppHandle, pool: Pool<Sqlite>) {
    let app_handle = app.clone();
    let watch_path = path.to_path_buf();
    
    let (tx, mut rx) = tokio::sync::mpsc::channel(100);
    
    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            let _ = tx.blocking_send(res);
        },
        Config::default(),
    ).map_err(|e| format!("Failed to create watcher: {}", e)).ok();
    
    if let Some(watcher) = watcher.as_mut() {
        watcher.watch(&watch_path, RecursiveMode::Recursive)
            .map_err(|e| format!("Failed to watch folder: {}", e)).ok();
    }
    
    // Store watcher
    {
        let watcher_state = app.state::<LibraryWatcher>();
        let mut watcher_guard = watcher_state.lock().unwrap();
        *watcher_guard = watcher;
    }
    
    // Process events
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            if let Ok(event) = event {
                handle_fs_event(event, &pool, &app_handle).await;
            }
        }
    });
}

async fn handle_fs_event(event: Event, pool: &Pool<Sqlite>, app: &AppHandle) {
    let audio_extensions = ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];
    
    for path in event.paths {
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if audio_extensions.contains(&ext.to_lowercase().as_str()) {
                    match event.kind {
                        EventKind::Create(_) | EventKind::Modify(_) => {
                            if let Ok(song) = extract_metadata(&path, pool).await {
                                let _ = app.emit("library-updated", &song);
                            }
                        }
                        EventKind::Remove(_) => {
                            let path_str = path.to_string_lossy().to_string();
                            sqlx::query("DELETE FROM songs WHERE path = ?")
                                .bind(&path_str)
                                .execute(pool)
                                .await
                                .ok();
                            let _ = app.emit("library-removed", &path_str);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

#[tauri::command]
pub async fn add_to_library(
    song: Song,
    db: State<'_, LibraryDb>,
) -> Result<(), String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };
    
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO songs (id, title, artist, path, duration, source, downloaded_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&song.id)
    .bind(&song.title)
    .bind(&song.artist)
    .bind(&song.path)
    .bind(song.duration.map(|d| d as i64))
    .bind(format!("{:?}", song.source).to_lowercase())
    .bind(&song.downloaded_at)
    .execute(&pool)
    .await
    .map_err(|e| format!("Database error: {}", e))?;
    
    Ok(())
}

#[tauri::command]
pub async fn import_files(
    paths: Vec<String>,
    app: AppHandle,
    db: State<'_, LibraryDb>,
) -> Result<Vec<Song>, String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };

    let audio_extensions = ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];

    let mut songs = Vec::new();
    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.is_file() {
            continue;
        }
        let has_audio_ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| audio_extensions.contains(&e.to_lowercase().as_str()))
            .unwrap_or(false);
        if !has_audio_ext {
            continue;
        }
        // Save a copy into the app saves folder so the library entry stays
        // valid even if the original file is later moved or deleted.
        let saved_path = match copy_into_saves(path).await {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Failed to save {} into app folder: {}", path_str, e);
                continue;
            }
        };
        match add_file_to_library(&pool, &saved_path).await {
            Ok(song) => {
                let _ = app.emit("library-updated", &song);
                songs.push(song);
            }
            Err(e) => {
                eprintln!("Failed to import {}: {}", path_str, e);
            }
        }
    }

    Ok(songs)
}

#[tauri::command]
pub async fn get_library(db: State<'_, LibraryDb>) -> Result<Vec<Song>, String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };
    
    let rows = sqlx::query(
        "SELECT id, title, artist, path, duration, source, downloaded_at FROM songs ORDER BY title"
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| format!("Database error: {}", e))?;
    
    let songs = rows
        .into_iter()
        .map(|row| {
            let source_str: String = row.get("source");
            let source = match source_str.as_str() {
                "youtube" => TrackSource::YouTube,
                "soundcloud" => TrackSource::SoundCloud,
                _ => TrackSource::Local,
            };
            
            Song {
                id: row.get("id"),
                title: row.get("title"),
                artist: row.get("artist"),
                path: row.get("path"),
                duration: row.get::<Option<i64>, _>("duration").map(|d| d as u64),
                source,
                downloaded_at: row.get("downloaded_at"),
                artwork: None,
            }
        })
        .collect();
    
    Ok(songs)
}

#[tauri::command]
pub async fn remove_from_library(
    song_id: String,
    db: State<'_, LibraryDb>,
) -> Result<(), String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };

    // Look up the file path first so an app-owned copy in saves can be cleaned up.
    let path_opt: Option<String> = sqlx::query_scalar("SELECT path FROM songs WHERE id = ?")
        .bind(&song_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

    sqlx::query("DELETE FROM songs WHERE id = ?")
        .bind(&song_id)
        .execute(&pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;

    // Delete the file only if it is the app's own copy inside the saves
    // folder — never touch files at their original external location.
    if let Some(path_str) = path_opt {
        let path = PathBuf::from(&path_str);
        let saves_dir = get_saves_dir();
        let saves_canonical = saves_dir.canonicalize().unwrap_or_else(|_| saves_dir.clone());
        if let Ok(path_canonical) = path.canonicalize() {
            if path_canonical.starts_with(&saves_canonical) {
                if let Err(e) = std::fs::remove_file(&path) {
                    eprintln!("Failed to delete saved file {}: {}", path.display(), e);
                }
            }
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn get_song(
    song_id: String,
    db: State<'_, LibraryDb>,
) -> Result<Option<Song>, String> {
    let pool = {
        let db_guard = db.lock().unwrap();
        db_guard.as_ref().ok_or("Database not initialized")?.clone()
    };
    
    let row = sqlx::query(
        "SELECT id, title, artist, path, duration, source, downloaded_at FROM songs WHERE id = ?"
    )
    .bind(&song_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| format!("Database error: {}", e))?;

    if let Some(row) = row {
        let source_str: String = row.get("source");
        let source = match source_str.as_str() {
            "youtube" => TrackSource::YouTube,
            "soundcloud" => TrackSource::SoundCloud,
            _ => TrackSource::Local,
        };

        Ok(Some(Song {
            id: row.get("id"),
            title: row.get("title"),
            artist: row.get("artist"),
            path: row.get("path"),
            duration: row.get::<Option<i64>, _>("duration").map(|d| d as u64),
            source,
            downloaded_at: row.get("downloaded_at"),
            artwork: None,
        }))
    } else {
        Ok(None)
    }
}

/// Lazily extract embedded cover art for a single file (per-play).
/// Returns a `data:` URL, or `None` when the file is missing, unreadable,
/// or has no usable artwork. Artwork is never stored in the database.
#[tauri::command]
pub async fn get_song_artwork(path: String) -> Result<Option<String>, String> {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file_path = Path::new(&path);
    if !file_path.is_file() {
        return Ok(None);
    }

    // NOTE: symphonia-core 0.5.5 has no `MediaSourceStream::new_file`;
    // use the same File::open + MediaSourceStream::new pattern as
    // `read_audio_metadata`.
    let source = match std::fs::File::open(file_path) {
        Ok(f) => f,
        Err(_) => return Ok(None),
    };
    let mss = MediaSourceStream::new(Box::new(source), Default::default());

    let hint = Hint::new();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();

    let mut probed = match symphonia::default::get_probe().format(
        &hint,
        mss,
        &format_opts,
        &metadata_opts,
    ) {
        Ok(p) => p,
        Err(_) => return Ok(None),
    };

    // Clone probed (chained) visuals BEFORE moving `probed.format` out.
    let mut visuals: Vec<Visual> = Vec::new();
    if let Some(metadata) = probed.metadata.get() {
        if let Some(revision) = metadata.current() {
            visuals = revision.visuals().to_vec();
        }
    }

    let mut format = probed.format;
    if let Some(revision) = format.metadata().current() {
        visuals.extend(revision.visuals().iter().cloned());
    }

    Ok(visuals_to_data_url(&visuals))
}

/// Result of a Library export to a user-chosen folder.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub copied: usize,
    pub skipped: usize,
    pub folder: String,
    pub json_path: String,
}

/// Return a path inside `dir` based on `sanitized_name` that does not exist yet,
/// appending ` (2)`, ` (3)`, ... before the extension on collisions. The caller
/// must pass a name with no path separators (sanitized via `Path::file_name`).
fn unique_export_destination(dir: &Path, sanitized_name: &std::ffi::OsStr) -> PathBuf {
    let initial = dir.join(sanitized_name);
    if !initial.exists() {
        return initial;
    }

    let name = Path::new(sanitized_name);
    let stem = name
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let ext = name
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();

    for n in 2..10000u32 {
        let candidate_name = if ext.is_empty() {
            format!("{} ({})", stem, n)
        } else {
            format!("{} ({}).{}", stem, n, ext)
        };
        let candidate = dir.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }

    // Fallback for an absurd number of collisions: timestamp suffix.
    dir.join(format!(
        "{}-{}",
        stem,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ))
}

/// Export the Library to a user-chosen folder: copy every audio source file and
/// write the JSON manifest. Existing files are never overwritten — collisions
/// get a ` (n)` suffix. Returns the copy/skip counts and the paths written.
#[tauri::command]
pub async fn export_to_folder(
    folder: String,
    json_name: String,
    json_content: String,
    sources: Vec<String>,
) -> Result<ExportResult, String> {
    if folder.trim().is_empty() {
        return Err("Export folder must not be empty".to_string());
    }

    let folder_path = PathBuf::from(&folder);
    std::fs::create_dir_all(&folder_path)
        .map_err(|e| format!("Failed to create export folder: {}", e))?;

    let audio_extensions = ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];
    let mut copied = 0usize;
    let mut skipped = 0usize;

    for source in &sources {
        let src = Path::new(source);
        let is_audio = src.is_file()
            && src
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| audio_extensions.contains(&e.to_lowercase().as_str()))
                .unwrap_or(false);
        if !is_audio {
            skipped += 1;
            continue;
        }

        // Strip any directory components so only the basename is used.
        let file_name = match src.file_name() {
            Some(n) => n,
            None => {
                skipped += 1;
                continue;
            }
        };

        let dest = unique_export_destination(&folder_path, file_name);
        match std::fs::copy(src, &dest) {
            Ok(_) => copied += 1,
            Err(e) => {
                eprintln!("Failed to export {}: {}", source, e);
                skipped += 1;
            }
        }
    }

    // Sanitize the JSON name down to its basename, then write without overwriting.
    let json_file_name = Path::new(&json_name)
        .file_name()
        .ok_or_else(|| "Invalid export JSON name".to_string())?;
    let json_path = unique_export_destination(&folder_path, json_file_name);
    std::fs::write(&json_path, &json_content)
        .map_err(|e| format!("Failed to write export JSON: {}", e))?;

    Ok(ExportResult {
        copied,
        skipped,
        folder: folder.clone(),
        json_path: json_path.to_string_lossy().into_owned(),
    })
}

