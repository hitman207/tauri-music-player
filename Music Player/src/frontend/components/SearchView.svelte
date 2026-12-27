<script context="module" lang="ts">
  let recommendationsCache: SearchResult[] | null = null;
  let recommendationsPromise: Promise<SearchResult[]> | null = null;
</script>

<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { writable, get, type Writable } from 'svelte/store';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { invoke } from '@tauri-apps/api/core';
  import { download, previewTrack } from '../commands/download';
  import { runSearchQuery } from '../commands/search';
  import { refreshLibrary } from '../stores/libraryStore';
  import StudioSearchHero from './StudioSearchHero.svelte';
  import { currentTrack, isPlaying, currentTime, duration, isPreviewing, playPreview, stopPreview, searchLanguage, searchRegion, searchSafeSearch, searchDateAfter, searchMusicOnly } from '../stores/playerStore';

  // Studio skin shows the editorial hero (with search built in) above the results.
  export let studio = false;

  export type AudioSource = 'youtube' | 'soundcloud' | 'bilibili' | 'niconico' | 'local' | 'all';
  export type ViewMode = 'grid' | 'list';
  export type SortOption = 'relevance' | 'uploadDate' | 'viewCount' | 'title' | 'length' | 'views';
  export type QualityLevel = 'best' | 'high' | 'medium';
  export type DownloadStatus = 'queued' | 'downloading' | 'completed' | 'failed' | 'cancelled';

  export interface SearchResult {
    id: string; title: string; artist: string; thumbnailUrl: string;
    duration: number; views: number; source: AudioSource; url: string;
    uploadedAt: string; fileSize: number;
  }

  export interface DownloadItem {
    id: string; result: SearchResult; status: DownloadStatus; progress: number;
    bytesDownloaded: number; totalBytes: number; speedBytes: number;
    etaSeconds: number; startTime: number;
  }

  export const searchQuery: Writable<string> = writable('');
  export const activeSource: Writable<AudioSource> = writable('youtube');
  export const viewMode: Writable<ViewMode> = writable('grid');
  export const sortOption: Writable<SortOption> = writable('relevance');
  export const qualityLevel: Writable<QualityLevel> = writable('best');
  export const durationFilter: Writable<'any' | 'short' | 'medium' | 'long'> = writable('any');
  export const resultCount: Writable<10 | 20 | 30> = writable(10);
  export const advancedQuery: Writable<string> = writable('');
  export const showAdvancedQuery: Writable<boolean> = writable(
    typeof localStorage !== 'undefined' ? localStorage.getItem('show_advanced_query') === 'true' : false
  );
  showAdvancedQuery.subscribe(v => {
    if (typeof localStorage !== 'undefined') localStorage.setItem('show_advanced_query', String(v));
  });

  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('searchview_quality');
    if (saved === 'best' || saved === 'high' || saved === 'medium') {
      qualityLevel.set(saved);
    }
  }

  export const downloadQueue: Writable<DownloadItem[]> = writable([]);
  $: activeDownloads = $downloadQueue.filter(item => item.status === 'downloading');

  const SOURCES: { id: AudioSource; label: string }[] = [
    { id: 'youtube', label: 'YouTube' },
    { id: 'soundcloud', label: 'SoundCloud' },
    { id: 'bilibili', label: 'Bilibili' },
    { id: 'niconico', label: 'Niconico' },
    { id: 'local', label: 'Local Files' },
    { id: 'all', label: 'All Sources' },
  ];

  const QUALITY_OPTIONS: { id: QualityLevel; label: string; bitrate: string }[] = [
    { id: 'best', label: 'Best', bitrate: '320 kbps' },
    { id: 'high', label: 'High', bitrate: '192 kbps' },
    { id: 'medium', label: 'Medium', bitrate: '128 kbps' },
  ];

  const SORT_OPTIONS: { id: SortOption; label: string }[] = [
    { id: 'relevance', label: 'Relevance' },
    { id: 'uploadDate', label: 'Upload date' },
    { id: 'viewCount', label: 'View count' },
    { id: 'title', label: 'Title (A–Z)' },
    { id: 'length', label: 'Length (short first)' },
    { id: 'views', label: 'Most views' },
  ];

  let searchResultsData: SearchResult[] = [];
  let visibleResults: SearchResult[] = [];

  let hasSearched = false;
  let recommendedResults: SearchResult[] = [];
  let isLoadingRecommendations = false;
  let recommendationsError = '';
  let previewLoadingId: string | null = null;
  let previewError = '';
  const PREFETCH_HOVER_INTENT_MS = 120;
  const PREFETCH_MAX_CONCURRENT = 4;
  const prefetchedUrls = new Set<string>();
  const prefetchFailedUrls = new Set<string>();
  const prefetchInflightUrls = new Set<string>();
  let prefetchQueue: string[] = [];
  let prefetchActiveCount = 0;
  let prefetchHoverTimer: ReturnType<typeof setTimeout> | null = null;
  let prefetchPendingUrl: string | null = null;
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
      case 'title': return s.sort((a, b) => a.title.localeCompare(b.title));
      case 'length': return s.sort((a, b) => (a.duration || 0) - (b.duration || 0));
      case 'views': return s.sort((a, b) => (b.views || 0) - (a.views || 0));
      case 'uploadDate': return s.sort((a, b) => (b.uploadedAt || '').localeCompare(a.uploadedAt || ''));
      default: return s;
    }
  }

  // Svelte tracks store values only when referenced directly in a reactive
  // statement, so touch these here or filter/sort changes won't recompute.
  $: {
    void $durationFilter;
    void $sortOption;
    visibleResults = applySort(applyFilters(hasSearched ? searchResultsData : recommendedResults));
  }

  interface BackendTrack {
    id: string; title: string; artist: string; url: string;
    thumbnail: string | null; duration: number | null;
    source: string;
    uploadDate?: string | null;
    viewCount?: number | null;
  }

  function toAudioSource(value: string): AudioSource {
    switch (value) {
      case 'youtube':
      case 'soundcloud':
      case 'bilibili':
      case 'niconico':
      case 'local':
        return value;
      default:
        return 'youtube';
    }
  }

  function trackToSearchResult(t: BackendTrack, source: AudioSource): SearchResult {
    return {
      id: t.id,
      title: t.title,
      artist: t.artist,
      thumbnailUrl: t.thumbnail ?? '',
      duration: t.duration ?? 0,
      views: t.viewCount ?? 0,
      source: toAudioSource(t.source),
      url: t.url,
      uploadedAt: t.uploadDate ?? '',
      fileSize: 0,
    };
  }

  let isSearching = false;
  let searchError = '';

  async function fetchSearchResults(query: string, source: AudioSource): Promise<SearchResult[]> {
    if (source === 'bilibili' || source === 'niconico') {
      const command = source === 'bilibili' ? 'bilisearch' : 'nicosearch';
      const tracks = await runSearchQuery(command, query, { limit: $resultCount });
      return tracks.map(t => trackToSearchResult(t, source));
    }
    if (source === 'local' || source === 'all') {
      // Local/all use the default YouTube search path (library-only browsing lives in Library).
      const tracks = await invoke<BackendTrack[]>('search', { query });
      return tracks.map(t => trackToSearchResult(t, source));
    }
    const command = source === 'soundcloud' ? 'search_soundcloud' : 'search';
    const tracks = await invoke<BackendTrack[]>(command, { query });
    return tracks.map(t => trackToSearchResult(t, source));
  }

  async function handleSearch(): Promise<void> {
    const query = $searchQuery.trim();
    const advanced = $showAdvancedQuery ? $advancedQuery.trim() : '';
    if ((!query && !advanced) || isSearching) return;
    hasSearched = true;

    isSearching = true;
    searchError = '';
    searchResultsData = [];
    try {
      if (advanced) {
        // Accept yt-dlp search prefixes; plain text defaults to YouTube search.
        const match = advanced.match(/^(ytsearchdate|ytsearch|scsearch|bilisearch|nicosearchdate|nicosearch)\d*:(.*)$/i);
        const command = match ? match[1].toLowerCase() : 'ytsearch';
        const rawQuery = (match ? match[2] : advanced).trim();
        if (!rawQuery) throw new Error('Enter a search term after the prefix.');
        const tracks = await runSearchQuery(command, rawQuery, {
          limit: $resultCount,
          dateAfter: $searchDateAfter,
          language: $searchLanguage,
          region: $searchRegion,
          musicOnly: $searchMusicOnly,
          safeSearch: $searchSafeSearch,
        });
        searchResultsData = tracks.map(t => trackToSearchResult(t, $activeSource));
      } else {
        searchResultsData = await fetchSearchResults(query, $activeSource);
      }
      if (searchResultsData.length === 0) {
        searchError = 'No results found. Try a different search.';
      }
    } catch (err) {
      console.error('Search failed:', err);
      searchError = `Search failed: ${String(err)}`;
    } finally {
      isSearching = false;
    }
  }

  async function loadRecommendations(): Promise<void> {
    if (recommendationsCache) {
      recommendedResults = recommendationsCache;
      return;
    }
    if (!recommendationsPromise) {
      recommendationsPromise = (async () => {
        const [a, b] = await Promise.allSettled([
          fetchSearchResults('trending songs 2026', $activeSource),
          fetchSearchResults('best cover songs', $activeSource),
        ]);
        const lists = [a, b]
          .filter((r): r is PromiseFulfilledResult<SearchResult[]> => r.status === 'fulfilled')
          .map(r => r.value);
        if (lists.length === 0) throw new Error('Recommendations failed');
        const merged: SearchResult[] = [];
        const maxLen = Math.max(0, ...lists.map(list => list.length));
        for (let i = 0; i < maxLen; i++) {
          for (const list of lists) {
            if (i < list.length) merged.push(list[i]);
          }
        }
        const deduped = [...new Map(merged.map(item => [item.id, item] as const)).values()];
        return deduped.slice(0, 12);
      })();
    }
    isLoadingRecommendations = true;
    recommendationsError = '';
    try {
      const results = await recommendationsPromise;
      recommendationsCache = results;
      recommendedResults = results;
    } catch {
      recommendationsError = 'Could not load recommendations. Check your connection and search above.';
      recommendationsPromise = null;
    } finally {
      isLoadingRecommendations = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Enter') handleSearch();
    else if (e.key === 'Escape') clearSearch();
  }

  function clearSearch(): void {
    searchQuery.set('');
    searchResultsData = [];
    searchError = '';
    hasSearched = false;
  }
  function setSource(s: AudioSource): void {
    const changed = s !== $activeSource;
    activeSource.set(s);
    if (changed && hasSearched && $searchQuery.trim()) void handleSearch();
  }
  function setViewMode(m: ViewMode): void { viewMode.set(m); }
  function setSortOption(o: SortOption): void { sortOption.set(o); }
  function setQuality(l: QualityLevel): void { qualityLevel.set(l); localStorage.setItem('searchview_quality', l); }
  function toggleViewMode(): void { viewMode.update(m => m === 'grid' ? 'list' : 'grid'); }

  function isActivePreview(result: SearchResult): boolean {
    return $isPreviewing && $currentTrack?.id === `preview-${result.id}`;
  }

  function cancelScheduledPrefetchTimer(): void {
    if (prefetchHoverTimer !== null) {
      clearTimeout(prefetchHoverTimer);
      prefetchHoverTimer = null;
    }
  }

  function cancelScheduledPrefetch(result: SearchResult): void {
    if (prefetchPendingUrl === result.url) {
      cancelScheduledPrefetchTimer();
      prefetchPendingUrl = null;
    }
    prefetchQueue = prefetchQueue.filter(u => u !== result.url);
  }

  function schedulePrefetch(result: SearchResult): void {
    const url = result.url;
    if (!url) return;
    if (prefetchedUrls.has(url) || prefetchFailedUrls.has(url) || prefetchInflightUrls.has(url)) return;
    if (previewLoadingId === result.id) return;
    if (isActivePreview(result)) return;
    if (prefetchPendingUrl === url) return;
    cancelScheduledPrefetchTimer();
    prefetchPendingUrl = url;
    prefetchHoverTimer = setTimeout(() => {
      prefetchHoverTimer = null;
      const u = prefetchPendingUrl;
      prefetchPendingUrl = null;
      if (u) enqueuePrefetch(u);
    }, PREFETCH_HOVER_INTENT_MS);
  }

  function enqueuePrefetch(url: string): void {
    if (prefetchedUrls.has(url) || prefetchFailedUrls.has(url) || prefetchInflightUrls.has(url)) return;
    if (prefetchQueue.includes(url)) return;
    prefetchQueue.push(url);
    pumpPrefetchQueue();
  }

  function pumpPrefetchQueue(): void {
    while (prefetchActiveCount < PREFETCH_MAX_CONCURRENT && prefetchQueue.length > 0) {
      const url = prefetchQueue.shift()!;
      if (prefetchedUrls.has(url) || prefetchInflightUrls.has(url)) continue;
      prefetchInflightUrls.add(url);
      prefetchActiveCount++;
      void previewTrack(url)
        .then(() => prefetchedUrls.add(url))
        .catch(() => prefetchFailedUrls.add(url))
        .finally(() => {
          prefetchInflightUrls.delete(url);
          prefetchActiveCount--;
          pumpPrefetchQueue();
        });
    }
  }

  function previewButtonLabel(result: SearchResult): string {
    if (previewLoadingId === result.id) return 'Loading…';
    return isActivePreview(result) ? 'Stop preview' : 'Preview 15s';
  }

  function previewAriaLabel(result: SearchResult): string {
    return isActivePreview(result) ? `Stop preview "${result.title}"` : `Preview "${result.title}" (15 seconds)`;
  }

  async function togglePreview(result: SearchResult): Promise<void> {
    if (previewLoadingId === result.id) return;
    cancelScheduledPrefetch(result);
    previewError = '';
    if ($isPreviewing && $currentTrack?.id === `preview-${result.id}`) {
      await stopPreview();
      return;
    }
    previewLoadingId = result.id;
    try {
      await playPreview({ id: result.id, title: result.title, artist: result.artist, artwork: result.thumbnailUrl || undefined, url: result.url });
    } catch (err) {
      previewError = `Preview failed: ${String(err)}`;
    } finally {
      if (previewLoadingId === result.id) previewLoadingId = null;
    }
  }

  function startDownload(result: SearchResult): void {
    const item: DownloadItem = {
      id: `dl-${Date.now()}`, result, status: 'downloading', progress: 0,
      bytesDownloaded: 0, totalBytes: result.fileSize, speedBytes: 0,
      etaSeconds: 0, startTime: Date.now(),
    };
    downloadQueue.update(q => [...q, item]);
    // Kick off the real backend download. Empty path = backend default download dir.
    download(result.url, '', $qualityLevel, result.title, result.artist).catch(err => {
      console.error('Download failed to start:', err);
      downloadQueue.update(q => q.map(i => i.id === item.id ? { ...i, status: 'failed' as DownloadStatus } : i));
    });
  }

  /* ── backend download events ────────────────────────────── */
  interface DownloadEventPayload {
    url: string; progress: number; status: string; speed?: number; eta?: number;
  }

  function updateQueueForUrl(url: string, patch: Partial<DownloadItem>) {
    downloadQueue.update(queue => queue.map(i => i.result.url === url ? { ...i, ...patch } : i));
  }

  // Backend serializes DownloadStatus in lowercase (models.rs); map to the frontend union.
  function mapBackendStatus(status: string): DownloadStatus {
    switch (status) {
      case 'complete': return 'completed';
      case 'failed': return 'failed';
      case 'cancelled': return 'cancelled';
      case 'processing':
      case 'downloading':
      default: return 'downloading';
    }
  }

  const scheduledRemovalIds = new Set<string>();

  // Mark an item done and clear it shortly after so "completed" is visible briefly.
  function markCompleted(url: string): void {
    updateQueueForUrl(url, { status: 'completed', progress: 100, etaSeconds: 0 });
    const item = get(downloadQueue).find(i => i.result.url === url);
    if (item && !scheduledRemovalIds.has(item.id)) {
      scheduledRemovalIds.add(item.id);
      setTimeout(() => downloadQueue.update(q => q.filter(i => i.id !== item.id)), 2500);
    }
  }

  let unlisteners: UnlistenFn[] = [];

  onMount(async () => {
    void loadRecommendations();
    try {
      unlisteners = await Promise.all([
        listen<DownloadEventPayload>('download-progress', (e) => {
          const p = e.payload;
          const mapped = mapBackendStatus(p.status);
          // Backend emits a final 'complete' progress event; don't let it reset to downloading.
          if (mapped === 'completed' || p.progress >= 100) {
            markCompleted(p.url);
            return;
          }
          updateQueueForUrl(p.url, {
            status: mapped,
            progress: p.progress,
            speedBytes: p.speed ?? 0,
            etaSeconds: p.eta ?? 0,
          });
        }),
        listen<DownloadEventPayload>('download-complete', (e) => {
          markCompleted(e.payload.url);
          // The backend has persisted the song — refresh the library so it appears in the Library view.
          refreshLibrary();
        }),
        listen('library-updated', () => refreshLibrary()),
      ]);
    } catch (err) {
      console.error('Failed to subscribe to download events:', err);
    }
  });

  onDestroy(() => {
    cancelScheduledPrefetchTimer();
    prefetchPendingUrl = null;
    prefetchQueue = [];
    unlisteners.forEach(fn => fn());
  });

  function cancelDownload(id: string): void {
    downloadQueue.update(q => q.map(i => i.id === id ? { ...i, status: 'cancelled' as DownloadStatus } : i));
    setTimeout(() => downloadQueue.update(q => q.filter(i => i.status === 'downloading' || i.status === 'queued')), 500);
  }

  function formatTime(s: number): string {
    if (!isFinite(s)) return '0:00';
    const m = Math.floor(Math.abs(s) / 60), sec = Math.floor(Math.abs(s) % 60);
    return `${m}:${sec.toString().padStart(2, '0')}`;
  }

  function formatViews(v: number): string {
    return v >= 1000000 ? `${(v/1000000).toFixed(1)}M` : v >= 1000 ? `${(v/1000).toFixed(1)}K` : `${v}`;
  }

  function getYouTubeIcon(): string {
    return 'M12 4V1l8 3-8 3V4zm0 14v-1c0-1 1-2 1-2h0v-2h-1v-2h1v-2h-1V9h-1v2H9V9H8v2H7V9H6v2h2v2H6v2h1v2h-2v2h4v2h1v-1c0-1 1-2 1-2v-1c0-1 1-2 1-2H6V9c0-1 1-2 1-2v-1C8 6 9 5 10 5c1 0 2 1 2 2v1h2v-1c1 0 2 1 2 2v1c0 1-1 2-1 2h-2v2h2v2h-2v2h2v2h-2v2h2v2zm-1 8h2a4 4 0 1 0 0-8h-2a4 4 0 1 0 0 8z';
  }
</script>

{#if studio}
  <StudioSearchHero
    bind:value={$searchQuery}
    activeSource={$activeSource}
    onSearch={handleSearch}
    onSourceChange={setSource}
    onClear={clearSearch}
  />
{/if}

<!-- Search Bar -->
<div class="search-bar" role="search" aria-label="Search media">
  <div class="search-input-container">
    <div class="search-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="currentColor" width="20" height="20">
        <path d={getYouTubeIcon()}/>
      </svg>
    </div>
    <input type="text" placeholder="Search YouTube, SoundCloud, or local files..." bind:value={$searchQuery} on:keydown={handleKeyDown} class="search-input" aria-label="Search"/>
    {#if $searchQuery}
      <button type="button" class="clear-btn" on:click={clearSearch} aria-label="Clear search">
        <svg viewBox="0 0 24 24" fill="currentColor" width="18" height="18">
          <path d="M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/>
        </svg>
      </button>
    {/if}
    <button type="button" class="search-btn" on:click={handleSearch} aria-label="Search">
      <svg viewBox="0 0 24 24" fill="currentColor" width="20" height="20">
        <path d="M21 21l-4.35-4.35m1.18-5.65A7.5 7.5 0 1 1 10.5 3a7.5 7.5 0 0 1 7.5 7.5z"/>
      </svg>
    </button>
  </div>
</div>

{#if !studio}
  <div class="source-tabs" role="tablist" aria-label="Search sources">
    {#each SOURCES as source}
      <button type="button" class="source-tab" class:active={$activeSource === source.id} class:youtube={source.id === 'youtube'} class:soundcloud={source.id === 'soundcloud'} class:bilibili={source.id === 'bilibili'} class:niconico={source.id === 'niconico'} class:local={source.id === 'local'} class:grid={source.id === 'all'} on:click={() => setSource(source.id)} role="tab" aria-selected={$activeSource === source.id} aria-label={source.label}>
        <span class="tab-label">{source.label}</span>
      </button>
    {/each}
  </div>
{/if}

<div class="results-controls">
  <div class="controls-left">
    <div class="sort-selector">
      <span class="quality-label">Sort:</span>
      <select bind:value={$sortOption} on:change={(e) => setSortOption(/** @type {any} */ (e.target.value))} class="sort-select" aria-label="Sort by">
        {#each SORT_OPTIONS as option}
          <option value={option.id}>{option.label}</option>
        {/each}
      </select>
    </div>
    <div class="quality-selector">
      <span class="quality-label">Quality:</span>
      <select bind:value={$qualityLevel} on:change={(e) => setQuality(/** @type {any} */ (e.target.value))} class="quality-select" aria-label="Audio quality">
        {#each QUALITY_OPTIONS as option}
          <option value={option.id}>{option.label}</option>
        {/each}
      </select>
    </div>
    <div class="quality-selector">
      <span class="quality-label">Length:</span>
      <select bind:value={$durationFilter} class="quality-select" aria-label="Filter by duration">
        <option value="any">Any length</option>
        <option value="short">Under 3 min</option>
        <option value="medium">3–10 min</option>
        <option value="long">Over 10 min</option>
      </select>
    </div>
    <div class="quality-selector">
      <span class="quality-label">Results:</span>
      <select bind:value={$resultCount} class="quality-select" aria-label="Result count">
        <option value={10}>10</option>
        <option value={20}>20</option>
        <option value={30}>30</option>
      </select>
    </div>
  </div>
  <button type="button" class="view-toggle {$viewMode}" on:click={toggleViewMode} aria-label={$viewMode === 'grid' ? 'Switch to list view' : 'Switch to grid view'}>
    {#if $viewMode === 'grid'}<span>Grid</span>{:else}<span>List</span>{/if}
  </button>
</div>

<div class="advanced-toggle-row">
  <button
    type="button"
    class="advanced-toggle"
    on:click={() => showAdvancedQuery.update(v => !v)}
    aria-expanded={$showAdvancedQuery}
  >
    {$showAdvancedQuery ? '▾ Hide advanced search' : '▸ Show advanced search'}
  </button>
</div>

{#if $showAdvancedQuery}
  <div class="advanced-query-row">
    <span class="quality-label">Advanced:</span>
    <input
      type="text"
      bind:value={$advancedQuery}
      on:keydown={handleKeyDown}
      placeholder="ytsearch20:lofi"
      class="advanced-query-input"
      aria-label="Advanced yt-dlp query"
    />
    <span class="advanced-hint">Any yt-dlp search prefix (ytsearch, ytsearchdate, scsearch, bilisearch, nicosearch, nicosearchdate)</span>
  </div>
{/if}

{#if isSearching}
  <div class="search-status" role="status"><span class="search-spinner" aria-hidden="true"></span>Searching…</div>
{:else if searchError}
  <div class="search-status error" role="alert">{searchError}</div>
{/if}

{#if previewError}
  <div class="search-status error" role="alert">{previewError}</div>
{/if}

{#if !hasSearched && !isSearching}
  {#if isLoadingRecommendations && !recommendedResults.length}
    <div class="search-status" role="status"><span class="search-spinner" aria-hidden="true"></span>Loading recommendations…</div>
  {:else if recommendationsError && !recommendedResults.length}
    <div class="empty-state" role="status">
      <div class="empty-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="currentColor" width="26" height="26">
          <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
        </svg>
      </div>
      <p class="empty-title">Recommendations unavailable</p>
      <p class="empty-hint">{recommendationsError}</p>
    </div>
  {:else if recommendedResults.length}
    <div>
      <h2 class="empty-title">Recommended for you</h2>
      <p class="empty-hint">Trending now & popular covers — click a song to preview 15s</p>
    </div>
  {:else}
    <div class="empty-state" role="status">
      <div class="empty-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="currentColor" width="26" height="26">
          <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
        </svg>
      </div>
      <p class="empty-title">Search for music</p>
      <p class="empty-hint">Try a song title, artist or genre, then press Enter.</p>
    </div>
  {/if}
{/if}

{#if hasSearched && visibleResults.length === 0 && !isSearching && !searchError}
  <div class="empty-state" role="status">
    <div class="empty-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="currentColor" width="26" height="26">
        <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
      </svg>
    </div>
    <p class="empty-title">No results match these filters.</p>
    <p class="empty-hint">Try a different length filter or sort option.</p>
  </div>
{/if}

{#if visibleResults.length > 0}
  <div class="results-section" aria-label={hasSearched ? 'Search results' : 'Recommended'}>
    {#if $viewMode === 'grid'}
      <div class="results-grid">
        {#each visibleResults as result}
          <div class="result-card" class:preview-active={isActivePreview(result)} role="article" aria-labelledby={`title-${result.id}`} on:mouseenter={() => schedulePrefetch(result)} on:mouseleave={() => cancelScheduledPrefetch(result)} on:focusin={() => enqueuePrefetch(result.url)}>
            <div class="result-thumbnail">
              <div class="thumbnail-placeholder" aria-hidden="true"><span>♪</span></div>
              {#if result.thumbnailUrl}
                <img class="result-thumb-img" src={result.thumbnailUrl} alt="" loading="lazy" decoding="async" on:error={(e) => e.currentTarget.remove()}/>
              {/if}
              <button type="button" class="preview-btn" on:click={() => togglePreview(result)} disabled={previewLoadingId === result.id} aria-label={previewAriaLabel(result)} aria-pressed={isActivePreview(result)}>
                <span class="preview-overlay" aria-hidden="true">{previewLoadingId === result.id ? '…' : isActivePreview(result) ? '❚❚' : '▶'}</span>
              </button>
              <span class="source-badge">{result.source.toUpperCase()}</span>
              <span class="duration-badge">{formatTime(result.duration)}</span>
            </div>
            <div class="result-info">
              <h3 id={`title-${result.id}`} class="result-title" on:click={() => togglePreview(result)}>{result.title}</h3>
              <p class="result-artist">{result.artist}</p>
              <div class="result-meta">
                <span class="result-views">{formatViews(result.views)} views</span>
              </div>
            </div>
            <div class="result-actions">
              <button type="button" class="action-btn" on:click={() => togglePreview(result)} disabled={previewLoadingId === result.id} aria-label={previewAriaLabel(result)} aria-pressed={isActivePreview(result)}>
                <span>{previewButtonLabel(result)}</span>
              </button>
              <button type="button" class="action-btn download-btn" on:click={() => startDownload(result)} aria-label={`Download "${result.title}"`}>
                <span>Download</span>
              </button>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="results-list">
        {#each visibleResults as result}
          <div class="result-list-item" class:preview-active={isActivePreview(result)} role="article" aria-labelledby={`list-title-${result.id}`} on:mouseenter={() => schedulePrefetch(result)} on:mouseleave={() => cancelScheduledPrefetch(result)} on:focusin={() => enqueuePrefetch(result.url)}>
            <div class="list-thumbnail">
              <div class="thumbnail-placeholder" aria-hidden="true"><span>♪</span></div>
              {#if result.thumbnailUrl}
                <img class="result-thumb-img" src={result.thumbnailUrl} alt="" loading="lazy" decoding="async" on:error={(e) => e.currentTarget.remove()}/>
              {/if}
              <button type="button" class="preview-btn" on:click={() => togglePreview(result)} disabled={previewLoadingId === result.id} aria-label={previewAriaLabel(result)} aria-pressed={isActivePreview(result)}>
                <span class="preview-overlay" aria-hidden="true">{previewLoadingId === result.id ? '…' : isActivePreview(result) ? '❚❚' : '▶'}</span>
              </button>
            </div>
            <div class="result-info">
              <h3 id={`list-title-${result.id}`} class="result-title" on:click={() => togglePreview(result)}>{result.title}</h3>
              <p class="result-artist">{result.artist}</p>
              <span class="result-duration">{formatTime(result.duration)}</span>
            </div>
            <div class="result-actions">
              <button type="button" class="action-btn" on:click={() => togglePreview(result)} disabled={previewLoadingId === result.id} aria-label={previewAriaLabel(result)} aria-pressed={isActivePreview(result)}>{previewButtonLabel(result)}</button>
              <button type="button" class="action-btn download-btn" on:click={() => startDownload(result)}>Download</button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if $downloadQueue.length > 0}
  <div class="download-queue">
    <div class="queue-title">
      <span>Download Queue</span>
      <span class="queue-count">{$downloadQueue.length} items</span>
    </div>
    {#each $downloadQueue as item}
      <div class="queue-item">
        <div class="queue-item-header">
          <span class="queue-item-title">{item.result.title}</span>
          <button type="button" class="queue-cancel" on:click={() => cancelDownload(item.id)}>×</button>
        </div>
        <div class="queue-progress"><div class="queue-progress-bar" style="width: {item.progress}%"></div></div>
        <div class="queue-info"><span>{formatTime(item.etaSeconds)} left</span><span>{item.progress}%</span></div>
      </div>
    {/each}
  </div>
{/if}

<style>
  :global(:root) {
    --search-bg-color: var(--bg-color, #1a1a1a);
    --search-text-color: var(--text-color, #e0e0e0);
    --search-accent-color: var(--accent-color, #4f46e5);
    --search-panel-bg: var(--panel-bg, #2a2a2a);
    --search-border-color: var(--border-color, #404040);
    --search-input-bg: var(--bg-secondary);
    --search-input-border: var(--border-color);
    --search-primary: var(--accent);
    --search-secondary: var(--accent);
    --search-success: var(--success-color, #22c55e);
    --search-danger: var(--danger-color, #ef4444);
    --search-card-bg: var(--panel-bg);
    --search-card-border: var(--border-color);
    --search-hover: var(--accent-faint);
  }

  .search-bar { position: relative; margin-bottom: 1.25rem; }
  .search-input-container { display: flex; align-items: center; gap: 0.5rem; background: var(--search-input-bg); border: 1px solid var(--search-input-border); border-radius: 999px; padding: var(--space-1) var(--space-1) var(--space-1) var(--space-2); transition: border-color 0.2s, box-shadow 0.2s; }
  .search-input-container:focus-within { border-color: var(--search-primary); box-shadow: 0 0 0 3px color-mix(in srgb, var(--search-primary) 25%, transparent); }
  .search-icon { display: flex; flex: none; color: var(--search-secondary); }
  .search-input { flex: 1; min-width: 0; background: transparent; border: none; outline: none; color: var(--search-text-color); font-size: 1rem; }
  .search-input::placeholder { color: var(--search-text-color); opacity: 0.55; }
  .clear-btn, .search-btn { display: flex; align-items: center; justify-content: center; flex: none; border: none; cursor: pointer; border-radius: 999px; transition: background 0.2s, color 0.2s, opacity 0.2s; }
  .clear-btn { background: transparent; color: var(--search-text-color); opacity: 0.7; padding: 0.35rem; }
  .clear-btn:hover { background: var(--search-hover); opacity: 1; }
  .search-btn { background: var(--search-primary); color: var(--accent-contrast); padding: 0.5rem; }
  .search-btn:hover { background: var(--search-secondary); }
  .clear-btn:focus-visible, .search-btn:focus-visible, .source-tab:focus-visible, .view-toggle:focus-visible, .action-btn:focus-visible, .preview-btn:focus-visible, .queue-cancel:focus-visible { outline: 2px solid var(--search-primary); outline-offset: 2px; }
  .source-tabs { display: flex; gap: 0.25rem; margin-bottom: 1rem; background: var(--search-panel-bg); border: 1px solid var(--search-border-color); padding: 0.25rem; border-radius: 999px; }
  .source-tab { flex: 1; display: flex; align-items: center; justify-content: center; gap: 0.5rem; background: transparent; border: none; color: var(--search-text-color); opacity: 0.75; padding: var(--space-1) var(--space-2); border-radius: 999px; cursor: pointer; font-size: 0.875rem; font-weight: 600; transition: background 0.2s, color 0.2s, opacity 0.2s; }
  .source-tab:hover:not(.active) { background: var(--search-hover); opacity: 1; }
  .source-tab.active { background: var(--search-primary); color: var(--accent-contrast); opacity: 1; }
  .source-tab.youtube.active { background: #ff0000; }
  .source-tab.soundcloud.active { background: #ff5500; }
  .source-tab.bilibili.active { background: #00aeec; }
  .source-tab.niconico.active { background: #ff007c; }
  .source-tab.local.active { background: var(--search-success); }
  .source-tab.youtube.active, .source-tab.soundcloud.active, .source-tab.bilibili.active, .source-tab.niconico.active, .source-tab.local.active { color: white; }
  .source-tab.grid.active { background: var(--search-secondary); }
  .tab-label { pointer-events: none; }
  .search-status { display: flex; align-items: center; justify-content: center; gap: 0.6rem; padding: var(--space-2) var(--space-2); margin-bottom: 1rem; border-radius: 0.75rem; background: var(--search-panel-bg); border: 1px solid var(--search-border-color); color: var(--search-text-color); text-align: center; }
  .search-status.error { background: color-mix(in srgb, var(--search-danger) 12%, transparent); border-color: color-mix(in srgb, var(--search-danger) 40%, transparent); color: var(--search-danger); }
  .search-status.success { background: color-mix(in srgb, var(--search-success) 12%, transparent); border-color: color-mix(in srgb, var(--search-success) 40%, transparent); color: var(--search-success); }
  .search-spinner { flex: none; width: 1rem; height: 1rem; border-radius: 50%; border: 2px solid var(--search-border-color); border-top-color: var(--search-primary); animation: search-spin 0.8s linear infinite; }
  @keyframes search-spin { to { transform: rotate(360deg); } }
  .empty-state { display: flex; flex-direction: column; align-items: center; gap: 0.35rem; padding: var(--space-5) var(--space-2); margin-bottom: 1rem; border-radius: 0.9rem; border: 1px dashed var(--search-border-color); background: var(--search-panel-bg); text-align: center; }
  .empty-icon { display: flex; align-items: center; justify-content: center; width: 3.25rem; height: 3.25rem; border-radius: 999px; background: var(--search-input-bg); color: var(--search-secondary); margin-bottom: 0.35rem; }
  .empty-title { margin: 0; font-size: 1rem; font-weight: 700; color: var(--search-text-color); }
  .empty-hint { margin: 0; font-size: 0.85rem; color: var(--search-text-color); opacity: 0.65; }
  .results-controls { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; flex-wrap: wrap; gap: 0.5rem; background: var(--search-panel-bg); border: 1px solid var(--search-border-color); border-radius: 0.9rem; padding: var(--space-1); }
  .controls-left { display: flex; align-items: center; flex-wrap: wrap; gap: 0.5rem; }
  .sort-selector, .quality-selector { display: flex; align-items: center; gap: 0.5rem; }
  .quality-label { font-size: 0.8rem; font-weight: 600; color: var(--search-text-color); opacity: 0.75; }
  .sort-select, .quality-select { background: var(--search-input-bg); border: 1px solid var(--search-input-border); border-radius: 0.55rem; padding: var(--space-1) var(--space-2); color: var(--search-text-color); font-size: 0.875rem; cursor: pointer; }
  .sort-select:focus-visible, .quality-select:focus-visible { outline: none; border-color: var(--search-primary); box-shadow: 0 0 0 3px color-mix(in srgb, var(--search-primary) 25%, transparent); }
  .advanced-toggle-row { display: flex; margin-bottom: 0.5rem; }
  .advanced-toggle { background: transparent; border: none; color: var(--search-primary); cursor: pointer; font-size: 0.8rem; font-weight: 600; padding: 0.25rem 0; opacity: 0.85; }
  .advanced-toggle:hover { opacity: 1; text-decoration: underline; }
  .advanced-query-row { display: flex; align-items: center; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 1rem; background: var(--search-panel-bg); border: 1px solid var(--search-border-color); border-radius: 0.9rem; padding: var(--space-1) var(--space-2); }
  .advanced-query-input { flex: 1; min-width: 180px; background: var(--search-input-bg); border: 1px solid var(--search-input-border); border-radius: 0.55rem; padding: var(--space-1) var(--space-2); color: var(--search-text-color); font-size: 0.875rem; outline: none; }
  .advanced-query-input:focus { border-color: var(--search-primary); }
  .advanced-hint { font-size: 0.75rem; opacity: 0.55; }
  .view-toggle { background: var(--search-input-bg); border: 1px solid var(--search-input-border); color: var(--search-text-color); padding: var(--space-1) var(--space-2); border-radius: 0.55rem; cursor: pointer; font-size: 0.875rem; font-weight: 600; min-width: 5rem; transition: border-color 0.2s, color 0.2s, background 0.2s; }
  .view-toggle:hover { border-color: var(--search-primary); color: var(--search-primary); }
  .results-section { margin-bottom: 0.5rem; }
  .results-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(var(--media-thumb-width) * 2), 1fr)); gap: var(--space-3); }
  .results-list { display: flex; flex-direction: column; gap: var(--space-1); }
  .result-card, .result-list-item { background: var(--search-card-bg); border: 1px solid var(--search-card-border); border-radius: 0.9rem; overflow: hidden; transition: transform 0.2s, box-shadow 0.2s, border-color 0.2s; }
  .result-card { display: flex; flex-direction: column; }
  .result-card:hover { transform: translateY(-3px); border-color: color-mix(in srgb, var(--search-primary) 45%, var(--search-card-border)); box-shadow: 0 14px 28px rgba(0, 0, 0, 0.35); }
  .result-list-item { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-2); }
  .result-list-item:hover { border-color: color-mix(in srgb, var(--search-primary) 45%, var(--search-card-border)); box-shadow: 0 8px 20px rgba(0, 0, 0, 0.25); }
  .result-thumbnail { position: relative; width: 100%; aspect-ratio: 16 / 9; background: var(--search-input-bg); overflow: hidden; flex: none; }
  .list-thumbnail { position: relative; flex: none; width: var(--media-thumb-width); aspect-ratio: 16 / 9; border-radius: 0.55rem; background: var(--search-input-bg); overflow: hidden; }
  .thumbnail-placeholder { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; color: var(--search-secondary); font-size: 1.75rem; background: linear-gradient(135deg, color-mix(in srgb, var(--search-primary) 22%, var(--search-card-bg)), color-mix(in srgb, var(--search-secondary) 18%, var(--search-card-bg))); }
  .result-thumb-img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .preview-btn { position: absolute; inset: 0; background: transparent; border: none; cursor: pointer; display: grid; place-items: center; padding: 0; }
  .preview-overlay { display: flex; align-items: center; justify-content: center; width: 2.75rem; height: 2.75rem; border-radius: 999px; background: rgba(0, 0, 0, 0.55); color: white; font-size: 1rem; line-height: 1; pointer-events: none; transition: background 0.2s; }
  .list-thumbnail .preview-overlay { width: 2rem; height: 2rem; font-size: 0.8rem; }
  .preview-btn:hover .preview-overlay { background: var(--search-primary); color: var(--accent-contrast); }
  .preview-btn:disabled { cursor: default; }
  .result-card.preview-active, .result-list-item.preview-active { border-color: var(--search-primary); }
  .source-badge, .duration-badge { position: absolute; z-index: 1; background: rgba(0, 0, 0, 0.6); color: white; padding: 0.2rem 0.5rem; border-radius: 999px; font-size: 0.65rem; font-weight: 700; line-height: 1.2; }
  .source-badge { top: 0.5rem; left: 0.5rem; letter-spacing: 0.04em; text-transform: uppercase; }
  .duration-badge { bottom: 0.5rem; right: 0.5rem; }
  .result-info { flex: 1; min-width: 0; padding: var(--space-2); display: flex; flex-direction: column; gap: 0.3rem; }
  .result-list-item .result-info { padding: 0.25rem 0; }
  .result-title { margin: 0; font-size: 0.9rem; font-weight: 600; line-height: 1.35; color: var(--search-text-color); display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .result-list-item .result-title { -webkit-line-clamp: 1; }
  .result-artist { margin: 0; font-size: 0.8rem; color: var(--search-text-color); opacity: 0.65; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .result-meta { display: flex; justify-content: space-between; font-size: 0.75rem; color: var(--search-text-color); opacity: 0.55; margin-top: auto; padding-top: 0.25rem; }
  .result-views { font-size: 0.8125rem; }
  .result-duration { align-self: flex-start; background: var(--search-input-bg); border-radius: 999px; padding: 0.15rem 0.5rem; font-size: 0.7rem; font-weight: 600; color: var(--search-text-color); }
  .result-actions { padding: 0 0.85rem 0.85rem; margin-top: auto; }
  .result-list-item .result-actions { padding: 0; margin-top: 0; flex: none; }
  .action-btn { display: flex; align-items: center; justify-content: center; gap: 0.25rem; background: transparent; border: 1px solid var(--search-border-color); border-radius: 0.6rem; padding: 0.25rem 0.5rem; color: var(--search-text-color); cursor: pointer; font-size: 0.75rem; transition: background 0.2s, border-color 0.2s, color 0.2s; }
  .action-btn.download-btn { width: 100%; background: var(--search-primary); border-color: var(--search-primary); color: var(--accent-contrast); padding: var(--space-1) var(--space-2); font-size: 0.85rem; font-weight: 600; }
  .result-list-item .action-btn.download-btn { width: auto; }
  .action-btn.download-btn:hover { background: var(--search-secondary); border-color: var(--search-secondary); }
  .download-queue { position: sticky; bottom: var(--space-2); z-index: 20; margin-top: var(--space-3); margin-bottom: var(--space-2); padding: var(--space-2); background: var(--search-card-bg); border-radius: 0.9rem; border: 1px solid var(--search-card-border); box-shadow: 0 -6px 24px rgba(0, 0, 0, 0.35); max-height: 42vh; overflow-y: auto; }
  .queue-title { display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.35rem; font-size: 0.95rem; font-weight: 700; color: var(--search-text-color); }
  .queue-count { background: var(--search-input-bg); border-radius: 999px; padding: 0.15rem 0.55rem; font-size: 0.75rem; font-weight: 600; color: var(--search-text-color); opacity: 0.8; }
  .queue-item { padding: var(--space-1) 0; border-bottom: 1px solid var(--search-border-color); }
  .queue-item:last-child { border-bottom: none; padding-bottom: 0; }
  .queue-item-header { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; }
  .queue-item-title { flex: 1; min-width: 0; font-size: 0.85rem; font-weight: 600; color: var(--search-text-color); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .queue-progress { width: 100%; height: 6px; background: var(--search-input-bg); border-radius: 999px; margin-top: 0.5rem; overflow: hidden; }
  .queue-progress-bar { height: 100%; background: var(--search-primary); border-radius: 999px; transition: width 0.2s; }
  .queue-info { display: flex; justify-content: space-between; font-size: 0.75rem; color: var(--search-text-color); opacity: 0.65; margin-top: 0.35rem; }
  .queue-cancel { flex: none; display: flex; align-items: center; justify-content: center; width: 1.75rem; height: 1.75rem; background: transparent; border: none; border-radius: 999px; color: var(--search-danger); cursor: pointer; font-size: 1.1rem; line-height: 1; opacity: 0.75; transition: background 0.2s, opacity 0.2s; }
  .queue-cancel:hover { background: var(--search-input-bg); opacity: 1; }
  @media (max-width: 700px) { .results-grid { grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); } }
  @media (max-width: 600px) { .source-tabs { flex-wrap: wrap; border-radius: 1rem; } .source-tab { flex: 1 1 40%; } .results-controls { align-items: stretch; } .controls-left { flex: 1 1 100%; } .sort-selector, .quality-selector { flex: 1; } .sort-select, .quality-select { flex: 1; min-width: 0; } .view-toggle { flex: 1; } }
  @media (max-width: 480px) { .results-grid { grid-template-columns: 1fr; } .list-thumbnail { width: 84px; } .result-list-item .action-btn.download-btn { padding: 0.5rem 0.7rem; font-size: 0.8rem; } }
</style>