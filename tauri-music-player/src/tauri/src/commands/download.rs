use crate::models::{DownloadProgress, DownloadStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::process::Command;
use tokio::sync::mpsc;

type DownloadManager = Arc<Mutex<HashMap<String, DownloadHandle>>>;

struct DownloadHandle {
    cancel_tx: mpsc::Sender<()>,
    progress: DownloadProgress,
}

pub fn init_download_manager(app: &AppHandle) {
    app.manage(DownloadManager::default());
}

#[tauri::command]
pub async fn download(
    url: String,
    path: String,
    quality: String,
    app: AppHandle,
    manager: State<'_, DownloadManager>,
) -> Result<String, String> {
    let download_id = uuid::Uuid::new_v4().to_string();
    
    let (cancel_tx, mut cancel_rx) = mpsc::channel(1);
    
    let progress = DownloadProgress {
        url: url.clone(),
        progress: 0.0,
        status: DownloadStatus::Starting,
        speed: None,
        eta: None,
    };
    
    // Store the download handle
    {
        let mut mgr = manager.lock().unwrap();
        mgr.insert(
            download_id.clone(),
            DownloadHandle {
                cancel_tx,
                progress: progress.clone(),
            },
        );
    }
    
    // Emit initial progress
    let _ = app.emit("download-progress", &progress);
    
    let quality_format = match quality.as_str() {
        "best" => "bestaudio/best",
        "high" => "bestaudio[ext=m4a]/bestaudio/best",
        "medium" => "bestaudio[ext=mp3]/bestaudio/best",
        "low" => "worstaudio/worst",
        _ => "bestaudio/best",
    };
    
    let output_template = format!("{}/%(title)s.%(ext)s", path);
    
    let mut cmd = Command::new("yt-dlp")
        .args([
            "-f", quality_format,
            "-o", &output_template,
            "--extract-audio",
            "--audio-format", "mp3",
            "--audio-quality", "192K",
            "--embed-thumbnail",
            "--add-metadata",
            "--progress",
            "--newline",
            &url,
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn yt-dlp: {}", e))?;
    
    let stdout = cmd.stdout.take().ok_or("Failed to capture stdout")?;
    let stderr = cmd.stderr.take().ok_or("Failed to capture stderr")?;
    
    let app_clone = app.clone();
    let download_id_clone = download_id.clone();
    let manager_clone = manager.inner().clone();
    
    // Read stdout for progress
    tokio::spawn(async move {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let reader = BufReader::new(stdout);
        let mut lines = reader.lines();
        
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(progress_update) = parse_progress(&line) {
                let mut mgr = manager_clone.lock().unwrap();
                if let Some(handle) = mgr.get_mut(&download_id_clone) {
                    handle.progress.progress = progress_update.progress;
                    handle.progress.status = progress_update.status;
                    handle.progress.speed = progress_update.speed;
                    handle.progress.eta = progress_update.eta;
                    
                    let _ = app_clone.emit("download-progress", &handle.progress);
                }
            }
            
            // Check for cancellation
            if cancel_rx.try_recv().is_ok() {
                let _ = cmd.kill().await;
                break;
            }
        }
    });
    
    // Wait for completion
    let status = cmd.wait().await.map_err(|e| format!("Download failed: {}", e))?;
    
    let mut mgr = manager.lock().unwrap();
    if let Some(mut handle) = mgr.remove(&download_id) {
        if status.success() {
            handle.progress.status = DownloadStatus::Complete;
            handle.progress.progress = 100.0;
            let _ = app.emit("download-progress", &handle.progress);
            let _ = app.emit("download-complete", &handle.progress);
            Ok(handle.progress.url)
        } else {
            let stderr_str = String::from_utf8_lossy(&stderr);
            handle.progress.status = DownloadStatus::Failed;
            let _ = app.emit("download-progress", &handle.progress);
            Err(format!("Download failed: {}", stderr_str))
        }
    } else {
        Err("Download handle not found".to_string())
    }
}

#[tauri::command]
pub async fn cancel_download(
    download_id: String,
    app: AppHandle,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    let mut mgr = manager.lock().unwrap();
    if let Some(handle) = mgr.remove(&download_id) {
        let _ = handle.cancel_tx.send(()).await;
        handle.progress.status = DownloadStatus::Cancelled;
        let _ = app.emit("download-progress", &handle.progress);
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

fn parse_progress(line: &str) -> Option<DownloadProgress> {
    // yt-dlp progress line format: [download]  50.0% of 10.00MiB at 1.00MiB/s ETA 00:05
    if line.contains("[download]") && line.contains("%") {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let progress_str = parts[1].trim_end_matches('%');
            if let Ok(progress) = progress_str.parse::<f32>() {
                let speed = parts.get(5).map(|s| s.to_string());
                let eta = parts.get(7).map(|s| s.to_string());
                
                return Some(DownloadProgress {
                    url: String::new(), // Will be filled by caller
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