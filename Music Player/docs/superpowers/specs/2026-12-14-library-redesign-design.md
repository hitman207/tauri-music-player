# Library Redesign — Design

Date: 2026-12-14
Status: Approved (direction A: top tabs)

## Intent

The Library view is cramped: it carries its own sidebar inside the app
sidebar (~480px of chrome at small widths), leaving ~544px for the song
list at 1024px window width. Remake LibraryView with a full-width content
layout: sections as top tabs, header actions, one filters row, roomier
rows. Behavior, store logic, and backend are unchanged.

## Layout (APPROVED)

```
┌─ App sidebar ─┬──────────────────────────────────────────────────┐
│               │  Downloads (12)          [▶ Play All] [🔀 Shuffle] │
│  ▸ Player     │  [⬇ Downloads][★ Favorites][☰ Playlists]  [⬆ Upload]│
│  ▸ Library    │  🔍 Search songs…          Genre ▾ Source ▾ Time ▾ │
│  ▸ Search     ├──────────────────────────────────────────────────┤
│               │  [cover] Song Title                      3:24  + 🗑 │
│               │          Artist · Album                         │
│               │  [cover] Next Song                       2:58  + 🗑 │
└───────────────┴──────────────────────────────────────────────────┘
```

- Internal Library sidebar removed entirely.
- Header: section title + count left; Play All (primary), Shuffle,
  Upload from Computer, Export Playlist right (Export as icon/small
  button in the same row).
- Tabs row: Downloads / Favorites / Playlists segmented pills with
  counts. Settings tab removed from Library (real Settings lives in
  the app sidebar gear → SettingsModal).
- Filters row: search input (grows) + Genre / Source / Time selects.
- Rows: density-token cover, title over artist · album, duration +
  source badge right, hover actions (+ queue, download for non-local,
  🗑 delete red on hover). Row height from density tokens.
- Playlists tab: playlist chips/cards row on top (select + drag-drop
  targets preserved exactly), song list below = selected playlist.
- Empty state: big ⬇, "No downloads yet", Upload button, drag-&-drop
  hint, drop-active outline. Settings placeholder branch removed.
- Narrow windows: tabs scroll horizontally, filters wrap, existing
  breakpoints adapt (artist/duration/source columns hide as today).

## Behavior preserved (no logic changes)

- Single-click select (ctrl/shift ranges), double-click play, Enter
- Context menu: Play / Add to playlist / New playlist / Remove / Export
- Delete key removal, 🗑 confirm dialog, backend persistence via
  removeTracks
- External file drag-&-drop import + drop-active outline
- Upload from Computer (dialog picker → saves folder → Downloads)
- Play All / Shuffle / Export Playlist JSON
- Genre/Source/Time/Search filters and their semantics
- Density presets (Compact/Comfortable/Spacious) via --space-* /
  --thumb-size / --control-size-* tokens; 9 themes via existing vars
  (LibraryView theme overrides retargeted to new classes where needed)

## Files

- `src/frontend/components/LibraryView.svelte` — markup restructure +
  CSS only. No script logic changes beyond navItems/activeSection
  wiring already present.
- No store, backend, or other component changes.

## Acceptance

- No internal sidebar; sections are top tabs; Downloads is default.
- Controls visible without scrolling the page (header/filters are in
  normal flow at top; list scrolls inside content area).
- All preserved behaviors above still work; build passes;
  density presets and themes still apply.
