# Tauri Music Player

A fast, private desktop music player built with **Rust, Tauri 2, and Svelte**.

![Studio Player](Music%20Player/screenshots/player.jpg)

## The app

The full application, source, and documentation live in [`Music Player/`](Music%20Player/).

- **Studio UI (default)** — editorial top navigation, theme-aware surfaces and accents, a search hero with source chips on the Search tab, and the full classic Player view on the Player tab; switch back to the original Classic layout in Settings → Appearance
- **Search** across YouTube, SoundCloud, Bilibili, Niconico, and local files, with an advanced yt-dlp query field, duration/count filters, and sort options
- **15-second previews** that are cached and prefetched on hover/focus — repeat previews start instantly
- **Library & playlists** with Spotify-style mosaic covers, drag-and-drop import, and export to a folder you choose
- **Memory-friendly player & system tray** — closing the window unloads the WebView2 UI while playback, queue, and auto-advance keep running in a single low-memory Rust process; the tray mini-player and window recreate on demand
- **10 themes**, accent colors, density presets, a UI scale slider, and Studio/Classic interface styles

![Studio Search](Music%20Player/screenshots/search.png)

More screenshots (Library, Settings, and Studio Player with multiple tracks) are in the [full README](Music%20Player/README.md#screenshots).

## Quick start

```bash
cd "Music Player"
npm install
npm run tauri dev
```

Build a standalone, console-free executable:

```bash
npm run tauri build -- --no-bundle
```

The release exe is written to `Music Player/src/tauri/target/release/tauri-music-player.exe`.

## Requirements

- Windows with the WebView2 runtime
- Rust toolchain and Node 18+ (to build from source)
- `yt-dlp` and `ffmpeg` on `PATH` for search, downloads, and previews — playing local files needs neither
