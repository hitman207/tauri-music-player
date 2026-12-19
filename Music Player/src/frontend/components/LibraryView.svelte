<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { createEventDispatcher } from 'svelte';
  import {
    library, playlists, selectedIds, activeSection, filters, filteredLibrary,
    selectionCount, allGenres, downloadsCount,
    selectTrack, selectRange, addToQueue, playAll, playShuffled,
    setActiveSection, setFilter, createPlaylist, addToPlaylist, removeTracks,
    startDrag, endDrag, draggedTrackIds,
    selectPlaylist, selectedPlaylistId,
    importTracks, refreshLibrary, playTrack, songToTrack, formatDuration, getSourceLabel,
    removeFromPlaylist, deletePlaylist,
    type LibraryTrack, type Playlist, type SidebarSection,
  } from '../stores/libraryStore';
  import { getSongArtwork, type Song } from '../commands/library';
  import { pickExportFolder, exportToFolder } from '../commands/export';
  import { currentTheme } from '../stores/playerStore';

  const dispatch = createEventDispatcher<{ download: string[] }>();

  /* ── local UI state ─────────────────────────────────────── */
  let searchInput = '';
  let lastSelectedId: string | null = null;
  let menu: { x: number; y: number } | null = null;
  let dragOverPlaylist: string | null = null;
  let externalDragOver = false;
  let isUploading = false;
  let uploadMessage = '';
  let uploadError = '';
  let playlistMessage = '';
  let playlistMessageTimer: ReturnType<typeof setTimeout> | undefined;
  let playlistView: 'overview' | 'detail' = 'overview';
  let artworkCache = new Map<string, string | null>();
  let artworkInFlight = new Set<string>();
  let coversDestroyed = false;
  let suppressClick = false;
  let suppressClickTs = 0;

  function showPlaylistMessage(msg: string) {
    playlistMessage = msg;
    clearTimeout(playlistMessageTimer);
    playlistMessageTimer = setTimeout(() => (playlistMessage = ''), 2500);
  }

  function safe(name: string): string {
    return name.replace(/[\\/:*?"<>|]/g, '').trim() || 'playlist';
  }

  async function exportSelection(name: string, tracks: LibraryTrack[]): Promise<void> {
    const folder = await pickExportFolder();
    if (!folder) return;
    try {
      const json = JSON.stringify({ playlist: { name, tracks } }, null, 2);
      // libraryStore keeps the local file path in sourceUrl (from song.path).
      // Streaming entries carry a URL instead — the backend skips non-files.
      const sources = tracks.map((t) => t.sourceUrl).filter((p) => !!p && !/^https?:\/\//i.test(p));
      const res = await exportToFolder(folder, `${safe(name)}.json`, json, sources);
      showPlaylistMessage(
        `Exported ${res.copied} song(s) + playlist.json to ${res.folder}${res.skipped ? ` (${res.skipped} skipped)` : ''}`,
      );
    } catch (err) {
      showPlaylistMessage('Export failed: ' + String(err));
    }
  }

  function uniquePlaylistName(): string {
    let n = $playlists.length + 1;
    let name = `Playlist ${n}`;
    while ($playlists.some((p) => p.name === name)) {
      n++;
      name = `Playlist ${n}`;
    }
    return name;
  }

  const navItems: { id: SidebarSection; label: string; icon: string }[] = [
    { id: 'downloads', label: 'Downloads', icon: '⬇' },
    { id: 'playlists', label: 'Playlists', icon: '📋' },
  ];

  function sectionCount(id: SidebarSection, counts: {
    downloads: number; playlists: number;
  }): number {
    switch (id) {
      case 'downloads': return counts.downloads;
      case 'playlists': return counts.playlists;
      default: return 0;
    }
  }

  /* ── playlist overview/detail ─────────────────────────── */
  $: selectedPlaylist = $playlists.find((p) => p.id === $selectedPlaylistId) ?? null;
  $: playlistTracks = selectedPlaylist
    ? selectedPlaylist.trackIds.map((id) => $library.find((t) => t.id === id)).filter((t): t is LibraryTrack => Boolean(t))
    : [];
  $: playlistTotalSec = playlistTracks.reduce((sum, t) => sum + (t.duration || 0), 0);
  $: isPlaylistOverview = $activeSection === 'playlists' && playlistView === 'overview';
  $: isPlaylistDetail = $activeSection === 'playlists' && playlistView === 'detail' && !!selectedPlaylist;

  function onSectionTabClick(id: SidebarSection) {
    setActiveSection(id);
    if (id === 'playlists') playlistView = 'overview';
  }

  function openPlaylist(id: string) {
    selectPlaylist(id);
    playlistView = 'detail';
    loadCovers();
  }

  function backToOverview() {
    playlistView = 'overview';
  }

  function tracksForPlaylist(pl: Playlist): LibraryTrack[] {
    return pl.trackIds.map((id) => $library.find((t) => t.id === id)).filter((t): t is LibraryTrack => Boolean(t));
  }

  function artUrl(t: LibraryTrack, cache: Map<string, string | null> = artworkCache): string | null {
    return t.artwork ?? cache.get(t.id) ?? null;
  }

  function coverUrls(pl: Playlist, cache: Map<string, string | null> = artworkCache): (string | null)[] {
    return tracksForPlaylist(pl).slice(0, 4).map((t) => artUrl(t, cache));
  }

  function paddedCoverUrls(pl: Playlist, cache: Map<string, string | null> = artworkCache): (string | null)[] {
    const urls = coverUrls(pl, cache);
    if (!urls.some(Boolean)) return urls;
    const tiles = [...urls];
    while (tiles.length < 4) tiles.push(null);
    return tiles;
  }

  function formatTotalDuration(sec: number): string {
    const total = Math.round(sec);
    if (total >= 3600) {
      const h = Math.floor(total / 3600);
      const m = Math.floor((total % 3600) / 60);
      return m > 0 ? `${h} hr ${m} min` : `${h} hr`;
    }
    if (total >= 60) return `${Math.floor(total / 60)} min`;
    return `${total} sec`;
  }

  function formatPlaylistDate(iso: string): string {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleDateString();
  }

  function handleRemoveFromPlaylist(track: LibraryTrack) {
    if (!$selectedPlaylistId) return;
    removeFromPlaylist($selectedPlaylistId, track.id);
    showPlaylistMessage(`Removed "${track.title}" from "${selectedPlaylist?.name}"`);
  }

  function handleDeletePlaylist() {
    if (!selectedPlaylist) return;
    const name = selectedPlaylist.name;
    const id = selectedPlaylist.id;
    if (!confirm(`Delete playlist "${name}"? Its songs stay in your library.`)) return;
    deletePlaylist(id);
    playlistView = 'overview';
    showPlaylistMessage(`Deleted "${name}"`);
  }

  function handleExportCurrentPlaylist() {
    if (!selectedPlaylist) return;
    void exportSelection(selectedPlaylist.name || 'playlist', playlistTracks);
  }

  /* ── mosaic cover artwork ─────────────────────────────── */
  function ensureArtwork(t: LibraryTrack) {
    if (t.artwork) {
      if (!artworkCache.has(t.id)) artworkCache.set(t.id, t.artwork);
      return;
    }
    if (artworkCache.has(t.id) || artworkInFlight.has(t.id)) return;
    artworkInFlight.add(t.id);
    getSongArtwork(t.sourceUrl)
      .then((url) => {
        if (coversDestroyed) return;
        artworkCache.set(t.id, url ?? null);
        artworkCache = new Map(artworkCache);
      })
      .catch(() => {
        if (coversDestroyed) return;
        artworkCache.set(t.id, null);
        artworkCache = new Map(artworkCache);
      })
      .finally(() => {
        artworkInFlight.delete(t.id);
      });
  }

  function loadCovers() {
    for (const pl of $playlists) {
      tracksForPlaylist(pl).slice(0, 4).forEach(ensureArtwork);
    }
  }

  $: coversKey = $activeSection === 'playlists'
    ? `${$playlists.map((pl) => `${pl.id}:${tracksForPlaylist(pl).slice(0, 4).map((t) => t.id).join(',')}`).join('|')}|${$library.map((t) => t.id).join(',')}`
    : '';
  $: if (coversKey) loadCovers();

  function updateSearch() {
    setFilter('search', searchInput);
  }

  function clearSearch() {
    searchInput = '';
    setFilter('search', '');
  }

  /* ── selection ──────────────────────────────────────────── */
  function onRowClick(e: MouseEvent, track: LibraryTrack) {
    if (suppressClick && Date.now() - suppressClickTs < 300) {
      suppressClick = false;
      return;
    }
    if (e.shiftKey && lastSelectedId && lastSelectedId !== track.id) {
      selectRange(lastSelectedId, track.id);
    } else if (e.ctrlKey || e.metaKey) {
      selectTrack(track.id, true);
      lastSelectedId = track.id;
    } else {
      selectTrack(track.id);
      lastSelectedId = track.id;
    }
  }

  function selectedTracks(): LibraryTrack[] {
    return $filteredLibrary.filter(t => $selectedIds.has(t.id));
  }

  /* ── context menu ───────────────────────────────────────── */
  function openMenu(e: MouseEvent, track: LibraryTrack) {
    e.preventDefault();
    e.stopPropagation();
    if (!$selectedIds.has(track.id)) {
      selectTrack(track.id);
      lastSelectedId = track.id;
    }
    menu = {
      x: Math.min(e.clientX, window.innerWidth - 220),
      y: Math.min(e.clientY, window.innerHeight - 160),
    };
  }

  function closeMenu() {
    menu = null;
  }

  function menuAddToPlaylist(playlistId: string) {
    const playlist = $playlists.find((p) => p.id === playlistId);
    $selectedIds.forEach(id => addToPlaylist(playlistId, id));
    closeMenu();
    if (playlist) showPlaylistMessage(`Added to "${playlist.name}"`);
  }

  function menuNewPlaylistFromSelection() {
    if ($selectedIds.size === 0) {
      closeMenu();
      return;
    }
    const id = createPlaylist(uniquePlaylistName(), [...$selectedIds]);
    if (id) {
      selectPlaylist(id);
      setActiveSection('playlists');
      playlistView = 'detail';
    }
    closeMenu();
  }

  function handleNewPlaylistChipClick() {
    const name = prompt('New playlist name:', uniquePlaylistName());
    if (name?.trim()) {
      const id = createPlaylist(name.trim(), [...$selectedIds]);
      selectPlaylist(id);
      setActiveSection('playlists');
      playlistView = 'detail';
    }
  }

  function menuRemove() {
    if (isPlaylistDetail && $selectedPlaylistId) {
      const ids = [...$selectedIds];
      ids.forEach((id) => removeFromPlaylist($selectedPlaylistId!, id));
      showPlaylistMessage(`Removed from "${selectedPlaylist?.name}"`);
    } else {
      removeTracks([...$selectedIds]);
    }
    closeMenu();
  }

  function menuExport() {
    void exportSelection('selection', selectedTracks());
    closeMenu();
  }

  /* ── quick actions ──────────────────────────────────────── */
  function handlePlayAll() {
    playAll($filteredLibrary);
  }

  function handleShuffle() {
    playShuffled($filteredLibrary);
  }

  function handleExportPlaylist() {
    void exportSelection('library', $filteredLibrary);
  }

  function handleDownload(track: LibraryTrack) {
    dispatch('download', [track.id]);
  }

  function handleDelete(track: LibraryTrack): void {
    if (!confirm(`Delete "${track.title}" from your library?\nIts copy in the app saves folder (if any) will also be deleted.`)) return;
    removeTracks([track.id]);
  }

  /* ── drag & drop ────────────────────────────────────────── */
  function onDragStart(e: DragEvent, track: LibraryTrack) {
    const ids = $selectedIds.has(track.id) ? [...$selectedIds] : [track.id];
    if (!$selectedIds.has(track.id)) selectTrack(track.id);
    startDrag(ids);
    if (e.dataTransfer) {
      e.dataTransfer.setData('application/x-track-ids', JSON.stringify(ids));
      e.dataTransfer.effectAllowed = 'copyMove';
    }
  }

  function onDragEnd() {
    endDrag();
    dragOverPlaylist = null;
  }

  function onPlaylistDragOver(e: DragEvent, playlistId: string) {
    e.preventDefault();
    dragOverPlaylist = playlistId;
  }

  function onPlaylistDragLeave() {
    dragOverPlaylist = null;
  }

  function onPlaylistDrop(e: DragEvent, playlistId: string) {
    e.preventDefault();
    e.stopPropagation();
    dragOverPlaylist = null;
    const raw = e.dataTransfer?.getData('application/x-track-ids');
    let ids: string[] = [];
    if (raw) {
      try {
        ids = JSON.parse(raw);
      } catch { /* ignore malformed payloads */ }
    } else {
      ids = get(draggedTrackIds);
    }
    if (ids.length > 0) {
      const playlist = $playlists.find((p) => p.id === playlistId);
      ids.forEach(id => addToPlaylist(playlistId, id));
      if (playlist) showPlaylistMessage(`Added to "${playlist.name}"`);
    }
    endDrag();
  }

  function onNewPlaylistDrop(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    dragOverPlaylist = null;
    const raw = e.dataTransfer?.getData('application/x-track-ids');
    let ids: string[] = [];
    if (raw) {
      try {
        ids = JSON.parse(raw);
      } catch { /* ignore malformed payloads */ }
    } else {
      ids = get(draggedTrackIds);
    }
    if (ids.length > 0) {
      const name = uniquePlaylistName();
      const id = createPlaylist(name, ids);
      selectPlaylist(id);
      showPlaylistMessage(`Created "${name}"`);
    }
    endDrag();
  }

  /* ── pointer-based drag (primary path: works despite Tauri native drop) ── */
  let pointerDrag: {
    startX: number;
    startY: number;
    ids: string[];
    track: LibraryTrack;
    dragging: boolean;
  } | null = null;
  let pointerGhost: HTMLDivElement | null = null;

  function playlistIdFromPoint(x: number, y: number): string | null {
    const el = document.elementFromPoint(x, y);
    if (!el) return null;
    if (el.closest('[data-new-playlist]')) return '__new__';
    return el.closest('[data-playlist-id]')?.getAttribute('data-playlist-id') ?? null;
  }

  function removePointerGhost() {
    pointerGhost?.remove();
    pointerGhost = null;
  }

  function removePointerListeners() {
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerup', onPointerUp);
    window.removeEventListener('pointercancel', onPointerCancel);
  }

  function cleanupPointerDrag() {
    removePointerListeners();
    removePointerGhost();
    pointerDrag = null;
    dragOverPlaylist = null;
  }

  function onPointerDown(e: PointerEvent, track: LibraryTrack) {
    suppressClick = false;
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest('button')) return;
    const ids = $selectedIds.has(track.id) ? [...$selectedIds] : [track.id];
    pointerDrag = { startX: e.clientX, startY: e.clientY, ids, track, dragging: false };
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onPointerCancel);
  }

  function onPointerMove(e: PointerEvent) {
    const drag = pointerDrag;
    if (!drag) return;
    if (!drag.dragging) {
      const dx = e.clientX - drag.startX;
      const dy = e.clientY - drag.startY;
      if (Math.hypot(dx, dy) <= 6) return;
      drag.dragging = true;
      if (!$selectedIds.has(drag.track.id)) {
        selectTrack(drag.track.id);
        lastSelectedId = drag.track.id;
      }
      startDrag(drag.ids);
      const firstTitle =
        $filteredLibrary.find((t) => t.id === drag.ids[0])?.title ?? drag.track.title;
      const ghost = document.createElement('div');
      ghost.textContent =
        drag.ids.length > 1 ? `${firstTitle} +${drag.ids.length - 1} more` : firstTitle;
      ghost.style.cssText =
        'position:fixed;z-index:9999;pointer-events:none;padding:6px 12px;border-radius:999px;background:#1a1d26;color:#e8eaf0;border:1px solid #4f8cff;font-size:0.82rem;box-shadow:0 8px 24px rgba(0,0,0,0.35);max-width:280px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;';
      document.body.appendChild(ghost);
      pointerGhost = ghost;
    }
    if (pointerGhost) {
      pointerGhost.style.left = `${e.clientX + 12}px`;
      pointerGhost.style.top = `${e.clientY + 12}px`;
    }
    dragOverPlaylist = playlistIdFromPoint(e.clientX, e.clientY);
  }

  function onPointerUp(e: PointerEvent) {
    const drag = pointerDrag;
    if (!drag) return;
    if (drag.dragging) {
      const pid = playlistIdFromPoint(e.clientX, e.clientY);
      if (pid === '__new__') {
        const name = uniquePlaylistName();
        const id = createPlaylist(name, drag.ids);
        selectPlaylist(id);
        showPlaylistMessage(`Created "${name}"`);
      } else if (pid) {
        const playlist = $playlists.find((p) => p.id === pid);
        drag.ids.forEach((id) => addToPlaylist(pid, id));
        if (playlist) showPlaylistMessage(`Added to "${playlist.name}"`);
      }
      suppressClick = true;
      suppressClickTs = Date.now();
    }
    cleanupPointerDrag();
    endDrag();
  }

  function onPointerCancel() {
    cleanupPointerDrag();
    endDrag();
  }

  /* ── external file drop (add to library) ────────────────── */
  // In Tauri 2 the webview intercepts OS file drops, so HTML5 dataTransfer.files
  // is empty. Use the Tauri drag-drop event API to get real absolute paths.
  const AUDIO_EXT = /\.(mp3|flac|wav|ogg|m4a|aac|opus)$/i;

  async function importDroppedFiles(paths: string[]) {
    const audio = paths.filter(p => AUDIO_EXT.test(p));
    if (audio.length === 0) return;
    try {
      const songs = await invoke<Song[]>('import_files', { paths: audio });
      importTracks(songs.map(songToTrack));
      setActiveSection('downloads');
    } catch (err) {
      console.error('Failed to import dropped files:', err);
    }
  }

  /* ── upload from computer (native file picker) ─────────── */
  async function handleUploadFromComputer(): Promise<void> {
    if (isUploading) return;
    uploadMessage = '';
    uploadError = '';
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        multiple: true,
        directory: false,
        title: 'Select audio files to upload',
        filters: [
          { name: 'Audio files', extensions: ['mp3', 'flac', 'wav', 'ogg', 'm4a', 'aac', 'opus'] },
        ],
      });
      if (!selected) return;
      const paths = (Array.isArray(selected) ? selected : [selected]).filter(
        (p): p is string => typeof p === 'string',
      );
      const audio = paths.filter(p => AUDIO_EXT.test(p));
      if (audio.length === 0) {
        uploadError = 'No audio files selected.';
        return;
      }
      isUploading = true;
      const songs = await invoke<Song[]>('import_files', { paths: audio });
      importTracks(songs.map(songToTrack));
      setActiveSection('downloads');
      uploadMessage =
        songs.length > 0
          ? `Added ${songs.length} song${songs.length === 1 ? '' : 's'} to your library.`
          : 'No new songs were added — those files may already be in your library.';
      await refreshLibrary();
    } catch (err) {
      console.error('Upload from computer failed:', err);
      uploadError = `Upload failed: ${String(err)}`;
    } finally {
      isUploading = false;
    }
  }

  let unlistenDragDrop: (() => void) | null = null;

  onMount(async () => {
    try {
      unlistenDragDrop = await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === 'enter') {
          externalDragOver = true;
        } else if (event.payload.type === 'drop') {
          externalDragOver = false;
          importDroppedFiles(event.payload.paths);
        } else if (event.payload.type === 'leave') {
          externalDragOver = false;
        }
      });
      // Load persisted library from the backend on start.
      refreshLibrary();
      // Repair legacy rows whose artist was stored as "Unknown Artist"
      // (downloaded files are untagged, so there is no tag to re-read).
      try {
        const fixed = await invoke<number>('backfill_unknown_artists');
        if (fixed > 0) refreshLibrary();
      } catch {
        // Backfill is best-effort — a failed lookup leaves rows untouched.
      }
    } catch {
      // Browser/dev environment without Tauri — HTML5 drop fallback below still works.
    }
  });

  onDestroy(() => {
    coversDestroyed = true;
    unlistenDragDrop?.();
    cleanupPointerDrag();
    clearTimeout(playlistMessageTimer);
  });

  // HTML5 fallback (non-Tauri environments only; in Tauri dataTransfer.files is empty).
  function onExternalDrop(e: DragEvent) {
    e.preventDefault();
    externalDragOver = false;
    const files = e.dataTransfer?.files;
    if (!files || files.length === 0) return;
    const paths = Array.from(files)
      .filter(f => AUDIO_EXT.test(f.name))
      .map(f => (f as File & { path?: string }).path ?? '')
      .filter(p => p !== '');
    if (paths.length > 0) importDroppedFiles(paths);
  }

  /* ── empty state copy ───────────────────────────────────── */
  function emptyState(): { icon: string; title: string; hint: string; showUpload?: boolean } {
    switch ($activeSection) {
      case 'downloads':
        return {
          icon: '⬇',
          title: 'No downloads yet',
          hint: 'Songs you download or import will appear here',
        };
      case 'playlists': {
        if ($playlists.length === 0) {
          return {
            icon: '📋',
            title: 'No playlists yet',
            hint: 'Drag songs onto “New Playlist” to create one',
            showUpload: false,
          };
        }
        if (!selectedPlaylist || selectedPlaylist.trackIds.length === 0) {
          return {
            icon: '📋',
            title: 'This playlist is empty',
            hint: 'Switch to Downloads, right-click a song and add it here',
            showUpload: false,
          };
        }
        return {
          icon: '📋',
          title: 'Nothing matches your search/filters',
          hint: 'Try adjusting your search or filters',
          showUpload: false,
        };
      }
      default:
        return {
          icon: '🎧',
          title: 'Nothing to show',
          hint: 'Try adjusting your search or filters',
        };
    }
  }
</script>

<svelte:window on:click={closeMenu} on:keydown={(e) => {
  if (e.key === 'Escape') closeMenu();
  if (e.key === 'Delete' && $selectionCount > 0 && menu === null) menuRemove();
}} />

<div
  class="library-view"
  data-theme={$currentTheme}
  role="region"
  aria-label="Music library"
  on:dragover|preventDefault
  on:dragleave={(e) => { e.preventDefault(); externalDragOver = false; }}
  on:drop|preventDefault={onExternalDrop}
>
  <!-- ── Library header ─────────────────────────────────────────── -->
  <div class="library-header">
    <div class="library-title-row">
      <h2 class="library-title">
        {isPlaylistDetail && selectedPlaylist ? selectedPlaylist.name : navItems.find((n) => n.id === $activeSection)?.label ?? 'Downloads'}
        <span class="library-count">({isPlaylistDetail ? playlistTracks.length : sectionCount($activeSection, {
          downloads: $downloadsCount,
          playlists: $playlists.length,
        })})</span>
      </h2>
      <div class="header-actions">
        {#if $activeSection === 'downloads'}
          <button class="btn primary" on:click={handlePlayAll} disabled={$filteredLibrary.length === 0}>
            ▶ Play All
          </button>
          <button class="btn" on:click={handleShuffle} disabled={$filteredLibrary.length === 0}>
            🔀 Shuffle
          </button>
        {/if}
        <button
          class="btn primary"
          on:click={handleUploadFromComputer}
          disabled={isUploading}
          aria-label="Upload audio files from your computer"
        >
          {isUploading ? 'Uploading…' : '⬆ Upload from Computer'}
        </button>
        {#if $activeSection === 'downloads'}
          <button class="btn" on:click={handleExportPlaylist} disabled={$filteredLibrary.length === 0}>
            ⬇ Export Playlist
          </button>
        {/if}
      </div>
    </div>

    <div class="section-tabs" role="tablist" aria-label="Library sections">
      {#each navItems as item (item.id)}
        <button
          class="section-tab"
          class:active={$activeSection === item.id}
          role="tab"
          aria-selected={$activeSection === item.id}
          on:click={() => onSectionTabClick(item.id)}
        >
          <span class="section-tab-icon" aria-hidden="true">{item.icon}</span>
          <span class="section-tab-label">{item.label}</span>
          <span class="section-tab-count">{sectionCount(item.id, {
            downloads: $downloadsCount,
            playlists: $playlists.length,
          })}</span>
        </button>
      {/each}
    </div>

      {#if uploadMessage}
        <p class="upload-status ok" role="status">{uploadMessage}</p>
      {:else if uploadError}
        <p class="upload-status error" role="alert">{uploadError}</p>
      {/if}
      {#if playlistMessage}
        <p class="upload-status ok" role="status">{playlistMessage}</p>
      {/if}

      {#if !isPlaylistOverview}
      <div class="filter-bar">
        <div class="search">
          <input
            type="text"
            placeholder="Search title, artist, album…"
            bind:value={searchInput}
            on:input={updateSearch}
          />
          {#if searchInput}
            <button class="clear" on:click={clearSearch} aria-label="Clear search">×</button>
          {/if}
        </div>

        <select
          value={$filters.genre}
          on:change={(e) => setFilter('genre', e.currentTarget.value)}
        >
          <option value="all">All Genres</option>
          {#each $allGenres as genre (genre)}
            <option value={genre}>{genre}</option>
          {/each}
        </select>

        <select
          value={$filters.source}
          on:change={(e) => setFilter('source', /** @type {any} */ (e.currentTarget.value))}
        >
          <option value="all">All Sources</option>
          <option value="youtube">YouTube</option>
          <option value="soundcloud">SoundCloud</option>
          <option value="local">Local</option>
        </select>

        <select
          value={$filters.time}
          on:change={(e) => setFilter('time', /** @type {any} */ (e.currentTarget.value))}
        >
          <option value="all">All Time</option>
          <option value="recently-added">Recently Added</option>
          <option value="recently-played">Recently Played</option>
        </select>
      </div>
      {/if}
  </div>

  <main class="content">
    {#if $activeSection === 'downloads'}
      <div class="playlist-chips">
        {#each $playlists as pl (pl.id)}
          <div
            class="playlist-chip"
            class:active={$selectedPlaylistId === pl.id}
            class:drop-target={dragOverPlaylist === pl.id}
            role="button"
            tabindex="0"
            aria-pressed={$selectedPlaylistId === pl.id}
            data-playlist-id={pl.id}
            on:click={() => selectPlaylist(pl.id)}
            on:dragover={(e) => onPlaylistDragOver(e, pl.id)}
            on:dragleave={onPlaylistDragLeave}
            on:drop={(e) => onPlaylistDrop(e, pl.id)}
            on:keydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                selectPlaylist(pl.id);
              }
            }}
          >
            <span class="playlist-name">{pl.name}</span>
            <span class="playlist-count">{pl.trackIds.length}</span>
          </div>
        {/each}
        <div
          class="playlist-chip new"
          class:drop-target={dragOverPlaylist === '__new__'}
          role="button"
          tabindex="0"
          data-new-playlist="true"
          on:click={handleNewPlaylistChipClick}
          on:dragover={(e) => onPlaylistDragOver(e, '__new__')}
          on:dragleave={onPlaylistDragLeave}
          on:drop={(e) => onNewPlaylistDrop(e)}
          on:keydown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              handleNewPlaylistChipClick();
            }
          }}
        >
          + New Playlist (drop songs here)
        </div>
      </div>
    {/if}

    {#if isPlaylistOverview}
      <section class="playlist-overview" aria-label="Playlists">
        <div class="playlist-grid">
          {#each $playlists as pl (pl.id)}
            {@const tiles = paddedCoverUrls(pl, artworkCache)}
            {@const artCount = tiles.filter(Boolean).length}
            <div
              class="playlist-card"
              class:active={$selectedPlaylistId === pl.id}
              class:drop-target={dragOverPlaylist === pl.id}
              role="button"
              tabindex="0"
              aria-label={`Open playlist ${pl.name}`}
              data-playlist-id={pl.id}
              on:click={() => openPlaylist(pl.id)}
              on:keydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  openPlaylist(pl.id);
                }
              }}
              on:dragover={(e) => onPlaylistDragOver(e, pl.id)}
              on:dragleave={onPlaylistDragLeave}
              on:drop={(e) => onPlaylistDrop(e, pl.id)}
            >
              <div class="playlist-card-cover">
                <div class="cover-mosaic" class:single={artCount === 1}>
                  {#if artCount === 0}
                    <div class="cover-fallback">
                      <span class="cover-fallback-glyph" aria-hidden="true">📋</span>
                      <span class="cover-fallback-letter">{pl.name.trim().charAt(0).toUpperCase() || '?'}</span>
                    </div>
                  {:else if artCount === 1}
                    <img class="cover-tile" src={tiles.find(Boolean) ?? ''} alt="" loading="lazy" />
                  {:else}
                    {#each tiles as url, i (i)}
                      {#if url}
                        <img class="cover-tile" src={url} alt="" loading="lazy" />
                      {:else}
                        <div class="cover-tile empty"></div>
                      {/if}
                    {/each}
                  {/if}
                </div>
                {#if tracksForPlaylist(pl).length > 0}
                  <button
                    class="card-play-btn"
                    title={`Play ${pl.name}`}
                    aria-label={`Play ${pl.name}`}
                    on:click|stopPropagation={() => playAll(tracksForPlaylist(pl))}
                  >▶</button>
                {/if}
              </div>
              <div class="playlist-card-meta">
                <p class="playlist-card-name">{pl.name}</p>
                <p class="playlist-card-sub">{pl.trackIds.length} songs</p>
              </div>
            </div>
          {/each}

          <button
            type="button"
            class="playlist-card new-card"
            class:drop-target={dragOverPlaylist === '__new__'}
            data-new-playlist="true"
            aria-label="New Playlist"
            on:click={handleNewPlaylistChipClick}
            on:dragover={(e) => onPlaylistDragOver(e, '__new__')}
            on:dragleave={onPlaylistDragLeave}
            on:drop={(e) => onNewPlaylistDrop(e)}
          >
            <span class="new-card-glyph" aria-hidden="true">＋</span>
            <span class="playlist-card-name">New Playlist</span>
            <span class="playlist-card-sub">Create a playlist</span>
          </button>
        </div>
        {#if $playlists.length === 0}
          <p class="overview-hint">No playlists yet. Create one with “New Playlist”, or drag songs onto it.</p>
        {/if}
      </section>
    {:else}
      {#if isPlaylistDetail && selectedPlaylist}
        {@const heroTiles = paddedCoverUrls(selectedPlaylist, artworkCache)}
        {@const heroArtCount = heroTiles.filter(Boolean).length}
        <section class="playlist-detail">
          <button class="btn back-btn" on:click={backToOverview}>← Playlists</button>
          <div class="playlist-hero">
            <div class="playlist-hero-cover">
              <div class="cover-mosaic" class:single={heroArtCount === 1}>
                {#if heroArtCount === 0}
                  <div class="cover-fallback">
                    <span class="cover-fallback-glyph" aria-hidden="true">📋</span>
                    <span class="cover-fallback-letter">{selectedPlaylist.name.trim().charAt(0).toUpperCase() || '?'}</span>
                  </div>
                {:else if heroArtCount === 1}
                  <img class="cover-tile" src={heroTiles.find(Boolean) ?? ''} alt="" loading="lazy" />
                {:else}
                  {#each heroTiles as url, i (i)}
                    {#if url}
                      <img class="cover-tile" src={url} alt="" loading="lazy" />
                    {:else}
                      <div class="cover-tile empty"></div>
                    {/if}
                  {/each}
                {/if}
              </div>
            </div>
            <div class="playlist-hero-info">
              <p class="playlist-eyebrow">Playlist</p>
              <h2 class="playlist-hero-name">{selectedPlaylist.name}</h2>
              <p class="playlist-hero-meta">
                {playlistTracks.length} songs{#if playlistTotalSec > 0} · {formatTotalDuration(playlistTotalSec)}{/if}{#if selectedPlaylist.createdAt} · Created {formatPlaylistDate(selectedPlaylist.createdAt)}{/if}
              </p>
              <div class="playlist-hero-actions">
                <button
                  class="hero-play-btn"
                  title="Play"
                  aria-label="Play playlist"
                  disabled={playlistTracks.length === 0}
                  on:click={() => playAll(playlistTracks)}
                >▶</button>
                <button class="btn" on:click={() => playShuffled(playlistTracks)}>🔀 Shuffle</button>
                <button class="btn" on:click={handleExportCurrentPlaylist}>⬇ Export</button>
                <button class="btn danger-btn" on:click={handleDeletePlaylist}>🗑 Delete playlist</button>
              </div>
            </div>
          </div>
        </section>
      {/if}

    {#if $filteredLibrary.length === 0}
      <div class="empty-state" class:drop-active={externalDragOver}>
        <div class="empty-icon" aria-hidden="true">{emptyState().icon}</div>
        <p class="empty-title">{emptyState().title}</p>
        <p class="empty-hint">{emptyState().hint}</p>
        {#if emptyState().showUpload !== false}
          <button
            class="btn primary upload-empty-btn"
            on:click={handleUploadFromComputer}
            disabled={isUploading}
            aria-label="Upload audio files from your computer"
          >
            {isUploading ? 'Uploading…' : '⬆ Upload from Computer'}
          </button>
        {/if}
        {#if externalDragOver && emptyState().showUpload !== false}
          <p class="drop-hint">Drop audio files to add them to your library</p>
        {/if}
      </div>
    {:else}
      <div
        class="song-list"
        class:detail={isPlaylistDetail}
        role="listbox"
        aria-multiselectable="true"
        class:drop-active={externalDragOver}
      >
        <div class="row header">
          {#if isPlaylistDetail}<div class="cell index">#</div>{/if}
          <div class="cell thumb"></div>
          <div class="cell title">Title</div>
          <div class="cell artist">Artist</div>
          <div class="cell duration">⏱</div>
          <div class="cell source">Source</div>
          <div class="cell actions"></div>
        </div>

        {#each $filteredLibrary as track, i (track.id)}
          <div
            class="row"
            class:selected={$selectedIds.has(track.id)}
            class:multi={$selectedIds.size > 1}
            role="option"
            aria-selected={$selectedIds.has(track.id)}
            tabindex="0"
            on:pointerdown={(e) => onPointerDown(e, track)}
            on:click={(e) => onRowClick(e, track)}
            on:dblclick={() => playTrack(track, $filteredLibrary)}
            on:contextmenu={(e) => openMenu(e, track)}
            on:dragstart={(e) => onDragStart(e, track)}
            on:dragend={onDragEnd}
            on:keydown={(e) => e.key === 'Enter' && onRowClick(e, track)}
          >
            {#if isPlaylistDetail}<div class="cell index">{i + 1}</div>{/if}
            <div class="cell thumb">
              {#if track.artwork}
                <img src={track.artwork} alt="" loading="lazy" />
              {:else}
                <div class="thumb-fallback">♪</div>
              {/if}
            </div>

            <div class="cell title">
              <span class="song-title">{track.title}</span>
              {#if track.album}<span class="song-album">{track.album}</span>{/if}
            </div>

            <div class="cell artist">{track.artist}</div>

            <div class="cell duration">{formatDuration(track.duration)}</div>

            <div class="cell source">
              <span class="badge badge-{track.source}">{getSourceLabel(track.source)}</span>
            </div>

            <div class="cell actions">
              <button
                class="row-action"
                title="Add to queue"
                on:click|stopPropagation={() => addToQueue([track])}
              >＋</button>
              {#if track.source !== 'local'}
                <button
                  class="row-action"
                  title="Download"
                  on:click|stopPropagation={() => handleDownload(track)}
                >⬇</button>
              {/if}
              {#if isPlaylistDetail}
                <button
                  class="row-action"
                  title="Remove from playlist"
                  aria-label={`Remove "${track.title}" from playlist`}
                  on:click|stopPropagation={() => handleRemoveFromPlaylist(track)}
                >×</button>
              {:else}
                <button
                  class="row-action delete-action"
                  title="Delete song"
                  aria-label={`Delete "${track.title}"`}
                  on:click|stopPropagation={() => handleDelete(track)}
                >🗑</button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
    {/if}
  </main>

  <!-- ── Context menu ────────────────────────────────────── -->
  {#if menu}
    <div
      class="context-menu"
      class:has-playlists={$playlists.length > 0}
      style="top:{menu.y}px; left:{menu.x}px;"
      role="menu"
      tabindex="0"
      on:click|stopPropagation
      on:keydown={(e) => e.key === 'Escape' && closeMenu()}
    >
      <button
        class="menu-item"
        role="menuitem"
        on:click={() => { closeMenu(); const t = selectedTracks()[0]; if (t) playTrack(t, $filteredLibrary); }}
      >▶ Play</button>
      {#if $playlists.length > 0}
        <div class="menu-label">Add to playlist</div>
        {#each $playlists as pl (pl.id)}
          <button class="menu-item" role="menuitem" on:click={() => menuAddToPlaylist(pl.id)}>
            {pl.name}
          </button>
        {/each}
        <div class="menu-sep"></div>
      {/if}
      <button
        class="menu-item"
        role="menuitem"
        on:click={menuNewPlaylistFromSelection}
      >New playlist from selection</button>
      <button class="menu-item danger" role="menuitem" on:click={menuRemove}>{isPlaylistDetail ? 'Remove from playlist' : 'Remove'}</button>
      <button class="menu-item" role="menuitem" on:click={menuExport}>Export</button>
    </div>
  {/if}
</div>

<style>
  /* ── Root & theme variables ───────────────────────────── */
  .library-view {
    --bg-color: #12141a;
    --panel-bg: #1a1d26;
    --text-color: #e8eaf0;
    --text-secondary: #9aa0b0;
    --border-color: #2a2e3a;
    --accent-color: #4f8cff;

    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    overflow: hidden;
    font-family: inherit;
    background: var(--bg-color);
    color: var(--text-color);
  }

  /* ── Library header ──────────────────────────────────────────── */
  .library-header {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    background: var(--panel-bg);
    border-bottom: 1px solid var(--border-color);
  }

  .library-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  .library-title {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-color);
  }

  .library-count {
    color: var(--text-secondary);
    font-size: 0.9em;
    font-weight: 400;
  }

  .header-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .section-tabs {
    display: inline-flex;
    align-self: flex-start;
    max-width: 100%;
    gap: var(--space-1);
    padding: var(--space-1);
    background: var(--bg-color);
    border: 1px solid var(--border-color);
    border-radius: 999px;
    overflow-x: auto;
    scrollbar-width: thin;
  }

  .section-tab {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
    gap: 0.4rem;
    padding: var(--space-1) var(--space-2);
    background: transparent;
    border: none;
    border-radius: 999px;
    color: var(--text-secondary);
    font: inherit;
    font-size: 0.88rem;
    white-space: nowrap;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .section-tab:hover {
    background: color-mix(in srgb, var(--accent-color) 12%, transparent);
    color: var(--text-color);
  }

  .section-tab.active {
    background: var(--accent-color);
    color: var(--bg-color);
  }

  .section-tab-icon {
    font-size: 0.95em;
  }

  .section-tab-count {
    font-size: 0.72rem;
    padding: 1px 7px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text-secondary) 18%, transparent);
    color: inherit;
  }

  .section-tab.active .section-tab-count {
    background: color-mix(in srgb, var(--bg-color) 25%, transparent);
  }

  .playlist-chips {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4) 0;
  }

  .playlist-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    padding: var(--space-1) var(--space-2);
    border-radius: 999px;
    border: 1px solid var(--border-color);
    background: var(--panel-bg);
    font-size: 0.82rem;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .playlist-chip.active {
    border-color: var(--accent-color);
    background: color-mix(in srgb, var(--accent-color) 18%, transparent);
    color: var(--text-color);
  }

  .playlist-chip.drop-target {
    border-color: var(--accent-color);
    background: color-mix(in srgb, var(--accent-color) 15%, transparent);
    color: var(--text-color);
  }

  .playlist-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .playlist-count {
    font-size: 0.72rem;
    opacity: 0.7;
  }

  .playlist-chip.new {
    border: 1px dashed var(--border-color);
    background: transparent;
    cursor: pointer;
    font-size: 0.78rem;
  }

  .playlist-chip.new:hover {
    border-color: var(--accent-color);
    color: var(--text-color);
  }

  /* ── Playlist overview ─────────────────────────────────── */
  .playlist-overview {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    padding: var(--space-3) var(--space-4) var(--space-4);
  }

  .playlist-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(calc(var(--media-thumb-width) * 1.5), 1fr));
    gap: var(--space-3);
    align-items: start;
  }

  .playlist-card {
    position: relative;
    padding: var(--space-2);
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    cursor: pointer;
    transition: transform .15s, box-shadow .15s, border-color .15s, background .15s;
  }

  .playlist-card:hover {
    transform: translateY(-3px);
    box-shadow: 0 10px 24px rgba(0, 0, 0, .35);
  }

  .playlist-card.active {
    border-color: var(--accent-color);
    box-shadow: inset 0 0 0 1px var(--accent-color);
  }

  .playlist-card.drop-target {
    border-color: var(--accent-color);
    background: color-mix(in srgb, var(--accent-color) 15%, var(--panel-bg));
  }

  .playlist-card-cover {
    position: relative;
    margin-bottom: var(--space-2);
  }

  .cover-mosaic {
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 10px;
    overflow: hidden;
    background: color-mix(in srgb, var(--accent-color) 14%, var(--panel-bg));
  }

  .cover-mosaic.single {
    grid-template-columns: 1fr;
    grid-template-rows: 1fr;
  }

  .cover-tile {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .cover-tile.empty {
    background: linear-gradient(135deg, color-mix(in srgb, var(--accent-color) 35%, var(--panel-bg)), color-mix(in srgb, var(--accent-color) 12%, var(--bg-color)));
  }

  .cover-fallback {
    grid-column: 1 / -1;
    grid-row: 1 / -1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    background: linear-gradient(135deg, color-mix(in srgb, var(--accent-color) 45%, var(--panel-bg)), color-mix(in srgb, var(--accent-color) 18%, var(--bg-color)));
    color: color-mix(in srgb, var(--text-color) 88%, transparent);
  }

  .cover-fallback-letter {
    font-size: 2rem;
    font-weight: 700;
    line-height: 1;
  }

  .cover-fallback-glyph {
    font-size: 1rem;
    opacity: .75;
  }

  .card-play-btn {
    position: absolute;
    right: var(--space-2);
    bottom: var(--space-2);
    width: var(--control-size-sm);
    height: var(--control-size-sm);
    border-radius: 50%;
    border: none;
    background: var(--accent-color);
    color: var(--bg-color);
    font-size: 1rem;
    cursor: pointer;
    opacity: 0;
    transform: translateY(4px);
    transition: opacity .15s, transform .15s;
    box-shadow: 0 6px 16px rgba(0, 0, 0, .4);
  }

  .playlist-card:hover .card-play-btn,
  .playlist-card:focus-within .card-play-btn {
    opacity: 1;
    transform: none;
  }

  .playlist-card-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .playlist-card-name {
    margin: 0;
    font-size: .95rem;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .playlist-card-sub {
    margin: 0;
    font-size: .8rem;
    color: var(--text-secondary);
  }

  .new-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    width: 100%;
    font: inherit;
    text-align: left;
    color: var(--text-color);
    border-style: dashed;
    background: transparent;
  }

  .new-card-glyph {
    font-size: 2rem;
    line-height: 1;
    color: var(--text-secondary);
    margin-bottom: var(--space-1);
  }

  .overview-hint {
    margin: var(--space-4) auto 0;
    max-width: 34rem;
    text-align: center;
    color: var(--text-secondary);
    font-size: .88rem;
  }

  /* ── Playlist detail hero ──────────────────────────────── */
  .playlist-detail {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
  }

  .back-btn {
    align-self: flex-start;
    margin: var(--space-2) var(--space-4) 0;
  }

  .playlist-hero {
    flex-shrink: 0;
    display: flex;
    gap: var(--space-4);
    align-items: flex-end;
    padding: var(--space-3) var(--space-4);
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent-color) 26%, var(--panel-bg)), var(--bg-color));
    border-bottom: 1px solid var(--border-color);
  }

  .playlist-hero-cover {
    flex: none;
    width: clamp(176px, calc(var(--media-thumb-width) * 1.75), 232px);
  }

  .playlist-hero-cover .cover-fallback-letter {
    font-size: 3.5rem;
  }

  .playlist-hero-info {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .playlist-eyebrow {
    margin: 0;
    font-size: .72rem;
    font-weight: 600;
    letter-spacing: .08em;
    text-transform: uppercase;
    color: var(--text-secondary);
  }

  .playlist-hero-name {
    margin: 0;
    font-size: 2rem;
    font-weight: 700;
    line-height: 1.1;
    overflow-wrap: anywhere;
  }

  .playlist-hero-meta {
    margin: 0;
    font-size: .85rem;
    color: var(--text-secondary);
  }

  .playlist-hero-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  .hero-play-btn {
    width: var(--control-size-md);
    height: var(--control-size-md);
    border-radius: 50%;
    border: none;
    background: var(--accent-color);
    color: var(--bg-color);
    font-size: 1.15rem;
    cursor: pointer;
    transition: transform .12s, background .15s, opacity .15s;
  }

  .hero-play-btn:hover:not(:disabled) {
    transform: scale(1.05);
  }

  .hero-play-btn:disabled {
    opacity: .45;
    cursor: not-allowed;
  }

  .btn.danger-btn:hover {
    border-color: #ef4444;
    color: #ef4444;
    background: color-mix(in srgb, #ef4444 14%, transparent);
  }

  .song-list.detail .row {
    grid-template-columns: 2.5rem calc(var(--thumb-size) + var(--space-2)) minmax(140px, 2fr) minmax(90px, 1fr) 64px 92px 104px;
  }

  .cell.index {
    text-align: center;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
    font-size: .85rem;
  }

  @media (max-width: 900px) {
    .playlist-hero {
      flex-direction: column;
      align-items: flex-start;
      gap: var(--space-2);
    }

    .playlist-hero-cover {
      width: 176px;
    }

    .playlist-hero-name {
      font-size: 1.6rem;
    }
  }

  /* ── Main content ─────────────────────────────────────── */
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .btn {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    background: transparent;
    color: var(--text-color);
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
    transition: background 0.15s ease, transform 0.1s ease, border-color 0.15s ease;
  }

  .btn:hover:not(:disabled) {
    border-color: var(--accent-color);
    background: color-mix(in srgb, var(--accent-color) 12%, transparent);
  }

  .btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .btn.primary {
    background: var(--accent-color);
    border-color: var(--accent-color);
    color: var(--bg-color);
    font-weight: 600;
  }

  .btn.primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent-color) 85%, white);
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .upload-status {
    margin: 0;
    font-size: 0.82rem;
    color: var(--text-secondary);
  }

  .upload-status.ok {
    color: #22c55e;
  }

  .upload-status.error {
    color: #ef4444;
  }

  .filter-bar {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    align-items: center;
  }

  .search {
    position: relative;
    flex: 1;
    min-width: 180px;
  }

  .search input {
    width: 100%;
    padding: var(--space-1) 2rem var(--space-1) var(--space-2);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    background: var(--bg-color);
    color: var(--text-color);
    font: inherit;
    font-size: 0.85rem;
    box-sizing: border-box;
  }

  .search input:focus {
    outline: none;
    border-color: var(--accent-color);
  }

  .search input::placeholder {
    color: var(--text-secondary);
  }

  .clear {
    position: absolute;
    right: 0.4rem;
    top: 50%;
    transform: translateY(-50%);
    padding: 0 0.4rem;
    background: none;
    border: none;
    color: var(--text-secondary);
    font-size: 1.1rem;
    line-height: 1;
    cursor: pointer;
  }

  .filter-bar select {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    background: var(--bg-color);
    color: var(--text-color);
    font: inherit;
    font-size: 0.82rem;
    cursor: pointer;
  }

  .filter-bar select:focus {
    outline: none;
    border-color: var(--accent-color);
  }

  /* ── Song list ────────────────────────────────────────── */
  .song-list {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .row {
    display: grid;
    grid-template-columns: calc(var(--thumb-size) + var(--space-2)) minmax(140px, 2fr) minmax(90px, 1fr) 64px 92px 104px;
    align-items: center;
    gap: 0.5rem;
    padding: var(--space-1) var(--space-3);
    border-bottom: 1px solid color-mix(in srgb, var(--border-color) 55%, transparent);
    cursor: pointer;
    transition: background 0.12s ease;
    user-select: none;
  }

  .row:hover {
    background: color-mix(in srgb, var(--accent-color) 7%, transparent);
  }

  .row.selected {
    background: color-mix(in srgb, var(--accent-color) 16%, transparent);
    box-shadow: inset 3px 0 0 var(--accent-color);
  }

  .row.header {
    position: sticky;
    top: 0;
    z-index: 2;
    padding: var(--space-1) var(--space-3);
    background: var(--panel-bg);
    border-bottom: 1px solid var(--border-color);
    color: var(--text-secondary);
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    cursor: default;
  }

  .cell {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .thumb {
    width: var(--thumb-size);
    height: var(--thumb-size);
  }

  .thumb img,
  .thumb-fallback {
    width: var(--thumb-size);
    height: var(--thumb-size);
    border-radius: 6px;
    object-fit: cover;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .thumb-fallback {
    background: color-mix(in srgb, var(--accent-color) 18%, transparent);
    color: var(--accent-color);
    font-size: 1.1rem;
  }

  .title {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .song-title {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .song-album {
    font-size: 0.75rem;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artist,
  .duration {
    color: var(--text-secondary);
    font-size: 0.85rem;
  }

  .duration {
    font-variant-numeric: tabular-nums;
  }

  /* ── Source badges: YouTube purple, SoundCloud orange, Local green ── */
  .badge {
    display: inline-block;
    padding: 2px 9px;
    border-radius: 10px;
    font-size: 0.68rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    color: #fff;
  }

  .badge-youtube {
    background: #a855f7;
  }

  .badge-soundcloud {
    background: #ff7a2f;
  }

  .badge-local {
    background: #22c55e;
    color: #0b2213;
  }

  /* ── Hover row actions ────────────────────────────────── */
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.25rem;
    opacity: 0;
    transition: opacity 0.15s ease;
  }

  .row:hover .actions,
  .row:focus-within .actions {
    opacity: 1;
  }

  .row-action {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.9rem;
    cursor: pointer;
    transition: background 0.12s ease, color 0.12s ease;
  }

  .row-action:hover {
    background: color-mix(in srgb, var(--accent-color) 22%, transparent);
    color: var(--text-color);
  }

  .delete-action:hover { background: color-mix(in srgb, #ef4444 20%, transparent); color: #ef4444; }

  /* ── Empty states ─────────────────────────────────────── */
  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    padding: var(--space-5);
    text-align: center;
    color: var(--text-secondary);
  }

  .empty-state.drop-active,
  .song-list.drop-active {
    outline: 2px dashed var(--accent-color);
    outline-offset: -8px;
  }

  .empty-icon {
    font-size: 2.6rem;
    margin-bottom: 0.4rem;
    animation: float 3s ease-in-out infinite;
  }

  .empty-title {
    margin: 0;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-color);
  }

  .empty-hint {
    margin: 0;
    font-size: 0.85rem;
  }

  .drop-hint {
    margin: 0.6rem 0 0;
    font-size: 0.85rem;
    color: var(--accent-color);
    font-weight: 600;
  }

  .upload-empty-btn {
    margin-top: 0.6rem;
  }

  @keyframes float {
    0%, 100% { transform: translateY(0); }
    50% { transform: translateY(-8px); }
  }

  /* ── Context menu ─────────────────────────────────────── */
  .context-menu {
    position: fixed;
    z-index: 1000;
    min-width: 200px;
    max-height: 320px;
    overflow-y: auto;
    padding: var(--space-1);
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    box-shadow: 0 8px 28px rgba(0, 0, 0, 0.35);
  }

  .menu-label {
    padding: 0.35rem 0.6rem 0.25rem;
    font-size: 0.68rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-secondary);
  }

  .menu-item {
    display: block;
    width: 100%;
    padding: var(--space-1) var(--space-2);
    background: none;
    border: none;
    border-radius: 6px;
    color: var(--text-color);
    font: inherit;
    font-size: 0.84rem;
    text-align: left;
    cursor: pointer;
    transition: background 0.12s ease;
  }

  .menu-item:hover {
    background: color-mix(in srgb, var(--accent-color) 16%, transparent);
  }

  .menu-item.danger:hover {
    background: color-mix(in srgb, #ef4444 20%, transparent);
  }

  .menu-sep {
    height: 1px;
    margin: 0.3rem 0.4rem;
    background: var(--border-color);
  }

  /* ── Theme-adaptive overrides (class on documentElement) ── */
  :global(.theme-retro) .library-view {
    --bg-color: #f4ecd8;
    --panel-bg: #e8dcc0;
    --text-color: #3b2f1e;
    --text-secondary: #7a6a4f;
    --border-color: #c9b98f;
    --accent-color: #b3541e;
  }

  :global(.theme-retro) .row,
  :global(.theme-retro) .section-tab,
  :global(.theme-retro) .playlist-chip,
  :global(.theme-retro) .playlist-card,
  :global(.theme-retro) .btn {
    border-radius: 2px;
  }

  :global(.theme-retro) .empty-icon {
    animation: float 5s ease-in-out infinite;
  }

  :global(.theme-classic) .library-view {
    --bg-color: #fafafa;
    --panel-bg: #ffffff;
    --text-color: #1a1a1a;
    --text-secondary: #6b7280;
    --border-color: #e5e7eb;
    --accent-color: #2563eb;
  }

  :global(.theme-zen) .library-view {
    --bg-color: #0e1214;
    --panel-bg: #141a1d;
    --text-color: #dfe7e4;
    --text-secondary: #7d8c88;
    --border-color: #232d31;
    --accent-color: #22d3aa;
  }

  :global(.theme-zen) .row.selected {
    background: color-mix(in srgb, var(--accent-color) 12%, transparent);
  }

  :global(.theme-zen) .section-tab,
  :global(.theme-zen) .playlist-chip,
  :global(.theme-zen) .btn,
  :global(.theme-zen) .badge,
  :global(.theme-zen) .thumb-fallback {
    border-radius: 999px;
  }

  :global(.theme-zen) .empty-icon {
    animation: float 4s ease-in-out infinite, glow 2.5s ease-in-out infinite;
  }

  @keyframes glow {
    0%, 100% { filter: drop-shadow(0 0 2px var(--accent-color)); opacity: 1; }
    50% { filter: drop-shadow(0 0 12px var(--accent-color)); opacity: 0.85; }
  }

  /* Dark/light theme defaults follow root variables; other themes
     (dark, light, ocean, neon, forest, gold) use global CSS variables
     when defined. */
  :global(.theme-ocean) .library-view {
    --bg-color: #0b1626;
    --panel-bg: #10203a;
    --text-color: #dbe9f5;
    --text-secondary: #7e97ad;
    --border-color: #1c3350;
    --accent-color: #38bdf8;
  }

  :global(.theme-neon) .library-view {
    --bg-color: #0d0217;
    --panel-bg: #150529;
    --text-color: #f2e6ff;
    --text-secondary: #a084c0;
    --border-color: #2c1050;
    --accent-color: #e83e8c;
  }

  :global(.theme-forest) .library-view {
    --bg-color: #10160f;
    --panel-bg: #182117;
    --text-color: #e2e8dc;
    --text-secondary: #8a9a80;
    --border-color: #263124;
    --accent-color: #6cbf5a;
  }

  :global(.theme-gold) .library-view {
    --bg-color: #171310;
    --panel-bg: #221b14;
    --text-color: #f3e8d5;
    --text-secondary: #a3906e;
    --border-color: #3a2f1f;
    --accent-color: #d9a441;
  }

  /* ── Scrollbar ────────────────────────────────────────── */
  .section-tabs::-webkit-scrollbar {
    height: 4px;
  }

  .song-list::-webkit-scrollbar,
  .playlist-overview::-webkit-scrollbar,
  .context-menu::-webkit-scrollbar {
    width: 8px;
  }

  .song-list::-webkit-scrollbar-track {
    background: transparent;
  }

  .song-list::-webkit-scrollbar-thumb,
  .playlist-overview::-webkit-scrollbar-thumb,
  .context-menu::-webkit-scrollbar-thumb {
    background: var(--border-color);
    border-radius: 4px;
  }

  .song-list::-webkit-scrollbar-thumb:hover {
    background: var(--accent-color);
  }

  /* ── Responsive ───────────────────────────────────────── */
  @media (max-width: 640px) {
    .row {
      grid-template-columns: 44px minmax(100px, 2fr) 60px;
    }

    .song-list.detail .row {
      grid-template-columns: 44px minmax(100px, 2fr) 60px;
    }

    .song-list.detail .cell.index {
      display: none;
    }

    .cell.artist,
    .cell.duration,
    .cell.source,
    .header .cell.artist,
    .header .cell.duration,
    .header .cell.source {
      display: none;
    }
  }

  /* ── Reduced motion ───────────────────────────────────── */
  @media (prefers-reduced-motion: reduce) {
    .empty-icon,
    .row,
    .section-tab,
    .btn,
    .playlist-chip,
    .playlist-card,
    .card-play-btn,
    .hero-play-btn,
    .row-action,
    .menu-item,
    .actions {
      animation: none;
      transition: none;
    }
  }



</style>
