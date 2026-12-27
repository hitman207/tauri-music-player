import { writable, derived, get } from 'svelte/store';
import { getLibrary, removeFromLibrary, type Song } from '../commands/library';
import { stopTrack as stopTrackCmd, setPlaybackQueue } from '../commands/playback';
import { setCurrentAndPlay, currentTrack, activeTab, skipRequest, endOfTrack, repeat, shuffle, isPlaying, lastPlaybackError } from './playerStore';

/* ──────────────────────────────────────────────────────────
   Types
   ────────────────────────────────────────────────────────── */

export type TrackSource = 'youtube' | 'soundcloud' | 'bilibili' | 'niconico' | 'local';
export type TimeFilter = 'all' | 'recently-added' | 'recently-played';
export type SourceFilter = 'all' | TrackSource;
export type SidebarSection = 'downloads' | 'favorites' | 'playlists' | 'settings';

export interface LibraryTrack {
  id: string;
  title: string;
  artist: string;
  album?: string;
  artwork?: string;
  duration: number; // seconds
  source: TrackSource;
  sourceUrl: string;
  genre?: string;
  addedAt: string; // ISO date
  lastPlayed?: string;
  playCount: number;
  favorite: boolean;
}

export interface Playlist {
  id: string;
  name: string;
  trackIds: string[];
  createdAt: string;
}

export interface Filters {
  genre: string;
  source: SourceFilter;
  time: TimeFilter;
  search: string;
}

/* ──────────────────────────────────────────────────────────
   State
   ────────────────────────────────────────────────────────── */

export const library = writable<LibraryTrack[]>([]);

function loadPlaylists(): Playlist[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem('playlists') ?? '');
    if (!Array.isArray(parsed)) return [];
    return parsed.flatMap((entry): Playlist[] => {
      if (typeof entry !== 'object' || entry === null) return [];
      const p = entry as Record<string, unknown>;
      if (typeof p.id !== 'string' || typeof p.name !== 'string' || !Array.isArray(p.trackIds)) return [];
      return [{
        id: p.id,
        name: p.name,
        trackIds: p.trackIds.filter((id): id is string => typeof id === 'string'),
        createdAt: typeof p.createdAt === 'string' ? p.createdAt : '',
      }];
    });
  } catch {
    return [];
  }
}

export const playlists = writable<Playlist[]>(loadPlaylists());
playlists.subscribe(v => { try { localStorage.setItem('playlists', JSON.stringify(v)); } catch {} });

function loadSelectedPlaylistId(): string | null {
  try {
    const id = localStorage.getItem('selected_playlist_id');
    return id && get(playlists).some(p => p.id === id) ? id : null;
  } catch {
    return null;
  }
}

export const selectedPlaylistId = writable<string | null>(loadSelectedPlaylistId());

export function selectPlaylist(id: string | null): void {
  selectedPlaylistId.set(id);
  try { id ? localStorage.setItem('selected_playlist_id', id) : localStorage.removeItem('selected_playlist_id'); } catch {}
}

playlists.subscribe(v => {
  const selectedId = get(selectedPlaylistId);
  if (selectedId && !v.some(p => p.id === selectedId)) {
    selectedPlaylistId.set(null);
    try { localStorage.removeItem('selected_playlist_id'); } catch {}
  }
});
export const selectedIds = writable<Set<string>>(new Set());
export const activeSection = writable<SidebarSection>('downloads');
export const filters = writable<Filters>({
  genre: 'all',
  source: 'all',
  time: 'all',
  search: '',
});
export const queue = writable<LibraryTrack[]>([]);

function loadAutoPlay(): boolean {
  try {
    return localStorage.getItem('auto_play') !== 'off';
  } catch {
    return true;
  }
}

export const autoPlayEnabled = writable<boolean>(loadAutoPlay());
autoPlayEnabled.subscribe(v => {
  try { localStorage.setItem('auto_play', v ? 'on' : 'off'); } catch {}
});

export const isDragging = writable(false);
export const draggedTrackIds = writable<string[]>([]);

/* ──────────────────────────────────────────────────────────
   Derived
   ────────────────────────────────────────────────────────── */

function matchesFilters(track: LibraryTrack, f: Filters, section: SidebarSection, playlistTrackIds: Set<string> | null = null): boolean {
  // Section filter: 'downloads' passes every track (genre/source/time/search below still apply)
  if (section === 'downloads') {
    // pass section stage for every track; fall through to downstream filters
  }
  if (section === 'favorites' && !track.favorite) return false;
  if (section === 'settings') return false;
  if (section === 'playlists') {
    if (!playlistTrackIds) return false;
    if (!playlistTrackIds.has(track.id)) return false;
    // fall through to downstream genre/source/time/search filters
  }

  // Genre
  if (f.genre !== 'all' && track.genre !== f.genre) return false;

  // Source (only when viewing all)
  if (section === 'downloads' && f.source !== 'all' && track.source !== f.source) return false;

  // Time
  if (f.time === 'recently-added') {
    const weekAgo = new Date();
    weekAgo.setDate(weekAgo.getDate() - 7);
    if (new Date(track.addedAt) < weekAgo) return false;
  } else if (f.time === 'recently-played') {
    if (!track.lastPlayed) return false;
  }

  // Search
  if (f.search) {
    const q = f.search.toLowerCase();
    if (!track.title.toLowerCase().includes(q) &&
        !track.artist.toLowerCase().includes(q) &&
        !(track.album?.toLowerCase().includes(q))) return false;
  }

  return true;
}

function sortTracks(a: LibraryTrack, b: LibraryTrack, f: Filters): number {
  if (f.time === 'recently-added') return new Date(b.addedAt).getTime() - new Date(a.addedAt).getTime();
  if (f.time === 'recently-played') {
    if (!a.lastPlayed && !b.lastPlayed) return 0;
    if (!a.lastPlayed) return 1;
    if (!b.lastPlayed) return -1;
    return new Date(b.lastPlayed).getTime() - new Date(a.lastPlayed).getTime();
  }
  return a.title.localeCompare(b.title);
}

export const filteredLibrary = derived(
  [library, filters, activeSection, playlists, selectedPlaylistId],
  ([$library, $filters, $section, $playlists, $selectedPlaylistId]) => {
    const selected = $playlists.find(p => p.id === $selectedPlaylistId);
    const playlistTrackIds = selected ? new Set(selected.trackIds) : null;
    return $library
      .filter(t => matchesFilters(t, $filters, $section, playlistTrackIds))
      .sort((a, b) => sortTracks(a, b, $filters));
  }
);

export const currentPlaylist = derived(
  [playlists, selectedPlaylistId],
  ([$p, $id]) => $p.find(p => p.id === $id) ?? null
);

export const selectionCount = derived(selectedIds, $s => $s.size);
export const isEmpty = derived(filteredLibrary, $l => $l.length === 0);
export const allGenres = derived(library, $l =>
  [...new Set($l.map(t => t.genre).filter(Boolean))].sort()
);
export const downloadsCount = derived(library, $l => $l.length);
export const favoritesCount = derived(library, $l => $l.filter(t => t.favorite).length);

/* ──────────────────────────────────────────────────────────
   Actions
   ────────────────────────────────────────────────────────── */

export function addTrack(track: LibraryTrack) {
  library.update(l => [...l, track]);
}

export function addTracks(tracks: LibraryTrack[]) {
  library.update(l => [...l, ...tracks]);
}

export function removeTracks(ids: string[]) {
  ids.forEach(id => void removeFromLibrary(id).catch(err => console.error('Failed to delete song from library:', err)));
  const cur = get(currentTrack);
  if (cur && ids.includes(cur.id)) {
    void stopTrackCmd().catch(() => {});
    isPlaying.set(false);
    currentTrack.set(null);
  }
  library.update(l => l.filter(t => !ids.includes(t.id)));
  selectedIds.update(s => { ids.forEach(id => s.delete(id)); return new Set(s); });
  playlists.update(pls => pls.map(p => ({ ...p, trackIds: p.trackIds.filter(id => !ids.includes(id)) })));
  queue.update(q => q.filter(t => !ids.includes(t.id)));
}

export function toggleFavorite(id: string) {
  library.update(l => l.map(t => t.id === id ? { ...t, favorite: !t.favorite } : t));
}

export function updatePlayCount(id: string) {
  library.update(l => l.map(t => t.id === id ? { ...t, playCount: t.playCount + 1, lastPlayed: new Date().toISOString() } : t));
}

export function selectTrack(id: string, ctrl = false, shift = false) {
  selectedIds.update(s => {
    const next = new Set(s);
    if (shift) {
      // shift+click: select range from last selected to this one
      // would need lastSelectedIndex - omitted for brevity
      next.add(id);
    } else if (ctrl) {
      next.has(id) ? next.delete(id) : next.add(id);
    } else {
      next.clear();
      next.add(id);
    }
    return next;
  });
}

export function selectRange(startId: string, endId: string) {
  const l = get(library);
  const startIdx = l.findIndex(t => t.id === startId);
  const endIdx = l.findIndex(t => t.id === endId);
  if (startIdx === -1 || endIdx === -1) return;
  const [min, max] = startIdx < endIdx ? [startIdx, endIdx] : [endIdx, startIdx];
  const rangeIds = l.slice(min, max + 1).map(t => t.id);
  selectedIds.update(s => new Set([...s, ...rangeIds]));
}

export function clearSelection() {
  selectedIds.set(new Set());
}

export function addToQueue(tracks: LibraryTrack[]) {
  queue.update(q => [...q, ...tracks]);
}

export function playTrack(track: LibraryTrack, list?: LibraryTrack[]): void {
  queue.set(list && list.length > 0 ? [...list] : [track]);
  selectTrack(track.id);
  void setCurrentAndPlay({ id: track.id, title: track.title, artist: track.artist, artwork: track.artwork, source: track.sourceUrl, duration: track.duration });
  activeTab.set('player');
}

export function playAll(tracks: LibraryTrack[]) {
  if (tracks.length === 0) return;
  playTrack(tracks[0], tracks);
}

/** Tracks to auto-advance through: selected playlist, else whole library. */
export function autoPlayTracks(): LibraryTrack[] {
  const plId = get(selectedPlaylistId);
  const pl = plId ? get(playlists).find((p) => p.id === plId) : null;
  const lib = get(library);
  return pl
    ? pl.trackIds.map((id) => lib.find((t) => t.id === id)).filter((t): t is LibraryTrack => Boolean(t))
    : lib;
}

/** When playback runs out of songs, start a randomized run from the library. */
function playRandomSongs(): boolean {
  let tracks = autoPlayTracks();
  if (tracks.length === 0) tracks = get(library);
  if (tracks.length === 0) return false;
  const curId = get(currentTrack)?.id;
  const pool = tracks.length > 1 && curId ? tracks.filter((t) => t.id !== curId) : tracks;
  playAll([...pool].sort(() => Math.random() - 0.5));
  lastPlaybackError.set('');
  return true;
}

/** Toggle automatic advancement to the next song without interrupting the current one. */
export function setAutoPlay(enabled: boolean): void {
  autoPlayEnabled.set(enabled);
  if (!enabled) return;
  let tracks = autoPlayTracks();
  if (tracks.length === 0) tracks = get(library);
  if (tracks.length === 0) return;
  const cur = get(currentTrack);
  if (cur) {
    queue.set(tracks);
  } else {
    playAll(tracks);
  }
}

export function toggleAutoPlay(): boolean {
  const next = !get(autoPlayEnabled);
  setAutoPlay(next);
  return next;
}

export function playShuffled(tracks: LibraryTrack[]) {
  if (tracks.length === 0) return;
  const shuffled = [...tracks].sort(() => Math.random() - 0.5);
  playTrack(shuffled[0], shuffled);
}

skipRequest.subscribe(req => {
  if (!req) return;
  skipRequest.set(null);
  const q = get(queue);
  if (!q.length) {
    if (get(autoPlayEnabled) && playRandomSongs()) return;
    lastPlaybackError.set('No songs in queue to play');
    return;
  }
  const cur = get(currentTrack);
  const idx = cur ? q.findIndex(t => t.id === cur.id) : -1;
  let targetIndex = 0;
  if (get(shuffle) && q.length > 1) {
    do {
      targetIndex = Math.floor(Math.random() * q.length);
    } while (targetIndex === idx);
  } else if (q.length === 1) {
    targetIndex = 0;
  } else if (idx === -1) {
    targetIndex = req === 'next' ? 0 : q.length - 1;
  } else if (req === 'next') {
    targetIndex = (idx + 1) % q.length;
  } else {
    targetIndex = (idx - 1 + q.length) % q.length;
  }
  playTrack(q[targetIndex], q);
});

endOfTrack.subscribe(flag => {
  if (!flag) return;
  endOfTrack.set(false);
  let q = get(queue);
  const cur = get(currentTrack);
  if (!cur) {
    isPlaying.set(false);
    return;
  }
  let curIdx = q.findIndex(t => t.id === cur.id);
  if (get(autoPlayEnabled) && (q.length < 2 || curIdx < 0)) {
    const fb = autoPlayTracks();
    if (fb.length > 0) {
      q = fb;
      curIdx = q.findIndex(t => t.id === cur.id);
    }
  }
  if (q.length === 0) {
    if (get(autoPlayEnabled) && playRandomSongs()) return;
    isPlaying.set(false);
    return;
  }
  const curTrack = curIdx >= 0 ? q[curIdx] : null;
  const repeatMode = get(repeat);
  if (repeatMode === 'one') {
    if (curTrack) playTrack(curTrack, q);
    else void setCurrentAndPlay(cur);
    return;
  }
  if (!get(autoPlayEnabled)) {
    isPlaying.set(false);
    return;
  }
  let target = curIdx >= 0 ? curIdx + 1 : 0;
  if (get(shuffle) && q.length > 1) {
    do {
      target = Math.floor(Math.random() * q.length);
    } while (target === curIdx);
  }
  if (target >= q.length) {
    if (repeatMode === 'all') {
      target = 0;
    } else {
      if (playRandomSongs()) return;
      isPlaying.set(false);
      return;
    }
  }
  playTrack(q[target], q);
});

// Keep the Rust playback queue in sync so background auto-advance and the mini
// panel's skip buttons work while the main WebView is destroyed.
const playbackQueueSync = derived(
  [queue, repeat, shuffle, autoPlayEnabled, currentTrack, library, playlists, selectedPlaylistId],
  ([$queue, $repeat, $shuffle, $autoPlay]) => {
    let list = $queue;
    if ($autoPlay && list.length < 2) {
      const fallback = autoPlayTracks();
      if (fallback.length > 0) list = fallback;
    }
    return {
      paths: list
        .map(t => t.sourceUrl)
        .filter((p): p is string => typeof p === 'string' && p.length > 0),
      repeat: $repeat,
      shuffle: $shuffle,
      autoplay: $autoPlay,
    };
  }
);

playbackQueueSync.subscribe(({ paths, repeat: repeatMode, shuffle: shuffleOn, autoplay }) => {
  try {
    void setPlaybackQueue(paths, repeatMode, shuffleOn, autoplay).catch(() => {});
  } catch {}
});

export function setActiveSection(section: SidebarSection) {
  activeSection.set(section);
  clearSelection();
}

export function setFilter<K extends keyof Filters>(key: K, value: Filters[K]) {
  filters.update(f => ({ ...f, [key]: value }));
}

export function createPlaylist(name: string, trackIds: string[] = []): string {
  const id = `pl-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  playlists.update(pls => [...pls, { id, name, trackIds, createdAt: new Date().toISOString() }]);
  return id;
}

export function addToPlaylist(playlistId: string, trackId: string) {
  playlists.update(pls => pls.map(p => {
    if (p.id !== playlistId) return p;
    if (p.trackIds.includes(trackId)) return p;
    return { ...p, trackIds: [...p.trackIds, trackId] };
  }));
}

export function removeFromPlaylist(playlistId: string, trackId: string) {
  playlists.update(pls => pls.map(p => p.id === playlistId ? { ...p, trackIds: p.trackIds.filter(id => id !== trackId) } : p));
}

export function deletePlaylist(playlistId: string) {
  if (get(selectedPlaylistId) === playlistId) selectPlaylist(null);
  playlists.update(pls => pls.filter(p => p.id !== playlistId));
}

export function exportPlaylist(playlistId: string): string {
  // returns JSON string for download
  const playlist = get(playlists).find(p => p.id === playlistId);
  const tracks = get(library).filter(t => playlist?.trackIds.includes(t.id));
  return JSON.stringify({ playlist: { ...playlist, tracks } }, null, 2);
}

export function startDrag(trackIds: string[]) {
  isDragging.set(true);
  draggedTrackIds.set(trackIds);
}

export function endDrag() {
  isDragging.set(false);
  draggedTrackIds.set([]);
}

export function importTracks(tracks: LibraryTrack[]) {
  library.update(l => {
    const existingIds = new Set(l.map(t => t.id));
    const novel = tracks.filter(t => !existingIds.has(t.id));
    return [...l, ...novel];
  });
}

/** Map a backend Song (camelCase) to the frontend LibraryTrack shape. */
export function songToTrack(song: Song): LibraryTrack {
  return {
    id: song.id,
    title: song.title,
    artist: song.artist,
    artwork: song.artwork ?? undefined,
    duration: song.duration ? song.duration / 1000 : 0,
    source: song.source,
    sourceUrl: song.path,
    addedAt: song.downloadedAt ?? new Date().toISOString(),
    playCount: 0,
    favorite: false,
  };
}

/**
 * Re-fetch the library from the backend (SQLite) and replace the store contents.
 * Used after downloads complete / files are imported so new songs appear immediately.
 */
export async function refreshLibrary(): Promise<void> {
  try {
    const songs = await getLibrary();
    library.set(songs.map(songToTrack));
  } catch (err) {
    console.error('Failed to refresh library:', err);
  }
}

/* ──────────────────────────────────────────────────────────
   Helpers
   ────────────────────────────────────────────────────────── */

export function formatDuration(seconds: number): string {
  if (!isFinite(seconds)) return '--:--';
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export function getSourceBadgeClass(source: TrackSource): string {
  return `source-badge source-${source}`;
}

export function getSourceLabel(source: TrackSource): string {
  return source.charAt(0).toUpperCase() + source.slice(1);
}