use crate::models::PlaybackState;
use rodio::{Decoder, OutputStream, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct PlaybackEngine {
    sink: Option<Sink>,
    stream: Option<OutputStream>,
    state: Arc<Mutex<PlaybackState>>,
    start_time: Option<Instant>,
    paused_duration: Duration,
    current_file: Option<String>,
    volume: f32,
}

impl PlaybackEngine {
    fn new() -> Result<Self, String> {
        let (stream, stream_handle) = OutputStream::try_default()
            .map_err(|e| format!("Failed to create audio output stream: {}", e))?;
        
        let sink = Sink::try_new(&stream_handle)
            .map_err(|e| format!("Failed to create audio sink: {}", e))?;
        
        let state = Arc::new(Mutex::new(PlaybackState {
            playing: false,
            position: 0,
            duration: 0,
            volume: 1.0,
        }));
        
        Ok(Self {
            sink: Some(sink),
            stream: Some(stream),
            state,
            start_time: None,
            paused_duration: Duration::ZERO,
            current_file: None,
            volume: 1.0,
        })
    }
    
    fn play_file(&mut self, file_path: &str) -> Result<(), String> {
        let file = File::open(file_path).map_err(|e| format!("Failed to open file: {}", e))?;
        let reader = BufReader::new(file);
        let source = Decoder::new(reader).map_err(|e| format!("Failed to decode audio: {}", e))?;
        
        let duration = source.total_duration().unwrap_or(Duration::ZERO);
        
        if let Some(sink) = &self.sink {
            sink.stop();
            sink.append(source);
            sink.set_volume(self.volume);
            
            self.current_file = Some(file_path.to_string());
            self.start_time = Some(Instant::now());
            self.paused_duration = Duration::ZERO;
            
            let mut state = self.state.lock().unwrap();
            state.playing = true;
            state.position = 0;
            state.duration = duration.as_millis() as u64;
            state.volume = self.volume;
        }
        
        Ok(())
    }
    
    fn pause(&mut self) {
        if let Some(sink) = &self.sink {
            if !sink.is_paused() {
                sink.pause();
                if let Some(start) = self.start_time {
                    self.paused_duration += start.elapsed();
                }
                let mut state = self.state.lock().unwrap();
                state.playing = false;
            }
        }
    }
    
    fn resume(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                self.start_time = Some(Instant::now());
                let mut state = self.state.lock().unwrap();
                state.playing = true;
            }
        }
    }
    
    fn stop(&mut self) {
        if let Some(sink) = &self.sink {
            sink.stop();
            self.current_file = None;
            self.start_time = None;
            self.paused_duration = Duration::ZERO;
            let mut state = self.state.lock().unwrap();
            state.playing = false;
            state.position = 0;
        }
    }
    
    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(sink) = &self.sink {
            sink.set_volume(self.volume);
        }
        let mut state = self.state.lock().unwrap();
        state.volume = self.volume;
    }
    
    fn get_state(&self) -> PlaybackState {
        let mut state = self.state.lock().unwrap().clone();
        
        if state.playing {
            if let Some(start) = self.start_time {
                state.position = (self.paused_duration + start.elapsed()).as_millis() as u64;
                if state.position > state.duration {
                    state.position = state.duration;
                }
            }
        }
        
        state
    }
    
    fn seek(&mut self, position: Duration) -> Result<(), String> {
        // Note: rodio doesn't support seeking directly on Sink
        // We'd need to recreate the source for seeking
        // This is a limitation - for now we just update the position
        if let Some(sink) = &self.sink {
            let mut state = self.state.lock().unwrap();
            state.position = position.as_millis() as u64;
            if state.position > state.duration {
                state.position = state.duration;
            }
        }
        Ok(())
    }
}

type PlaybackEngineState = Arc<Mutex<Option<PlaybackEngine>>>;

pub fn init_playback_state(app: &AppHandle) {
    let engine = PlaybackEngine::new().ok();
    app.manage(PlaybackEngineState::new(Arc::new(Mutex::new(engine))));
    
    // Start position update timer
    let app_handle = app.clone();
    let engine_state = app.state::<PlaybackEngineState>().inner().clone();
    
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        loop {
            interval.tick().await;
            let engine_guard = engine_state.lock().unwrap();
            if let Some(engine) = engine_guard.as_ref() {
                let state = engine.get_state();
                let _ = app_handle.emit("playback-state", &state);
            }
        }
    });
}

#[tauri::command]
pub async fn play(
    file_path: String,
    engine: State<'_, PlaybackEngineState>,
) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.play_file(&file_path)
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn pause(engine: State<'_, PlaybackEngineState>) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.pause();
        Ok(())
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn stop(engine: State<'_, PlaybackEngineState>) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.stop();
        Ok(())
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn set_volume(
    volume: f32,
    engine: State<'_, PlaybackEngineState>,
) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.set_volume(volume);
        Ok(())
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn get_volume(engine: State<'_, PlaybackEngineState>) -> Result<f32, String> {
    let engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_ref() {
        Ok(engine.volume)
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn get_duration(engine: State<'_, PlaybackEngineState>) -> Result<u64, String> {
    let engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_ref() {
        let state = engine.get_state();
        Ok(state.duration)
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn get_position(engine: State<'_, PlaybackEngineState>) -> Result<u64, String> {
    let engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_ref() {
        let state = engine.get_state();
        Ok(state.position)
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn seek(
    position: u64,
    engine: State<'_, PlaybackEngineState>,
) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.seek(Duration::from_millis(position))
    } else {
        Err("Playback engine not initialized".to_string())
    }
}

#[tauri::command]
pub async fn get_state(engine: State<'_, PlaybackEngineState>) -> Result<PlaybackState, String> {
    let engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_ref() {
        Ok(engine.get_state())
    } else {
        Err("Playback engine not initialized".to_string())
    }
}