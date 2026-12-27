# Tauri Music Player

A fast desktop music player built with **Rust, Tauri 2, and Svelte** — multi-source search, instant 15-second previews, Spotify-style playlists with mosaic covers, a memory-friendly system-tray mini-player, and 10 themes.

![Studio Player](screenshots/player.jpg)

*Studio UI (the default) in the Zen theme, playing a track in the full Player view. Switch between Studio and Classic in Settings → Appearance.*

## Features

### Library

- **Downloads** — one unified section for everything you download *or* import
- **Playlists** — Spotify-style overview grid with mosaic covers (built from member artwork), a detail hero header, play/shuffle/export, and delete-playlist
- **Remove vs. delete, kept distinct:** `×` in a playlist removes the song from that playlist only; the `🗑` button in Downloads deletes it from the library (with confirmation) and removes its app-saves copy — your original files elsewhere are never touched
- **Drag songs onto playlist chips/cards** (pointer-based dragging that works despite Tauri's native drop handling), or right-click → *Add to playlist*
- **Drag-and-drop import** from Explorer, plus an **Upload from Computer** button — imported files are copied into the app's saves folder, so library entries stay valid even if you move or delete the original
- Double-click to play, click / Ctrl / Shift-click to select, right-click context menu, Delete key removal

### Search & Preview

- Search **YouTube**, **SoundCloud**, **Bilibili**, **Niconico**, and local files with cover thumbnails on every result
  - **Studio Search** opens with an editorial hero: integrated search field, source chips, and library/playlist/queue cards
  - **Classic Search** keeps the compact source tabs and search bar
- **Advanced query field** for any yt-dlp search prefix (e.g. `ytsearch20:lofi`), collapsible so it stays out of the way
- **Filters:** length (any / <3 min / 3–10 min / >10 min), result count (10/20/30), and sort by relevance, upload date, views, title, or length
- **Search settings** in Settings → Search: language, region, uploaded-after date, safe search, and music-only filters (best-effort — some sites ignore them)
- **Recommended for you** on the idle Search tab — trending songs and popular cover versions, with covers
- **Click any result to preview 15 seconds** of it before downloading
  - Snippets are fetched with yt-dlp's section download, **cached per song**, and **prefetched on hover/focus** — repeat previews start instantly
  - Previews never touch your library or play queue, and stop automatically at 15s

### Downloads

- Download results to **MP3** via yt-dlp; quality tiers best/high/medium/low select the source and encoder quality
- Tuned for speed: mp3-native sources are stream-copied instead of re-encoded, fragments download 8-at-a-time, and network stalls fail fast
- Files land in the app saves folder and appear in **Downloads** automatically, with the real title/artist from yt-dlp stored in the library (legacy rows with "Unknown Artist" are repaired on library load)
- Subprocesses spawn with `CREATE_NO_WINDOW` — no terminal windows flashing while you browse, search, or download
- **Export** a playlist or selection to a folder you choose — the app copies the audio files and writes a playlist JSON, with collision-safe names and a confirmation of where they went

### Player & Tray

- **Instant seeking** — packet-level seeking through symphonia (no re-decoding from the start of the file)
- Cover art in the Player view, the footer bar, and the tray panel (embedded art is extracted lazily per track)
- The toggleable global bottom bar shows now-playing info in every view when enabled in Settings; transport controls and progress appear in Library/Search and stay hidden in the Player view (full controls live in the Player itself)
- Default volume is 50%
- **Memory-friendly background playback** — closing the window still hides the app to the system tray and keeps playback, queue, and auto-advance running, but tears down the main WebView2 UI so no browser processes stay in memory. The Rust process typically settles under 10 MB working set; reopening from the tray or launching the app again recreates the window on the current track and position
  - **Left-click the tray icon** to toggle a small mini-player panel (cover, title, Auto Play toggle, prev/play/next, seek, volume, open-app and settings shortcuts); the panel is created on demand and destroyed when hidden
  - **Right-click menu:** Open Music Player · Auto Play: On/Off · Play/Pause · Quit
- The release build is a GUI-subsystem executable — launching it never opens a terminal

### Customization

- **Two interface styles** in Settings → Appearance:
  - **Studio (default)** — editorial top navigation, theme-aware surfaces and accents, the search hero on the Search tab, and the full classic Player view on the Player tab
  - **Classic** — the original sidebar layout
- **10 themes:** zen (default), retro, classic, dark, light, ocean, neon, forest, gold, ember
- **Accent color** in Settings → Appearance: Theme default, plus Cyan, Violet, Rose, Amber, Emerald, Blue, or Slate — recolors accent buttons, highlights, progress fills, and Studio's theme-aware surfaces, with light/dark variants so Light and Classic keep readable contrast
- **Density presets** in Settings → Appearance: Compact / Comfortable (default) / Spacious, applied live
- **UI Scale slider** (90–125%) with live preview; Cancel / Escape / backdrop click restores the saved density, scale, and accent, Save persists
- **Spin artwork while playing** toggle in Appearance (on by default) — spins the groove ring over the artwork while a track plays
- **Startup view** in Settings → General: Player (default), Library, or Search — applies on the next launch
- **Navigation style** in General: Full labels or Icons only for the side navigation on desktop-width windows (mobile bottom navigation is unchanged)
- **Show now playing bar** in General (on by default) — turn it off to hide the bottom now-playing bar and give its space back to the view
- **Settings dialog** is larger and responsive: ~64rem max width, fixed height capped at 46rem or 90vh with scrollable content, and tabs become a horizontal strip on narrow windows
- **Search** tab: language, region, uploaded-after date, safe search, and music-only filters

## Screenshots

![Studio Search](screenshots/search.png)

*Studio Search in Zen while a track keeps playing — hero search, source chips, and the now-playing bar.*

| Studio Library | Studio Settings |
| --- | --- |
| ![Studio Library](screenshots/library.png) | ![Studio Settings](screenshots/settings.png) |

*Library and Settings follow the active theme and accent color; the Appearance tab switches between Studio and Classic, themes, accent colors, density, and UI scale.*

![Studio Player — yax03 DOWN](screenshots/player-yax03.jpg)

*The Player tab renders the full classic Player view edge to edge; the screenshot at the top shows the same view with a different track playing. Every view rescales cleanly between Compact and Spacious density presets.*

## Tech Stack

- **Rust + Tauri 2.13** desktop shell (tray, windows, commands)
- **Svelte 4 + Vite** frontend in the system WebView2
- **symphonia / rodio** audio decoding with packet-level seeking
- **SQLite via sqlx** for the track library
- **yt-dlp + ffmpeg** (external tools on `PATH`) for search, downloads, and previews

## Getting Started

### Prerequisites

- **Windows** desktop with the **WebView2 runtime** (preinstalled on Windows 11)
- **Rust toolchain** and **Node 18+** — only needed to build from source
- **Node 22.18+** to run the frontend tests (`npm test`) — they import the TypeScript helpers directly
- For downloads, search, and previews only:
  - [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) on `PATH`
  - [`ffmpeg`](https://ffmpeg.org/) on `PATH`

Playing files already in your library needs neither yt-dlp nor ffmpeg.

### Run in development

```bash
npm install
npm run tauri dev
```

Starts the Vite dev server with hot reload and launches the app window. On first run, `node_modules/` and Rust build artifacts under `src/tauri/target/` are created automatically.

### Build a release executable

```bash
npm install
npm run tauri build -- --no-bundle
```

Produces a standalone, console-free executable:

```text
src/tauri/target/release/tauri-music-player.exe
```

Point a desktop shortcut at it for one-click, terminal-free launching. (The `.exe` is gitignored — build it from source as shown above.)

### Where your data lives

```text
%APPDATA%\tauri-music-player\
├── library.db   # track library (SQLite)
└── saves\       # imported and downloaded audio files
```

Playlists, theme, accent color, interface style, density, UI scale, and other UI preferences are stored in the WebView's local storage.

## Project Structure

```text
Music Player/
├── screenshots/            # README images
├── docs/                   # design specs
├── public/                 # src/frontend/public — app logo + themes
└── src/
    ├── frontend/           # Svelte UI
    │   ├── components/     # Studio hero/bar, Library, Player, Search, Settings, tray panel
    │   ├── stores/         # player + library state
    │   ├── commands/       # typed Tauri command wrappers
    │   ├── lib/            # theme + appearance helpers
    │   ├── public/themes/  # the 10 theme stylesheets
    │   └── themes/         # alias variables with zen fallbacks
    └── tauri/              # Rust backend + config + icons
        ├── capabilities/
        ├── icons/
        └── src/
            ├── commands/   # playback, search, download, library, tray
            ├── lib.rs
            └── models.rs
```

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / pause (Player view) |
| `←` / `→` | Seek −15s / +15s |
| `Shift` + `←` / `→` | Previous / next track |
| `↑` / `↓` | Volume up / down |
| `M` | Mute |
| `S` | Shuffle |
| `R` | Repeat (off → all → one) |
| `Delete` | In Downloads: delete selected song · In a playlist: remove from playlist |
| `Esc` | Close tray panel / clear search |

## Tray Tips

- Closing the window (X button) **hides the app to the tray** — it does not quit. The main WebView2 UI is unloaded to keep background playback light, and reopening from the tray or relaunching the app recreates the window on the current track. Use the tray right-click menu → **Quit** to exit fully (this also stops the dev server when running via `npm run tauri dev`).
- If you don't see the Music Player icon, click the **^** overflow button in the Windows notification area.
- The mini panel syncs track, position, and volume with the main window automatically; prev/next act on your library queue, and the mini panel's WebView is destroyed when hidden to save memory.
