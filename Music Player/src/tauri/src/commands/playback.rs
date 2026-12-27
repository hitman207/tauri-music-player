use crate::models::PlaybackState;
use rodio::{Decoder, OutputStream, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, SampleBuffer, SignalSpec};
use symphonia::core::codecs::{Decoder as CoreDecoder, DecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time as SymTime, TimeBase};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct PlaybackEngine {
    sink: Option<Sink>,
    _stream: Option<OutputStream>,
    state: Arc<Mutex<PlaybackState>>,
    start_time: Option<Instant>,
    paused_duration: Duration,
    current_file: Option<String>,
    volume: f32,
}

// SAFETY: PlaybackEngine is protected by Mutex when shared across threads.
// The inner Sink/OutputStream from rodio use raw pointers internally but are
// only accessed from the thread that created them (via Mutex-guarded commands).
// We never move the engine between threads without locking.
unsafe impl Send for PlaybackEngine {}
unsafe impl Sync for PlaybackEngine {}

/// Fallback duration probe for formats (e.g. MP3/Vorbis) where rodio's
/// symphonia decoder returns `total_duration() == None`.
/// Best-effort: returns 0 on any error. Mirrors `read_audio_metadata`
/// in library.rs.
fn probe_duration_ms(path: &str) -> u64 {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return 0,
    };
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let hint = Hint::new();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();

    let probed = match symphonia::default::get_probe().format(
        &hint,
        mss,
        &format_opts,
        &metadata_opts,
    ) {
        Ok(p) => p,
        Err(_) => return 0,
    };
    let format = probed.format;

    if let Some(track) = format.tracks().first() {
        if let Some(time_base) = track.codec_params.time_base {
            let n_frames = track.codec_params.n_frames.unwrap_or(0);
            if n_frames > 0 {
                let seconds =
                    (n_frames as f64 * time_base.numer as f64) / time_base.denom as f64;
                return (seconds * 1000.0) as u64;
            }
        }
    }

    0
}

/// A `rodio::Source` backed directly by symphonia packet decode.
///
/// Packets come from the format reader one at a time and are decoded into an
/// interleaved `i16` buffer that the iterator drains before refilling.
/// Because the demuxer is kept alive, this source also supports
/// packet-level seeking: the format reader jumps near the target and at
/// most a packet or so of residual frames is decode-dropped, instead of
/// decoding and discarding everything from the start of the file.
struct SeekableSource {
    decoder: Box<dyn CoreDecoder>,
    format: Box<dyn FormatReader>,
    buffer: SampleBuffer<i16>,
    offset: usize,
    spec: SignalSpec,
    track_id: u32,
    time_base: Option<TimeBase>,
    total_duration: Option<Duration>,
    eof: bool,
}

impl SeekableSource {
    fn new(file: File, extension: Option<&str>) -> Result<Self, String> {
        // RAW File (not BufReader): its `MediaSource` knows the byte length,
        // which some demuxers need for coarse byte-offset seeks.
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }
        let format_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let mut probed = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .map_err(|e| format!("Failed to probe audio format: {}", e))?;

        let track = probed
            .format
            .default_track()
            .ok_or("no streams")?
            .clone();
        let track_id = track.id;
        let time_base = track.codec_params.time_base;
        let total_duration =
            match (track.codec_params.time_base, track.codec_params.n_frames) {
                (Some(tb), Some(n_frames)) => {
                    Some(Duration::from(tb.calc_time(n_frames)))
                }
                _ => None,
            };

        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| format!("Failed to create decoder: {}", e))?;

        // Prime one packet so `spec`/`buffer` are valid before playback.
        // A few bad packets in a row are tolerated; more than 3 is fatal.
        let mut decode_errors = 0usize;
        let (spec, buffer) = loop {
            let packet = probed
                .format
                .next_packet()
                .map_err(|e| format!("Failed to read packet: {}", e))?;
            if packet.track_id() != track_id {
                continue;
            }
            match decoder.decode(&packet) {
                Ok(decoded) => break Self::filled_buffer(decoded),
                Err(SymError::DecodeError(_)) => {
                    decode_errors += 1;
                    if decode_errors > 3 {
                        return Err(
                            "Failed to decode audio: too many decode errors".to_string()
                        );
                    }
                }
                Err(e) => return Err(format!("Failed to decode audio: {}", e)),
            }
        };

        Ok(Self {
            decoder,
            format: probed.format,
            buffer,
            offset: 0,
            spec,
            track_id,
            time_base,
            total_duration,
            eof: false,
        })
    }

    /// Copy a decoded packet into an interleaved sample buffer, capturing
    /// the signal spec first so it stays valid for the buffer's lifetime.
    fn filled_buffer(decoded: AudioBufferRef<'_>) -> (SignalSpec, SampleBuffer<i16>) {
        let spec = *decoded.spec();
        let mut buffer = SampleBuffer::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        (spec, buffer)
    }

    /// Decode the next packet on our track into the buffer. Returns false
    /// when the stream is exhausted or decoding fails unrecoverably.
    fn refill(&mut self) -> bool {
        let mut decode_errors = 0usize;
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(_) => {
                    self.eof = true;
                    return false;
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let (spec, buffer) = Self::filled_buffer(decoded);
                    self.spec = spec;
                    self.buffer = buffer;
                    self.offset = 0;
                    return true;
                }
                Err(SymError::DecodeError(_)) => {
                    decode_errors += 1;
                    if decode_errors > 3 {
                        return false;
                    }
                }
                // ResetRequired and everything else: treat as end of stream.
                Err(_) => return false,
            }
        }
    }

    fn seek_to(&mut self, target: Duration) -> Result<Duration, String> {
        self.seek_to_mode(SeekMode::Coarse, target)
    }

    /// Packet-level seek via the format reader. Returns the landed
    /// position, which for an accurate seek is at most a packet before
    /// `target` (the residual frames are dropped here), and for a coarse
    /// seek may be just past it.
    fn seek_to_mode(
        &mut self,
        mode: SeekMode,
        target: Duration,
    ) -> Result<Duration, String> {
        let seeked = self
            .format
            .seek(
                mode,
                SeekTo::Time {
                    time: SymTime::from(target),
                    track_id: None,
                },
            )
            .map_err(|e| format!("seek: {}", e))?;

        self.decoder.reset();
        // Buffered samples belong to the pre-seek position; drop them.
        self.offset = self.buffer.len();
        // Clear any EOF latch, or a source that once ran dry would stay
        // dead after a successful seek.
        self.eof = false;

        let tb = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == seeked.track_id)
            .and_then(|t| t.codec_params.time_base)
            .or(self.time_base);
        let landed = tb.map(|tb| Duration::from(tb.calc_time(seeked.actual_ts)));

        if seeked.actual_ts >= seeked.required_ts {
            // Coarse seek landed at or past the target: start playing
            // from the next packet at the landed position.
            if !self.refill() {
                return Err("seek: EOF at target".to_string());
            }
            return Ok(landed.unwrap_or(target));
        }

        // Landed before the target: decode-and-drop the residual frames.
        let residual_ts = seeked.required_ts - seeked.actual_ts;
        let mut frames_left: u64 = match tb {
            Some(tb) => {
                (residual_ts as u128 * tb.numer as u128 * self.spec.rate as u128
                    / tb.denom as u128) as u64
            }
            None => residual_ts,
        };
        while frames_left > 0 {
            if !self.refill() {
                return Err("seek: past EOF".to_string());
            }
            let channels = self.spec.channels.count() as u64;
            if channels == 0 {
                return Err("seek: empty packet".to_string());
            }
            let packet_frames = self.buffer.len() as u64 / channels;
            if packet_frames == 0 {
                return Err("seek: empty packet".to_string());
            }
            let drop = frames_left.min(packet_frames);
            self.offset += (drop * channels) as usize;
            frames_left -= drop;
        }
        Ok(landed.unwrap_or(target))
    }
}

impl Iterator for SeekableSource {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        loop {
            if self.offset < self.buffer.len() {
                let sample = self.buffer.samples()[self.offset];
                self.offset += 1;
                return Some(sample);
            }
            if self.eof || !self.refill() {
                return None;
            }
        }
    }
}

impl Source for SeekableSource {
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.buffer.len() - self.offset)
    }

    fn channels(&self) -> u16 {
        self.spec.channels.count() as u16
    }

    fn sample_rate(&self) -> u32 {
        self.spec.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }
}

/// Open `path` as a `SeekableSource`. The probe hint is derived from the
/// path extension when there is one.
fn open_seekable(path: &str) -> Result<SeekableSource, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let extension = Path::new(path).extension().and_then(|e| e.to_str());
    SeekableSource::new(file, extension)
}

impl PlaybackEngine {
    fn new() -> Result<Self, String> {
        let (stream, stream_handle) = OutputStream::try_default()
            .map_err(|e| format!("Failed to create audio output stream: {}", e))?;

        let sink = Sink::try_new(&stream_handle)
            .map_err(|e| format!("Failed to create audio sink: {}", e))?;
        sink.set_volume(0.5);

        let state = Arc::new(Mutex::new(PlaybackState {
            playing: false,
            position: 0,
            duration: 0,
            volume: 0.5,
            current_path: None,
        }));

        Ok(Self {
            sink: Some(sink),
            _stream: Some(stream),
            state,
            start_time: None,
            paused_duration: Duration::ZERO,
            current_file: None,
            volume: 0.5,
        })
    }

    fn play_file(&mut self, file_path: &str) -> Result<(), String> {
        // Prepare the new source fully BEFORE stopping current playback.
        // Prefer the packet-seekable source; fall back to rodio's decoder
        // (fresh open) if probing/decoding with symphonia directly fails.
        enum PreparedPlay {
            Fast(SeekableSource),
            Legacy(Decoder<BufReader<File>>),
        }

        let (prepared, mut duration) = match open_seekable(file_path) {
            Ok(source) => {
                let duration = source.total_duration().unwrap_or(Duration::ZERO);
                (PreparedPlay::Fast(source), duration)
            }
            Err(_) => {
                let file = File::open(file_path)
                    .map_err(|e| format!("Failed to open file: {}", e))?;
                let source = Decoder::new(BufReader::new(file))
                    .map_err(|e| format!("Failed to decode audio: {}", e))?;
                let duration = source.total_duration().unwrap_or(Duration::ZERO);
                (PreparedPlay::Legacy(source), duration)
            }
        };

        if duration.is_zero() {
            let probed_ms = probe_duration_ms(file_path);
            if probed_ms > 0 {
                duration = Duration::from_millis(probed_ms);
            }
        }

        if let Some(sink) = &self.sink {
            sink.stop();
            match prepared {
                PreparedPlay::Fast(source) => sink.append(source),
                PreparedPlay::Legacy(source) => sink.append(source),
            }
            sink.play();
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
                self.start_time = None;
                let duration_ms = self.state.lock().unwrap().duration;
                if duration_ms > 0 {
                    let max = Duration::from_millis(duration_ms);
                    if self.paused_duration > max {
                        self.paused_duration = max;
                    }
                }
                let mut state = self.state.lock().unwrap();
                state.playing = false;
                state.position = self.paused_duration.as_millis() as u64;
            }
        }
    }

    fn resume(&mut self) {
        let sink_missing_or_empty = match &self.sink {
            Some(sink) => sink.empty(),
            None => true,
        };
        if self.current_file.is_none() || sink_missing_or_empty {
            self.settle_ended();
            return;
        }
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                self.start_time = Some(Instant::now());
                let mut state = self.state.lock().unwrap();
                state.playing = true;
            }
        }
    }

    fn current_position_duration(&self) -> Duration {
        if let Some(start) = self.start_time {
            self.paused_duration + start.elapsed()
        } else {
            self.paused_duration
        }
    }

    fn settle_ended(&mut self) {
        let duration_ms = self.state.lock().unwrap().duration;
        let end = if duration_ms > 0 {
            Duration::from_millis(duration_ms)
        } else {
            self.current_position_duration()
        };
        self.paused_duration = end;
        self.start_time = None;
        let mut state = self.state.lock().unwrap();
        state.playing = false;
        state.position = end.as_millis() as u64;
    }

    fn settle_if_eof(&mut self) -> bool {
        if self.current_file.is_none() {
            return false;
        }
        let sink_at_eof = match &self.sink {
            Some(sink) => !sink.is_paused() && sink.empty(),
            None => return false,
        };
        if !sink_at_eof {
            return false;
        }
        if !self.state.lock().unwrap().playing {
            return false;
        }
        self.settle_ended();
        true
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
        state.current_path = self.current_file.clone();

        if state.playing {
            if let Some(start) = self.start_time {
                state.position = (self.paused_duration + start.elapsed()).as_millis() as u64;
                if state.duration > 0 && state.position > state.duration {
                    state.position = state.duration;
                }
            }
        }

        state
    }

    fn seek(&mut self, position: Duration) -> Result<(), String> {
        // 1. Snapshot BEFORE touching sink.
        let path = self
            .current_file
            .clone()
            .ok_or("Nothing to seek: no file loaded")?;
        if self.sink.is_none() {
            return Err("Playback engine not initialized".to_string());
        }
        let (was_playing, duration_ms) = {
            let state = self.state.lock().unwrap();
            (state.playing, state.duration)
        };

        // 2. Clamp target only if duration is known.
        let mut target = position;
        if duration_ms > 0 && target.as_millis() as u64 > duration_ms {
            target = Duration::from_millis(duration_ms);
        }

        // 2b. Exact-end (or beyond, clamped above): settle directly without
        // decoding/appending an exhausted source.
        if duration_ms > 0 && target >= Duration::from_millis(duration_ms) {
            if let Some(sink) = &self.sink {
                sink.stop();
                sink.pause();
            }
            self.start_time = None;
            self.paused_duration = Duration::from_millis(duration_ms);
            let mut state = self.state.lock().unwrap();
            state.playing = false;
            state.position = duration_ms;
            return Ok(());
        }

        // 3. Prepare the seeked source BEFORE sink.stop(), so a failure
        // here leaves current playback untouched. Try packet-level seeks
        // first (coarse, then accurate on a fresh source); if both fail,
        // fall back to reopening and decode-skipping from the start.
        enum PreparedSeek {
            Fast(SeekableSource, Duration),
            Legacy(Decoder<BufReader<File>>),
            PastEof,
        }

        let mut prepared: Option<PreparedSeek> = None;
        if let Ok(mut source) = open_seekable(&path) {
            if let Ok(landed) = source.seek_to(target) {
                prepared = Some(PreparedSeek::Fast(source, landed));
            }
        }
        if prepared.is_none() {
            if let Ok(mut source) = open_seekable(&path) {
                if let Ok(landed) = source.seek_to_mode(SeekMode::Accurate, target) {
                    prepared = Some(PreparedSeek::Fast(source, landed));
                }
            }
        }
        let prepared = match prepared {
            Some(prepared) => prepared,
            None => {
                let file = File::open(&path)
                    .map_err(|e| format!("Failed to open file: {}", e))?;
                let mut source = Decoder::new(BufReader::new(file))
                    .map_err(|e| format!("Failed to decode audio: {}", e))?;

                let samples_to_skip = (target.as_nanos()
                    * source.sample_rate() as u128
                    * source.channels() as u128
                    / 1_000_000_000) as usize;
                if samples_to_skip > 0 && source.nth(samples_to_skip - 1).is_none() {
                    PreparedSeek::PastEof
                } else {
                    PreparedSeek::Legacy(source)
                }
            }
        };

        // 4/5. Swap the source on the sink.
        let position;
        {
            let sink = self.sink.as_ref().unwrap();
            sink.stop();
            match prepared {
                PreparedSeek::PastEof => {
                    // KEEP current_file so seek-back works; do not call stop().
                    sink.pause();
                    self.start_time = None;
                    let end = if duration_ms > 0 {
                        Duration::from_millis(duration_ms)
                    } else {
                        target
                    };
                    self.paused_duration = end;
                    let mut state = self.state.lock().unwrap();
                    state.playing = false;
                    state.position = end.as_millis() as u64;
                    return Ok(());
                }
                PreparedSeek::Fast(source, landed) => {
                    sink.append(source);
                    position = landed;
                }
                PreparedSeek::Legacy(source) => {
                    sink.append(source);
                    position = target;
                }
            }
            sink.set_volume(self.volume);
            if was_playing {
                sink.play();
            } else {
                sink.pause();
            }
        }

        // 6. Position model AFTER the swap (sink borrow released above).
        // For fast seeks the position is the landed one, which may be up
        // to a packet before (or, coarse, just past) the requested target.
        self.paused_duration = position;
        self.start_time = if was_playing {
            Some(Instant::now())
        } else {
            None
        };
        {
            let mut state = self.state.lock().unwrap();
            state.position = position.as_millis() as u64;
            state.playing = was_playing;
        }
        Ok(())
    }
}

type PlaybackEngineState = Arc<Mutex<Option<PlaybackEngine>>>;

/// Queue mirrored from the frontend so playback can auto-advance and the mini
/// panel can skip tracks while the main WebView is destroyed.
pub struct PlaybackQueue {
    paths: Vec<String>,
    repeat: String,
    shuffle: bool,
    autoplay: bool,
}

pub type PlaybackQueueState = Mutex<PlaybackQueue>;

impl PlaybackQueue {
    fn current_index(&self, current_path: Option<&str>) -> Option<usize> {
        current_path.and_then(|p| self.paths.iter().position(|q| q == p))
    }
}

/// Time-seeded random index in `0..len`, avoiding `exclude` when possible.
fn random_other_index(len: usize, exclude: Option<usize>) -> usize {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = nanos ^ (nanos >> 33);
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    match exclude {
        Some(cur) if len > 1 => {
            let pick = (x % (len as u64 - 1)) as usize;
            if pick >= cur {
                pick + 1
            } else {
                pick
            }
        }
        _ => (x % len as u64) as usize,
    }
}

/// Next track when a track ends with the main WebView gone. Mirrors the
/// frontend endOfTrack rules using the synced queue.
fn next_background_path(app: &AppHandle, current_path: Option<&str>) -> Option<String> {
    let queue_state = app.try_state::<PlaybackQueueState>()?;
    let queue = queue_state.lock().ok()?;
    // Mirrors the frontend endOfTrack order: repeat-one replays even with autoplay off.
    if queue.repeat == "one" {
        return current_path.map(str::to_string);
    }
    if !queue.autoplay {
        return None;
    }
    if queue.paths.is_empty() {
        return None;
    }
    let cur = queue.current_index(current_path);
    if queue.shuffle && queue.paths.len() > 1 {
        return Some(queue.paths[random_other_index(queue.paths.len(), cur)].clone());
    }
    match cur {
        Some(i) if i + 1 < queue.paths.len() => Some(queue.paths[i + 1].clone()),
        None => Some(queue.paths[0].clone()),
        Some(_) if queue.repeat == "all" => Some(queue.paths[0].clone()),
        Some(_) => None,
    }
}

/// Target track for manual prev/next from the mini panel.
fn skip_target_path(app: &AppHandle, current_path: Option<&str>, direction: &str) -> Option<String> {
    let queue_state = app.try_state::<PlaybackQueueState>()?;
    let queue = queue_state.lock().ok()?;
    let len = queue.paths.len();
    if len == 0 {
        return None;
    }
    let cur = queue.current_index(current_path);
    let idx = if direction == "prev" {
        match cur {
            Some(i) => (i + len - 1) % len,
            None => len - 1,
        }
    } else if queue.shuffle && len > 1 {
        random_other_index(len, cur)
    } else {
        match cur {
            Some(i) => (i + 1) % len,
            None => 0,
        }
    };
    Some(queue.paths[idx].clone())
}

pub fn init_playback_state(app: &AppHandle) {
    let engine = match PlaybackEngine::new() {
        Ok(engine) => Some(engine),
        Err(e) => {
            eprintln!("Failed to initialize playback engine: {}", e);
            None
        }
    };
    app.manage(PlaybackEngineState::new(Mutex::new(engine)));
    app.manage(PlaybackQueueState::new(PlaybackQueue {
        paths: Vec::new(),
        repeat: "off".to_string(),
        shuffle: false,
        autoplay: true,
    }));

    // Start position update timer
    let app_handle = app.clone();
    let engine_state = app.state::<PlaybackEngineState>().inner().clone();

    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        loop {
            interval.tick().await;
            let snapshot = {
                let mut engine_guard = engine_state.lock().unwrap();
                engine_guard.as_mut().map(|engine| {
                    let ended = engine.settle_if_eof();
                    (ended, engine.get_state())
                })
            };
            if let Some((ended, state)) = snapshot {
                let _ = app_handle.emit("playback-state", &state);
                if ended {
                    let _ = app_handle.emit("track-ended", &state);
                    // With the main WebView gone, the frontend cannot advance; do it in Rust.
                    if app_handle.get_webview_window("main").is_none() {
                        if let Some(next_path) =
                            next_background_path(&app_handle, state.current_path.as_deref())
                        {
                            // Engine lock is taken only after the queue lock is released.
                            let next_state = {
                                let mut engine_guard = engine_state.lock().unwrap();
                                match engine_guard.as_mut() {
                                    Some(engine) => match engine.play_file(&next_path) {
                                        Ok(()) => Some(engine.get_state()),
                                        Err(e) => {
                                            eprintln!(
                                                "auto-advance: failed to play {}: {}",
                                                next_path, e
                                            );
                                            None
                                        }
                                    },
                                    None => None,
                                }
                            };
                            if let Some(next_state) = next_state {
                                let _ = app_handle.emit("playback-state", &next_state);
                            }
                        }
                    }
                }
            }
        }
    });
}

/// Toggle playback (pause if playing, otherwise resume) from outside the
/// command layer, e.g. the system tray menu. No-ops with a log line when
/// the engine state has not been initialized yet.
pub(crate) fn toggle_playback(app: &AppHandle) {
    let Some(engine_state) = app.try_state::<PlaybackEngineState>() else {
        eprintln!("toggle_playback: playback engine state not initialized");
        return;
    };
    let engine_state = engine_state.inner().clone();
    let mut engine_guard = match engine_state.lock() {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("toggle_playback: failed to lock playback engine: {}", e);
            return;
        }
    };
    if let Some(engine) = engine_guard.as_mut() {
        // `pause`/`resume` return `()` in this engine (see impl above).
        if engine.get_state().playing {
            engine.pause();
        } else {
            engine.resume();
        }
    } else {
        eprintln!("toggle_playback: playback engine not initialized");
    }
}

#[tauri::command]
pub async fn play(
    file_path: String,
    engine: State<'_, PlaybackEngineState>,
) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if engine_guard.is_none() {
        match PlaybackEngine::new() {
            Ok(new_engine) => *engine_guard = Some(new_engine),
            Err(e) => return Err(format!("Playback engine init failed: {}", e)),
        }
    }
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
pub async fn resume(engine: State<'_, PlaybackEngineState>) -> Result<(), String> {
    let mut engine_guard = engine.lock().unwrap();
    if let Some(engine) = engine_guard.as_mut() {
        engine.resume();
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
        let state = engine.get_state();
        Ok(state.volume)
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

#[tauri::command]
pub async fn set_playback_queue(
    paths: Vec<String>,
    repeat: String,
    shuffle: bool,
    autoplay: bool,
    queue: State<'_, PlaybackQueueState>,
) -> Result<(), String> {
    let mut q = queue.lock().map_err(|e| e.to_string())?;
    q.paths = paths;
    q.repeat = repeat;
    q.shuffle = shuffle;
    q.autoplay = autoplay;
    Ok(())
}

#[tauri::command]
pub async fn skip_track(
    direction: String,
    app: AppHandle,
    engine: State<'_, PlaybackEngineState>,
) -> Result<(), String> {
    if direction != "next" && direction != "prev" {
        return Err(format!("Invalid skip direction: {}", direction));
    }
    let current_path = {
        let engine_guard = engine.lock().unwrap();
        engine_guard
            .as_ref()
            .and_then(|engine| engine.get_state().current_path)
    };
    let Some(target) = skip_target_path(&app, current_path.as_deref(), &direction) else {
        return Ok(());
    };
    let mut engine_guard = engine.lock().unwrap();
    let engine = engine_guard
        .as_mut()
        .ok_or_else(|| "Playback engine not initialized".to_string())?;
    engine.play_file(&target)
}