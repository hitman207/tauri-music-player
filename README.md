# Tauri Music Player

A fast, private desktop music player built with **Rust, Tauri 2, and Svelte**.

![Player](Music%20Player/screenshots/player.png)

## The app

The full application, source, and documentation live in [`Music Player/`](Music%20Player/).

- **Search** across YouTube, SoundCloud, Bilibili, and Niconico, with an advanced yt-dlp query field, duration/count filters, and sort options
- **15-second previews** that are cached and prefetched on hover/focus — repeat previews start instantly
- **Library & playlists** with Spotify-style mosaic covers, drag-and-drop import, and export to a folder you choose
- **Player & system tray** with instant seeking, cover art, and a mini-player that keeps playing when the window is hidden
- **10 themes** plus accent colors, density presets, a UI scale slider, and layout options

See the [full README](Music%20Player/README.md) for features, setup, and build instructions.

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
- Rust toolchain and Node 18+ (to build from source; Node 22.18+ to run `npm test`)
- `yt-dlp` and `ffmpeg` on `PATH` for search, downloads, and previews — playing local files needs neither
