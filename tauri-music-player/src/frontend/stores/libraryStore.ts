import { writable, derived } from 'svelte/store';

/* ──────────────────────────────────────────────────────────
   Types
   ────────────────────────────────────────────────────────── */

export type TrackSource = 'youtube' | 'soundcloud' | 'local';
export type TimeFilter = 'all' | 'recently-added' | 'recently-played';
export type SourceFilter = 'all' | TrackSource;
export type SidebarSection = 'youtube' | 'local' | 'favorites' | 'playlists' | 'settings';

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
export const playlists = writable<Playlist[]>([]);
export const selectedIds = writable<Set<string>>(new Set());
export const activeSection = writable<SidebarSection>('youtube');
export const filters = writable<Filters>({
  genre: 'all',
  source: 'all',
  time: 'all',
  search: '',
});
export const queue = writable<LibraryTrack[]>([]);
export const isDragging = writable(false);
export const draggedTrackIds = writable<string[]>([]);

/* ──────────────────────────────────────────────────────────
   Derived
   ────────────────────────────────────────────────────────── */

function matchesFilters(track: LibraryTrack, f: Filters, section: SidebarSection): boolean {
  // Section filter
  if (section === 'youtube' && track.source !== 'youtube') return false;
  if (section === 'local' && track.source !== 'local') return false;
  if (section === 'favorites' && !track.favorite) return false;
  if (section === 'playlists' || section === 'settings') return false; // handled elsewhere

  // Genre
  if (f.genre !== 'all' && track.genre !== f.genre) return false;

  // Source (only when viewing all)
  if (section === 'youtube' && f.source !== 'all' && track.source !== f.source) return false;
  if (section === 'local' && f.source !== 'all' && track.source !== f.source) return false;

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
  [library, filters, activeSection],
  ([$library, $filters, $section]) =>
    $library
      .filter(t => matchesFilters(t, $filters, $section))
      .sort((a, b) => sortTracks(a, b, $filters))
);

export const currentPlaylist = derived(
  [playlists, activeSection, selectedIds],
  ([$playlists, $section, $selected]) => {
    if ($section !== 'playlists') return null;
    const firstId = $selected.values().next().value;
    if (!firstId) return null;
    return $playlists.find(p => p.trackIds.includes(firstId)) ?? null;
  }
);

export const selectionCount = derived(selectedIds, $s => $s.size);
export const isEmpty = derived(filteredLibrary, $l => $l.length === 0);
export const allGenres = derived(library, $l =>
  [...new Set($l.map(t => t.genre).filter(Boolean))].sort()
);
export const youtubeCount = derived(library, $l => $l.filter(t => t.source === 'youtube').length);
export const localCount = derived(library, $l => $l.filter(t => t.source === 'local').length);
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
  library.update(l => l.filter(t => !ids.includes(t.id)));
  selectedIds.update(s => { ids.forEach(id => s.delete(id)); return new Set(s); });
  playlists.update(pls => pls.map(p => ({ ...p, trackIds: p.trackIds.filter(id => !ids.includes(id)) })));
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
  library.update(l => {
    const startIdx = l.findIndex(t => t.id === startId);
    const endIdx = l.findIndex(t => t.id === endId);
    if (startIdx === -1 || endIdx === -1) return l;
    const [min, max] = startIdx < endIdx ? [startIdx, endIdx] : [endIdx, startIdx];
    const rangeIds = new Set(l.slice(min, max + 1).map(t => t.id));
    selectedIds.update(s => new Set([...s, ...rangeIds]));
    return l;
  });
}

export function clearSelection() {
  selectedIds.set(new Set());
}

export function addToQueue(tracks: LibraryTrack[]) {
  queue.update(q => [...q, ...tracks]);
}

export function playAll(tracks: LibraryTrack[]) {
  queue.set([...tracks]);
}

export function playShuffled(tracks: LibraryTrack[]) {
  const shuffled = [...tracks].sort(() => Math.random() - 0.5);
  queue.set(shuffled);
}

export function setActiveSection(section: SidebarSection) {
  activeSection.set(section);
  clearSelection();
}

export function setFilter<K extends keyof Filters>(key: K, value: Filters[K]) {
  filters.update(f => ({ ...f, [key]: value }));
}

export function createPlaylist(name: string, trackIds: string[] = []): string {
  const id = `pl-${Date.now()}`;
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
  playlists.update(pls => pls.filter(p => p.id !== playlistId));
}

export function exportPlaylist(playlistId: string): string {
  // returns JSON string for download
  const playlist = playlists.getValue().find(p => p.id === playlistId);
  const tracks = library.getValue().filter(t => playlist?.trackIds.includes(t.id));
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