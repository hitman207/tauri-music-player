# More Search Options — Design

Date: 2026-12-18

## Intent
The Search view currently offers only four source tabs, three sort options, a
quality dropdown, and a grid/list toggle. Add more search options: more
providers, more filters/sort controls, and a settings panel. The user chose
"all of the above" and specified the settings panel belongs in the app's
Settings modal, not in the Search view.

## Goals
- **Deeper search, not more tabs (revised).** yt-dlp's only reliable built-in
  search prefixes are `ytsearch`/`ytsearchdate` (YouTube) and `scsearch`
  (SoundCloud). Vimeo/Bandcamp have no search prefix, so new provider tabs
  would error. Instead of fake tabs, add a free-form yt-dlp query field that
  accepts any search-capable prefix (e.g. `ytsearch20:lofi`, `scsearch10:jazz`)
  so any working yt-dlp provider can be used. Keep the existing YouTube /
  SoundCloud tabs; the query field is an power-user option in the Search view.
- **Filters/sort (in Search view):** duration buckets (any / <3m / 3–10m /
  >10m), result count (10/20/30), sort by title/length/views, and fix the
  existing "Upload date" sort (currently a no-op because `uploadedAt` is never
  populated from yt-dlp JSON).
- **Settings (in Settings modal): ** region, language, safe search, date range,
  music-only toggle. Map to yt-dlp flags / search modifiers where possible;
  best-effort where yt-dlp does not expose a clean option. Lives in the app's
  existing Settings modal, not the Search view.
- Persist new settings in the same place existing settings live (localStorage
  via playerStore settings object).

## Non-goals
- Rewriting the download engine or playback engine.
- Changing existing source tabs' behavior beyond adding new ones.

## Constraints & findings
- `search.rs` runs `yt-dlp ytsearch10:` / `scsearch10:` with `--flat-playlist
  --dump-json`. A generic `search_query(command, query)` command can run any
  yt-dlp search URL/prefix using the same arg set and JSON parsers.
- `models.rs` `TrackSource` has exactly three variants (YouTube, SoundCloud,
  Local); `serde(rename_all = "lowercase")`. No new variants — the query field
  produces results tagged by whichever parser matched (YouTube/SoundCloud),
  with a generic fallback for unknown sources.
- Download/preview are URL-based (host parsing in `download.rs`), so generic
  query results need no playback changes.
- The project has a history of Svelte markup corruption; prefer additive,
  surgical edits over wholesale rewrites of component markup.

## Approaches
1. **Extend in place (chosen).** Add a generic `search_query(command, query)`
   backend command that runs an arbitrary yt-dlp search URL/prefix; layer
   frontend filters/settings on already-fetched results. No new `TrackSource`
   variants (no fake tabs). Lowest risk, preserves working code.
2. Consolidate into one parameterized command. Cleaner but rewrites working
   search code — more churn than needed.
3. Frontend-only filters/settings, no new providers. Fails the "all of the
   above" requirement.

## Parts
- Backend: `search.rs` (new `search_query` command that runs the given yt-dlp
  search URL/prefix and parses results — reuse existing parse functions),
  `lib.rs` (register command). No `models.rs` change needed.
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
