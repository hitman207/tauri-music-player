# More Search Options — Design

Date: 2026-12-18

## Intent
The Search view currently offers only four source tabs, three sort options, a
quality dropdown, and a grid/list toggle. Add more search options: more
providers, more filters/sort controls, and a settings panel. The user chose
"all of the above" and specified the settings panel belongs in the app's
Settings modal, not in the Search view.

## Goals
- **Providers:** add new search sources beyond YouTube/SoundCloud (Vimeo,
  Bandcamp), using yt-dlp search prefixes verified to exist. Only ship
  providers whose prefixes actually work.
- **Filters/sort (in Search view):** duration buckets (any / <3m / 3–10m /
  >10m), result count (10/20/30), sort by title/length/views, and fix the
  existing "Upload date" sort (currently a no-op because `uploadedAt` is never
  populated from yt-dlp JSON).
- **Settings (in Settings modal):** region, language, safe search, date range,
  music-only toggle. Map to yt-dlp flags / search modifiers where possible;
  best-effort where yt-dlp does not expose a clean option.
- Persist new settings in the same place existing settings live (localStorage
  via playerStore settings object).

## Non-goals
- Rewriting the download engine or playback engine.
- Changing existing source tabs' behavior beyond adding new ones.

## Constraints & findings
- `search.rs` runs `yt-dlp ytsearch10:` / `scsearch10:` with `--flat-playlist
  --dump-json`. New providers require a new command/prefix and a new
  `TrackSource` variant.
- `models.rs` `TrackSource` has exactly three variants (YouTube, SoundCloud,
  Local); `serde(rename_all = "lowercase")`.
- Download/preview are URL-based (host parsing in `download.rs`), so new
  providers need no playback changes — only search + parsing + badges.
- The project has a history of Svelte markup corruption; prefer additive,
  surgical edits over wholesale rewrites of component markup.

## Approaches
1. **Extend in place (chosen).** Add a generic `search_provider(command,
   query)` backend command mapping provider -> yt-dlp prefix; add new
   `TrackSource` variants; layer frontend filters/settings on already-fetched
   results. Lowest risk, preserves working code.
2. Consolidate into one parameterized command. Cleaner but rewrites working
   search code — more churn than needed.
3. Frontend-only filters/settings, no new providers. Fails the "all of the
   above" requirement.

## Parts
- Backend: `models.rs` (new TrackSource variants), `search.rs` (new provider
  command + parse functions), `lib.rs` (register command).
- Frontend types/state: `SearchView.svelte` (AudioSource variants, filter
  stores, client-side filtering/sorting, result-count plumbing, `upload_date`
  mapping).
- Settings modal: `SettingsModal.svelte` (new panel with region/language/safe
  search/date range/music-only controls).
- Persistence: `playerStore.ts` settings object + localStorage keys, and
  search reads those settings when building the query.

## What's left to the builder
Exact yt-dlp prefixes/flags, control markup, CSS, and persistence keys are in
the implementation plan.
