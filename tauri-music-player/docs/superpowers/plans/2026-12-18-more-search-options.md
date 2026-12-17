# More Search Options Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add deeper search to the Tauri music player: a free-form yt-dlp query field, client-side filters/sort (duration, result count, title/length/views, fixed upload-date), and a search settings panel in the app's Settings modal.

**Architecture:** Extend in place. Backend gains one generic `search_query` command that runs any yt-dlp search URL/prefix and returns `Track` objects enriched with `uploadDate`/`viewCount`. Frontend adds filter state and client-side filtering/sorting in `SearchView.svelte`, plus new persisted settings in `playerStore.ts` surfaced through a new "Search" tab in `SettingsModal.svelte`. No new `TrackSource` variants and no new source tabs.

**Tech Stack:** Tauri 2 (Rust, tokio), Svelte 4 + TypeScript, Vite, yt-dlp CLI, localStorage persistence.

**Spec:** `docs/superpowers/specs/2026-12-18-more-search-options-design.md`

## Global Constraints
- No automated test harness exists in this repo (no test files, no test runner in `package.json`). Verification is via `npm run build` (frontend typecheck/bundle) and `npm run tauri build -- --no-bundle` (Rust + full bundle), plus browser smoke check where noted.
- Preserve all existing source tabs (YouTube, SoundCloud, Local Files, All Sources) and their handlers byte-for-byte.
- `TrackSource` enum stays `{ YouTube, SoundCloud, Local }` — do not add variants.
- All new localStorage keys are read with defaults so fresh installs work.
- Best-effort flags (region/language/safe-search/music-only) must never abort a search when yt-dlp rejects them; log and continue.
- Do not launch the app (per user standing instruction). Build only.

## Review Focus
- **Free-form query with no prefix:** if user types plain words with no `ytsearch:`/`scsearch:` prefix, yt-dlp's `default_search` may do something unexpected. Test: query field accepts prefixed input and passes it verbatim; document expected format in the UI.
- **Result count vs prefix count conflict:** a query like `ytsearch5:x` with result-count=20 could cap at 5. Test: backend appends `--playlist-end 20` so the control wins.
- **Upload-date sort no-op:** verify `upload_date` from yt-dlp JSON reaches `SearchResult.uploadedAt` and sort changes order.
- **Filter excludes everything:** duration/count filters could empty results. Test: empty-filter state shows a friendly message, no crash.
- **Settings not persisted:** new settings survive restart. Test: set in Settings modal, save, reload, values restored.

---

### Task 1: Backend — enrich Track and add generic `search_query`

**Files:**
- Modify: `src/tauri/src/models.rs`
- Modify: `src/tauri/src/commands/search.rs`
- Modify: `src/tauri/src/lib.rs`

**Interfaces:**
- Consumes: existing `Track`, `TrackSource`, `parse_youtube_result`, `parse_soundcloud_result`.
- Produces: `Track.upload_date: Option<String>` and `Track.view_count: Option<u64>` (both `#[serde(default)]`); new command `search_query(command: String, query: String, options: Option<SearchOptions>) -> Result<Vec<Track>, String>` where `SearchOptions { limit: Option<u32>, date_after: Option<String>, language: Option<String>, region: Option<String>, music_only: Option<bool>, safe_search: Option<bool> }` (serde camelCase, all optional).

- [ ] **Step 1: Add fields to Track in `models.rs`**

Add two optional fields with `#[serde(default)]`:
```rust
#[serde(default)]
pub upload_date: Option<String>,
#[serde(default)]
pub view_count: Option<u64>,
```

- [ ] **Step 2: Populate fields in both parsers in `search.rs`**

In `parse_youtube_result` and `parse_soundcloud_result`, read `upload_date` (string) and `view_count` (u64) from the JSON with `and_then`, passing them into the `Track` literal. Missing values become `None`.

- [ ] **Step 3: Define `SearchOptions` and `search_query` in `search.rs`**

```rust
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOptions {
    pub limit: Option<u32>,
    pub date_after: Option<String>,
    pub language: Option<String>,
    pub region: Option<String>,
    pub music_only: Option<bool>,
    pub safe_search: Option<bool>,
}
```
Implement `#[tauri::command] pub async fn search_query(command: String, query: String, options: Option<SearchOptions>) -> Result<Vec<Track>, String>`:
- Validate `command` is one of `"ytsearch"`, `"ytsearchdate"`, `"scsearch"` — return `Err` otherwise (prevents arbitrary CLI injection beyond known prefixes).
- Build the search target as `{command}{query}` after ensuring `query` is non-empty and capped at 200 chars.
- Base args: `--flat-playlist --dump-json --no-warnings --ignore-errors`.
- If `limit` set: append `--playlist-end {limit}` (cap 1..=50).
- If `date_after` set (YYYYMMDD, digits only): append `--dateafter {value}`.
- If `language` set (2-letter alpha): append `--extractor-args youtube:lang={value}` only when command starts with `yt`.
- If `region` set (2-letter alpha): append `--geo-bypass-country {value}`.
- If `music_only == true`: append `--match-filters duration<?3600&duration>?30`.
- If `safe_search == true`: append `--age-limit 21`.
- Run `yt-dlp` with `CREATE_NO_WINDOW`, parse each JSON line with the existing parser chosen by `command` (yt* -> `parse_youtube_result`, sc* -> `parse_soundcloud_result`), collect `Vec<Track>`.
- Never fail the whole search for a rejected optional flag — ignore parse/CLI errors on optional args.

- [ ] **Step 4: Register command in `lib.rs`**

Add `commands::search::search_query,` to the `generate_handler!` list under `// Search`.

- [ ] **Step 5: Verify built-in prefixes only**

By inspection: confirm `search_query` rejects a command outside `{ytsearch, ytsearchdate, scsearch}` with `Err`, so the free-form field cannot invoke arbitrary yt-dlp flags from the `command` slot (the `query` slot is passed as a single argument, not shell-expanded — `tokio::process::Command` with `.arg()`, no shell).

- [ ] **Step 6: Build to verify**

Run: `cd src/tauri && cargo check`
Expected: compiles with no errors.

- [ ] **Step 7: Commit**

```bash
git add tauri-music-player/src/tauri/src/models.rs tauri-music-player/src/tauri/src/commands/search.rs tauri-music-player/src/tauri/src/lib.rs
git commit -m "Add generic yt-dlp search query backend command"
```

---

### Task 2: Settings stores — persist search options

**Files:**
- Modify: `src/frontend/stores/playerStore.ts`

**Interfaces:**
- Consumes: existing localStorage-backed writable pattern and `saveSettings` / `resetSettings`.
- Produces: exports `searchLanguage: Writable<string>` (default `''`), `searchRegion: Writable<string>` (default `''`), `searchSafeSearch: Writable<boolean>` (default `false`), `searchDateAfter: Writable<string>` (default `''`), `searchMusicOnly: Writable<boolean>` (default `false`); `saveSettings` accepts optional fields `searchLanguage?`, `searchRegion?`, `searchSafeSearch?`, `searchDateAfter?`, `searchMusicOnly?`; `resetSettings` resets them.

- [ ] **Step 1: Add the five writable stores**

Keys: `search_language`, `search_region`, `search_safe_search`, `search_date_after`, `search_music_only`. Boolean keys stored as `'true'`/`'false'`. Mirror the existing `audioQuality` pattern.

- [ ] **Step 2: Extend `saveSettings` signature and body**

Add the five optional fields to the parameter type and a `if (... !== undefined)` block per field that `.set()`s the store and writes the localStorage key.

- [ ] **Step 3: Extend `resetSettings`**

Reset each store to default and write the default localStorage value.

- [ ] **Step 4: Build to verify**

Run: `cd tauri-music-player && npm run build`
Expected: build succeeds.

- [ ] **Step 5: Commit**

```bash
git add tauri-music-player/src/frontend/stores/playerStore.ts
git commit -m "Add persisted search settings stores"
```

---

### Task 3: Settings modal — add Search tab

**Files:**
- Modify: `src/frontend/components/SettingsModal.svelte`

**Interfaces:**
- Consumes: the five stores from Task 2, existing `currentTab` union and `handleSave` pattern.
- Produces: a `'search'` value in `currentTab` union; local state `localSearchLanguage`, `localSearchRegion`, `localSearchSafeSearch`, `localSearchDateAfter`, `localSearchMusicOnly`; a "Search" tab button and panel; `handleSave` passes the five fields.

- [ ] **Step 1: Extend imports and tab union**

Import the five stores. Change `currentTab` type to include `'search'`.

- [ ] **Step 2: Add local state and onMount subscriptions**

Five `let` declarations with defaults, and five `.subscribe(...)` calls in `onMount` mirroring existing ones.

- [ ] **Step 3: Add the Search tab button**

Alongside existing general/playback/appearance/sources tab buttons, add a "Search" button setting `currentTab = 'search'`.

- [ ] **Step 4: Add the Search panel markup**

A conditional block `{#if currentTab === 'search'}` with:
- Language: text input (placeholder `en`), label "Search language (e.g. en, es)".
- Region: text input (placeholder `US`), label "Region code (e.g. US, GB)".
- Date after: text input (placeholder `20200101`), label "Uploaded after (YYYYMMDD)".
- Safe search: checkbox "Restrict to age-appropriate results".
- Music only: checkbox "Music results only (length filter)".
Use existing form/CSS classes from the modal for consistency.

- [ ] **Step 5: Extend `handleSave`**

Add the five local fields to the `saveSettings({...})` call.

- [ ] **Step 6: Build to verify**

Run: `npm run build`
Expected: build succeeds.

- [ ] **Step 7: Commit**

```bash
git add tauri-music-player/src/frontend/components/SettingsModal.svelte
git commit -m "Add Search settings tab to Settings modal"
```

---

### Task 4: Search view — query field + filters + sort

**Files:**
- Modify: `src/frontend/components/SearchView.svelte`
- Create: `src/frontend/commands/search.ts` (typed `invoke` wrapper for `search_query`)

**Interfaces:**
- Consumes: `search_query` command (Task 1), five settings stores (Task 2), existing `searchQuery`, `activeSource`, `SORT_OPTIONS`, `handleSearch`, `trackToSearchResult`, `SearchResult`.
- Produces: `src/frontend/commands/search.ts` exporting `runSearchQuery(command, query, options): Promise<BackendTrack[]>`; extended `SortOption`, new stores `durationFilter`, `resultCount`, `advancedQuery`; helper `applyFilters(results)` and `applySort(results)`; wired UI controls.

- [ ] **Step 1: Create typed command wrapper**

```ts
// src/frontend/commands/search.ts
import { invoke } from '@tauri-apps/api/core';
export interface SearchOptions { limit?: number; dateAfter?: string; language?: string; region?: string; musicOnly?: boolean; safeSearch?: boolean; }
export interface BackendTrack { id: string; title: string; artist: string; url: string; thumbnail: string | null; duration: number | null; source: string; uploadDate?: string | null; viewCount?: number | null; }
export function runSearchQuery(command: string, query: string, options?: SearchOptions) {
  return invoke<BackendTrack[]>('search_query', { command, query, options: options ?? null });
}
```

- [ ] **Step 2: Extend types and stores**

Add `'title' | 'length' | 'views'` to `SortOption`. Add `durationFilter: Writable<'any'|'short'|'medium'|'long'>`, `resultCount: Writable<10|20|30>`, `advancedQuery: Writable<string>` (default `''`). Extend `SORT_OPTIONS` with Title, Length, Views.

- [ ] **Step 3: Map new backend fields and widen source type**

In the local `BackendTrack` interface, widen `source` from the narrow union to `string`. In `trackToSearchResult`, set `views: t.viewCount ?? 0` and `uploadedAt: t.uploadDate ?? ''`, and map `source` to a valid `AudioSource`: `t.source === 'soundcloud' ? 'soundcloud' : 'youtube'` (generic query results default to YouTube-shaped handling; unknown sources still download by URL).

- [ ] **Step 4: Add client-side filter/sort helpers**

```ts
function applyFilters(list: SearchResult[]): SearchResult[] {
  return list.filter(r => {
    const d = r.duration || 0;
    if ($durationFilter === 'short' && d >= 180) return false;
    if ($durationFilter === 'medium' && (d < 180 || d > 600)) return false;
    if ($durationFilter === 'long' && d <= 600) return false;
    return true;
  });
}
function applySort(list: SearchResult[]): SearchResult[] {
  const s = [...list];
  switch ($sortOption) {
    case 'title': return s.sort((a,b) => a.title.localeCompare(b.title));
    case 'length': return s.sort((a,b) => (a.duration||0)-(b.duration||0));
    case 'views': return s.sort((a,b) => (b.views||0)-(a.views||0));
    case 'uploadDate': return s.sort((a,b) => (b.uploadedAt||'').localeCompare(a.uploadedAt||''));
    default: return s;
  }
}
```
Set `$: visibleResults = applySort(applyFilters(hasSearched ? searchResultsData : recommendedResults));`

- [ ] **Step 5: Wire advanced query into `handleSearch`**

When `$advancedQuery.trim()` is non-empty, call `runSearchQuery('ytsearch', raw, options)` with options assembled from the five settings stores (`limit: $resultCount`, `dateAfter: $searchDateAfter`, `language: $searchLanguage`, `region: $searchRegion`, `musicOnly: $searchMusicOnly`, `safeSearch: $searchSafeSearch`), then map with `trackToSearchResult`. Otherwise keep the existing source-based search path unchanged. Prefix the raw query with `ytsearch` if it has no `:` prefix so plain words work.

- [ ] **Step 6: Add UI controls**

In `.results-controls`: add a Duration `<select>` bound to `$durationFilter`, a Results `<select>` bound to `$resultCount`. Add an "Advanced query" text input bound to `$advancedQuery` with placeholder `ytsearch20:lofi` and a hint line "Any yt-dlp search prefix (ytsearch, scsearch, …)". Keep existing Sort/Quality/View controls.

- [ ] **Step 7: Add empty-state message**

When `visibleResults.length === 0 && hasSearched`, show "No results match these filters." instead of a blank area.

- [ ] **Step 8: Build to verify**

Run: `npm run build`
Expected: build succeeds.

- [ ] **Step 9: Commit**

```bash
git add tauri-music-player/src/frontend/components/SearchView.svelte tauri-music-player/src/frontend/commands/search.ts
git commit -m "Add advanced query field and filters to Search view"
```

---

### Task 5: Full release build + smoke check

**Files:** none (verification only)

- [ ] **Step 1: Full build**

Run: `cd tauri-music-player && npm run tauri build -- --no-bundle`
Expected: Rust + frontend bundle complete with no errors.

- [ ] **Step 2: Browser smoke check**

Run `npm run dev`, open `http://localhost:1420/`, navigate to Search, confirm the new query field and filter selects render and no console errors appear. Do not launch the desktop app.

- [ ] **Step 3: Final commit of any doc/spec updates**

```bash
git add tauri-music-player/docs/superpowers/specs/2026-12-18-more-search-options-design.md
git commit -m "Finalize search options spec"
```
