# Tauri Music Player

A fast desktop music player built with Rust, Tauri 2 and Svelte — YouTube/SoundCloud downloads, instant previews, playlist covers, tray mini-player, and 9 themes.

## Screenshots

### Player

![Player](screenshots/player.png)

Full player view with album cover art and playback controls.

## Features

### Library & Playlists

- Local library with a Downloads section for downloaded tracks
- Custom playlists
- Spotify-style playlists with mosaic covers and a detail hero header
- Drag-and-drop import: files are copied into `%APPDATA%\tauri-music-player\saves\`
- Delete a song from its row (small 🗑 button, with confirmation) — deletes the saves copy only

### Search & Preview

- Search YouTube and SoundCloud from one place
- Recommended songs on the Search tab (trending tracks with covers)
- 15-second click-to-preview for search results
- Previews are cached, with hover prefetch so playback starts instantly

### Downloads

- Download search results to MP3 via yt-dlp (192K)
- Embedded thumbnails and metadata in downloaded files
- No console window flashing: subprocesses spawn with `CREATE_NO_WINDOW`

### Player & Tray

- Instant, packet-level seeking (symphonia) — scrub anywhere without waiting to re-decode
- Album covers shown in the Player view, the footer bar, and the tray panel
- System tray mini-player: closing the window hides it to the tray
  - Left-click the tray icon to toggle the mini-player panel
  - Right-click menu: Open / Play-Pause / Quit

### Customization

- 9 themes: zen (default), retro, classic, dark, light, ocean, neon, forest, gold
- Density customization in Settings > Appearance:
  Compact / Comfortable / Spacious
- UI Scale slider: 90%–125%

## Tech Stack

Rust (Tauri 2.13) · Svelte 4 · Vite · symphonia / rodio (audio) ·
SQLite via sqlx (library database) · yt-dlp + ffmpeg (external tools for online features)

Tauri keeps the desktop shell small and fast: a native Rust backend with a
Svelte frontend rendered in the system WebView.

## Getting Started

### Prerequisites

- **Windows** desktop
- **Rust toolchain** — for building from source
- **Node 18+** — for the frontend
- **WebView2 runtime** — preinstalled on Windows 11
- For downloads, search, and previews only:
  - **yt-dlp** on `PATH`
  - **ffmpeg** on `PATH`

Playing files already in your library needs neither yt-dlp nor ffmpeg.

### Run in development

```bash
npm install
npm run tauri dev
```

This starts the Vite dev server with hot reload and launches the app window.

### Build a release executable

```bash
npm install
npm run tauri build -- --no-bundle
```

The release executable is produced at:

```text
src/tauri/target/release/tauri-music-player.exe
```

> The release `.exe` is not committed to the repository (it is gitignored) —
> build it from source as shown above.

### Where your data lives

All app data is stored under:

```text
%APPDATA%\tauri-music-player\
├── library.db   # track library, favorites, and playlists (SQLite)
└── saves\       # imported and downloaded audio files
```

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / pause (Player view; guarded against focused buttons) |
| `Shift` + `←` / `→` | Previous / next track |
| `←` / `→` | Seek −15s / +15s |
| `↑` / `↓` | Volume up / down |
| `M` | Mute |
| `S` | Shuffle |
| `R` | Repeat |
| `Delete` | Remove selected track (library) |
