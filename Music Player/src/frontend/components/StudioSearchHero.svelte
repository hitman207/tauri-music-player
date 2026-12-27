<script lang="ts">
  import { onMount } from 'svelte';
  import { currentTrack, isPlaying, duration, activeTab } from '../stores/playerStore';
  import {
    library,
    playlists,
    queue,
    playShuffled,
    refreshLibrary,
    setActiveSection,
    selectPlaylist
  } from '../stores/libraryStore';

  type SourceId = 'youtube' | 'soundcloud' | 'bilibili' | 'niconico' | 'local' | 'all';

  const SOURCE_CHIPS: { id: SourceId; label: string; dot: string }[] = [
    { id: 'youtube', label: 'YouTube', dot: 'studio-chip-dot--terracotta' },
    { id: 'soundcloud', label: 'SoundCloud', dot: 'studio-chip-dot--gold' },
    { id: 'bilibili', label: 'Bilibili', dot: 'studio-chip-dot--blue' },
    { id: 'niconico', label: 'Niconico', dot: 'studio-chip-dot--terracotta' },
    { id: 'local', label: 'Local Files', dot: 'studio-chip-dot--sage' },
    { id: 'all', label: 'All Sources', dot: 'studio-chip-dot--muted' }
  ];

  const waveBars = [10, 18, 26, 14, 34, 22, 42, 38, 16, 40, 24, 46, 28, 18, 32, 12, 22, 16, 10, 6];

  export let value = '';
  export let activeSource: SourceId = 'youtube';
  export let onSearch: () => void = () => {};
  export let onClear: () => void = () => {};
  export let onSourceChange: (source: SourceId) => void = () => {};

  let failedArtwork: string | null = null;

  $: hasTrack = $currentTrack !== null;
  $: artworkUrl = $currentTrack?.artwork ?? '';
  $: showArt = artworkUrl !== '' && failedArtwork !== artworkUrl;
  $: sourceLabel = $currentTrack ? (/^https?:/i.test($currentTrack.source) ? 'Stream' : 'Local file') : '';
  $: rawDuration = $currentTrack ? ($currentTrack.duration > 0 ? $currentTrack.duration : $duration) : 0;
  $: durationLabel = rawDuration > 0 ? formatDuration(rawDuration) : '';
  $: badgeText = hasTrack
    ? [durationLabel, sourceLabel].filter(Boolean).join(' · ') || 'Now playing'
    : 'Search across every source';
  $: metaText =
    $library.length === 0
      ? 'Your library is empty — search above to start collecting.'
      : `${$library.length.toLocaleString()} ${$library.length === 1 ? 'track' : 'tracks'} in your library — search above or browse the cards below.`;

  function formatDuration(seconds: number): string {
    const total = Math.max(0, Math.floor(seconds));
    const mins = Math.floor(total / 60);
    const secs = total % 60;
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  }

  function handleArtError() {
    failedArtwork = artworkUrl;
  }

  function openPlaylists() {
    selectPlaylist(null);
    setActiveSection('playlists');
    activeTab.set('library');
  }

  function shuffleFromQueue() {
    const source = $queue.length > 0 ? $queue : $library;
    if (source.length > 0) playShuffled(source);
  }

  onMount(() => {
    void refreshLibrary();
  });
</script>

<div class="studio-player-view">
  <section class="studio-hero" aria-labelledby="studio-hero-title">
    <div class="studio-hero-copy">
      <p class="studio-eyebrow">
        <span class="studio-eyebrow-dot" class:is-live={hasTrack && $isPlaying} aria-hidden="true"></span>
        Search Your Sound
      </p>

      <h1 id="studio-hero-title" class="studio-hero-title">Every source. <em>One search.</em></h1>
      <p class="studio-hero-sub">
        Search YouTube, SoundCloud, Bilibili, Niconico, and your local files — then keep what you find.
      </p>

      <form class="studio-hero-search" role="search" aria-label="Search media" on:submit|preventDefault={onSearch}>
        <div class="studio-search-field">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
            <circle cx="11" cy="11" r="6.5" />
            <path d="m16 16 4.5 4.5" />
          </svg>
          <input
            type="text"
            bind:value
            placeholder="Search songs, artists, or genres..."
            aria-label="Search media"
            autocomplete="off"
            spellcheck="false"
            on:keydown={(e) => { if (e.key === 'Escape') onClear(); }}
          />
          {#if value}
            <button type="button" class="studio-search-clear" on:click={onClear} aria-label="Clear search">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true">
                <path d="M6 6l12 12M18 6 6 18" />
              </svg>
            </button>
          {/if}
          <button type="submit" class="studio-search-submit">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true">
              <circle cx="11" cy="11" r="6.5" />
              <path d="m16 16 4.5 4.5" />
            </svg>
            Search
          </button>
        </div>
      </form>

      <div class="studio-chips" role="group" aria-label="Search sources">
        {#each SOURCE_CHIPS as source (source.id)}
          <button
            type="button"
            class="studio-chip"
            class:is-on={activeSource === source.id}
            aria-pressed={activeSource === source.id}
            on:click={() => onSourceChange(source.id)}
          >
            <span class="studio-chip-dot {source.dot}" aria-hidden="true"></span>
            {source.label}
          </button>
        {/each}
      </div>

      <p class="studio-hero-meta">{metaText}</p>
    </div>

    <div class="studio-hero-visual" class:studio-hero-visual--art={showArt}>
      {#if showArt}
        <img
          class="studio-hero-art"
          src={artworkUrl}
          alt="Artwork for {$currentTrack?.title || 'current track'}"
          on:error={handleArtError}
        />
      {:else}
        <div class="studio-disc-scene" aria-hidden="true">
          <span class="studio-ring studio-ring--1"></span>
          <span class="studio-ring studio-ring--2"></span>
          <span class="studio-ring studio-ring--3"></span>
          <div class="studio-vinyl" class:is-spinning={hasTrack && $isPlaying}>
            <span class="studio-vinyl-label"></span>
            <span class="studio-vinyl-hole"></span>
          </div>
          <svg class="studio-wave" viewBox="0 0 220 48" fill="currentColor" aria-hidden="true">
            {#each waveBars as h, i}
              <rect x={i * 11} y={(48 - h) / 2} width="4" height={h} rx="2" />
            {/each}
          </svg>
        </div>
      {/if}
      <div class="studio-hero-badge">
        <span class="studio-hero-badge-dot" aria-hidden="true"></span>
        {badgeText}
      </div>
    </div>
  </section>

  <section class="studio-cards" aria-label="Collection at a glance">
    <article class="studio-card">
      <div class="studio-card-head">
        <span class="studio-card-dot studio-card-dot--gold" aria-hidden="true"></span>
        <p class="studio-card-label">Library</p>
      </div>
      <p class="studio-card-value">{$library.length.toLocaleString()}</p>
      <p class="studio-card-caption">
        {$library.length === 0
          ? 'Your collection is empty'
          : $library.length === 1
            ? 'Track saved in your library'
            : 'Tracks saved in your library'}
      </p>
      <button type="button" class="studio-card-link" on:click={() => activeTab.set('library')}>
        Open library <span aria-hidden="true">→</span>
      </button>
    </article>

    <article class="studio-card">
      <div class="studio-card-head">
        <span class="studio-card-dot studio-card-dot--sage" aria-hidden="true"></span>
        <p class="studio-card-label">Playlists</p>
      </div>
      <p class="studio-card-value">{$playlists.length.toLocaleString()}</p>
      <p class="studio-card-caption">
        {$playlists.length === 0
          ? 'No playlists yet'
          : $playlists.length === 1
            ? 'Curated playlist'
            : 'Curated playlists'}
      </p>
      <button type="button" class="studio-card-link" on:click={openPlaylists}>
        View playlists <span aria-hidden="true">→</span>
      </button>
    </article>

    <article class="studio-card">
      <div class="studio-card-head">
        <span class="studio-card-dot studio-card-dot--terracotta" aria-hidden="true"></span>
        <p class="studio-card-label">Up Next</p>
      </div>
      <p class="studio-card-value">{$queue.length.toLocaleString()}</p>
      <p class="studio-card-caption">
        {$queue.length === 0
          ? 'Queue is empty'
          : $queue.length === 1
            ? 'Track in the queue'
            : 'Tracks in the queue'}
      </p>
      <button
        type="button"
        class="studio-card-link"
        on:click={shuffleFromQueue}
        disabled={$queue.length === 0 && $library.length === 0}
      >
        {$queue.length > 0 ? 'Shuffle queue' : 'Shuffle library'} <span aria-hidden="true">→</span>
      </button>
    </article>
  </section>
</div>

<style>
  /* Keep the italic half of the headline on one line so it never orphans a word. */
  .studio-hero-title em {
    white-space: nowrap;
  }

  .studio-hero-search {
    margin-top: 0.1rem;
  }

  .studio-search-field {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.38rem 0.4rem 0.38rem 1.05rem;
    border-radius: 999px;
    border: 1px solid var(--studio-border-strong);
    background: color-mix(in srgb, var(--studio-surface) 78%, var(--studio-bg) 22%);
    box-shadow: inset 0 1px 0 color-mix(in srgb, var(--studio-text) 4%, transparent);
    transition: border-color 0.2s var(--studio-ease), box-shadow 0.2s var(--studio-ease);
  }

  .studio-search-field:focus-within {
    border-color: var(--studio-gold);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--studio-gold) 18%, transparent);
  }

  .studio-search-field > svg {
    width: 18px;
    height: 18px;
    flex: none;
    color: var(--studio-gold);
  }

  .studio-search-field input {
    flex: 1;
    min-width: 0;
    padding: 0.5rem 0;
    border: none;
    outline: none;
    background: transparent;
    color: var(--studio-text);
    font-family: var(--studio-sans);
    font-size: 0.95rem;
  }

  .studio-search-field input::placeholder {
    color: var(--studio-muted);
    opacity: 0.85;
  }

  .studio-search-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    flex: none;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--studio-muted);
    cursor: pointer;
    transition: background 0.2s var(--studio-ease), color 0.2s var(--studio-ease);
  }

  .studio-search-clear svg {
    width: 15px;
    height: 15px;
  }

  .studio-search-clear:hover {
    background: color-mix(in srgb, var(--studio-gold) 12%, transparent);
    color: var(--studio-text);
  }

  .studio-search-submit {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    flex: none;
    padding: 0.72rem 1.2rem;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--studio-text) 22%, transparent);
    background: linear-gradient(180deg, var(--studio-gold-hover) 0%, var(--studio-gold) 55%, var(--studio-gold-deep) 100%);
    color: var(--accent-contrast, #191307);
    font-family: var(--studio-sans);
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.14em;
    line-height: 1;
    text-transform: uppercase;
    white-space: nowrap;
    cursor: pointer;
    box-shadow: var(--studio-shadow-gold), inset 0 1px 0 color-mix(in srgb, var(--studio-text) 35%, transparent);
    transition: transform 0.2s var(--studio-ease), box-shadow 0.2s var(--studio-ease);
  }

  .studio-search-submit svg {
    width: 14px;
    height: 14px;
  }

  .studio-search-submit:hover {
    transform: translateY(-1px);
    box-shadow: 0 12px 28px color-mix(in srgb, var(--studio-gold) 32%, transparent), inset 0 1px 0 color-mix(in srgb, var(--studio-text) 40%, transparent);
  }

  .studio-search-submit:active {
    transform: translateY(0);
  }

  .studio-search-clear:focus-visible,
  .studio-search-submit:focus-visible {
    outline: 2px solid var(--studio-gold);
    outline-offset: 2px;
  }

  @media (max-width: 480px) {
    .studio-search-field {
      flex-wrap: wrap;
      border-radius: 20px;
      padding: 0.5rem 0.6rem 0.6rem 0.9rem;
    }

    .studio-search-field input {
      flex-basis: 60%;
    }

    .studio-search-submit {
      width: 100%;
      justify-content: center;
      margin-top: 0.25rem;
    }
  }
</style>
