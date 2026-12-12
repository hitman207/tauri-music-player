use crate::models::{Song, TrackSource};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use sqlx::{Pool, Sqlite, Row};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use walkdir::WalkDir;

type LibraryDb = Arc<Mutex<Option<Pool<Sqlite>>>>;
type LibraryWatcher = Arc<Mutex<Option<RecommendedWatcher>>>;

pub fn init_library_watcher(app: &AppHandle) {
    let db = init_database().ok();
    app.manage(LibraryDb::new(Arc::new(Mutex::new(db))));
    app.manage(LibraryWatcher::new(Arc::new(Mutex::new(None))));
}

fn init_database() -> Result<Pool<Sqlite>, sqlx::Error> {
    let db_path = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tauri-music-player")
        .join("library.db");
    
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    
    let pool = Pool::<Sqlite>::connect_lazy(&format!("sqlite:{}", db_path.display()))?;
    
    // Run migrations
    tauri::async_runtime::block_on(async {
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
        
        Ok::<_, sqlx::Error>(())
    })?;
    
    Ok(pool)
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
    start_watching(&path, app, db).await;
    
    Ok(songs)
}

async fn extract_metadata(path: &Path, pool: &Pool<Sqlite>) -> Result<Song, String> {
    // Try to read from database first
    if let Ok(Some(song)) = get_song_from_db(pool, path).await {
        return Ok(song);
    }
    
    // Extract metadata using rodio/symphonia
    let (title, artist, duration) = read_audio_metadata(path).await?;
    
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

async fn read_audio_metadata(path: &Path) -> Result<(String, String, Option<u64>), String> {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    
    let source = std::fs::File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let mss = MediaSourceStream::new(Box::new(source), Default::default());
    
    let hint = Hint::new();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();
    
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .map_err(|e| format!("Failed to probe format: {}", e))?;
    
    let mut format = probed.format;
    let mut title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut artist = "Unknown Artist".to_string();
    let mut duration = None;
    
    // Read metadata
    if let Some(metadata) = format.metadata().current() {
        for (key, value) in metadata.tags() {
            match key.as_str() {
                "title" => title = value.to_string(),
                "artist" => artist = value.to_string(),
                _ => {}
            }
        }
    }
    
    // Get duration from first audio track
    if let Some(track) = format.tracks().first() {
        if let Some(time_base) = track.codec_params.time_base {
            let n_frames = track.codec_params.n_frames.unwrap_or(0);
            if n_frames > 0 {
                duration = Some(
                    (n_frames as f64 * time_base.calc_time(n_frames).unwrap_or_default() as f64) as u64
                );
            }
        }
    }
    
    Ok((title, artist, duration))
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
        }))
    } else {
        Ok(None)
    }
}

async fn start_watching(path: &Path, app: AppHandle, db: State<'_, LibraryDb>) {
    let watcher_db = db.inner().clone();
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
        let mut watcher_guard = app.state::<LibraryWatcher>().inner().lock().unwrap();
        *watcher_guard = watcher;
    }
    
    // Process events
    let pool = {
        let db_guard = watcher_db.lock().unwrap();
        db_guard.as_ref().map(|p| p.clone())
    };
    
    if let Some(pool) = pool {
        tauri::async_runtime::spawn(async move {
            while let Some(event) = rx.recv().await {
                if let Ok(event) = event {
                    handle_fs_event(event, &pool, &app_handle).await;
                }
            }
        });
    }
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
    
    sqlx::query("DELETE FROM songs WHERE id = ?")
        .bind(&song_id)
        .execute(&pool)
        .await
        .map_err(|e| format!("Database error: {}", e))?;
    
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
        }))
    } else {
        Ok(None)
    }
}

