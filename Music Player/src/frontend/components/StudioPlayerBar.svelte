<script lang="ts">
  import { onDestroy } from 'svelte';
  import {
    currentTrack,
    isPlaying,
    shuffle,
    repeat,
    progress,
    formattedCurrentTime,
    formattedDuration,
    volume,
    currentTime,
    duration,
    isSeeking,
    playPause,
    previousTrack,
    nextTrack,
    toggleShuffle,
    cycleRepeat,
    seek,
    skipForward,
    skipBackward,
    setVolume,
    toggleMute
  } from '../stores/playerStore';

  let seekEl: HTMLDivElement;
  let volumeEl: HTMLDivElement;
  let dragTarget: HTMLElement | null = null;
  let failedArtwork: string | null = null;

  $: artworkUrl = $currentTrack?.artwork ?? '';
  $: showArtwork = artworkUrl !== '' && failedArtwork !== artworkUrl;
  $: repeatAria =
    $repeat === 'off' ? 'Enable repeat all' : $repeat === 'all' ? 'Switch to repeat one' : 'Disable repeat';
  $: repeatTitle = `Repeat: ${$repeat === 'off' ? 'Off' : $repeat === 'all' ? 'All' : 'One'} (R)`;

  function handleArtError() {
    failedArtwork = artworkUrl;
  }

  function percentAt(el: HTMLElement, clientX: number): number {
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100));
  }

  function previewSeek(clientX: number) {
    if ($duration > 0) currentTime.set((percentAt(seekEl, clientX) / 100) * $duration);
  }

  // Pointer capture keeps drags local to the element (no window listeners to leak).
  function handleSeekDown(e: PointerEvent) {
    if ($duration <= 0 || e.button !== 0) return;
    e.preventDefault();
    seekEl.setPointerCapture(e.pointerId);
    dragTarget = seekEl;
    isSeeking.set(true);
    previewSeek(e.clientX);
  }

  function handleSeekMove(e: PointerEvent) {
    if (dragTarget !== seekEl) return;
    previewSeek(e.clientX);
  }

  function handleSeekUp(e: PointerEvent) {
    if (dragTarget !== seekEl) return;
    dragTarget = null;
    void seek(percentAt(seekEl, e.clientX)).finally(() => isSeeking.set(false));
  }

  function handleSeekCancel() {
    if (dragTarget !== seekEl) return;
    dragTarget = null;
    isSeeking.set(false);
  }

  function handleSeekKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      e.stopPropagation();
      void skipForward();
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      void skipBackward();
    } else if (e.key === 'Home') {
      e.preventDefault();
      e.stopPropagation();
      void seek(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      e.stopPropagation();
      void seek(100);
    }
  }

  function applyVolume(clientX: number) {
    setVolume(Math.round(percentAt(volumeEl, clientX)));
  }

  function handleVolumeDown(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    volumeEl.setPointerCapture(e.pointerId);
    dragTarget = volumeEl;
    applyVolume(e.clientX);
  }

  function handleVolumeMove(e: PointerEvent) {
    if (dragTarget !== volumeEl) return;
    applyVolume(e.clientX);
  }

  function handleVolumeUp(e: PointerEvent) {
    if (dragTarget !== volumeEl) return;
    dragTarget = null;
    applyVolume(e.clientX);
  }

  function handleVolumeCancel() {
    if (dragTarget !== volumeEl) return;
    dragTarget = null;
  }

  function handleVolumeKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      setVolume($volume + 5);
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') {
      e.preventDefault();
      e.stopPropagation();
      setVolume($volume - 5);
    } else if (e.key === 'Home') {
      e.preventDefault();
      e.stopPropagation();
      setVolume(100);
    } else if (e.key === 'End') {
      e.preventDefault();
      e.stopPropagation();
      setVolume(0);
    }
  }

  onDestroy(() => {
    dragTarget = null;
    if ($isSeeking) isSeeking.set(false);
  });
</script>

<footer class="studio-player-bar" aria-label="Now playing bar">
  <!-- Track -->
  <div class="studio-bar-track">
    <div class="studio-bar-art">
      {#if showArtwork}
        <img src={artworkUrl} alt="" on:error={handleArtError} />
      {:else}
        <svg viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="12" cy="12" r="8.5" stroke="currentColor" stroke-width="1.4" opacity="0.5" />
          <circle cx="12" cy="12" r="4.6" stroke="currentColor" stroke-width="1.4" opacity="0.9" />
          <circle cx="12" cy="12" r="1.7" fill="currentColor" />
        </svg>
      {/if}
    </div>
    <div class="studio-bar-info">
      <p class="studio-bar-title" class:is-empty={!$currentTrack} title={$currentTrack?.title || 'Nothing playing'}>
        {$currentTrack?.title || 'Nothing playing'}
      </p>
      <p class="studio-bar-artist" title={$currentTrack?.artist || ''}>
        {$currentTrack?.artist || 'Pick a track to begin'}
      </p>
    </div>
  </div>

  <!-- Transport + progress -->
  <div class="studio-bar-center">
    <div class="studio-bar-controls" role="group" aria-label="Playback controls">
      <button
        type="button"
        class="studio-bar-btn"
        class:is-active={$shuffle}
        on:click={toggleShuffle}
        aria-label="Shuffle"
        aria-pressed={$shuffle}
        title="Shuffle (S)"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M16 3h5v5" />
          <path d="M4 20 21 3" />
          <path d="M21 16v5h-5" />
          <path d="m15 15 6 6" />
          <path d="m4 4 5 5" />
        </svg>
      </button>

      <button
        type="button"
        class="studio-bar-btn"
        on:click={previousTrack}
        aria-label="Previous track"
        title="Previous track"
      >
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M20 5v14l-11-7z" />
          <rect x="5" y="5" width="2.2" height="14" rx="0.8" />
        </svg>
      </button>

      <button
        type="button"
        class="studio-bar-play"
        on:click={() => void playPause()}
        aria-label={$isPlaying ? 'Pause' : 'Play'}
        aria-pressed={$isPlaying}
        title={$isPlaying ? 'Pause' : 'Play'}
      >
        {#if $isPlaying}
          <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <rect x="6" y="5" width="4" height="14" rx="1" />
            <rect x="14" y="5" width="4" height="14" rx="1" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M8 5.4v13.2a1 1 0 0 0 1.52.85l10.4-6.6a1 1 0 0 0 0-1.7L9.52 4.55A1 1 0 0 0 8 5.4z" />
          </svg>
        {/if}
      </button>

      <button
        type="button"
        class="studio-bar-btn"
        on:click={nextTrack}
        aria-label="Next track"
        title="Next track"
      >
        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M4 5v14l11-7z" />
          <rect x="16.8" y="5" width="2.2" height="14" rx="0.8" />
        </svg>
      </button>

      <button
        type="button"
        class="studio-bar-btn"
        class:is-active={$repeat !== 'off'}
        on:click={cycleRepeat}
        aria-label={repeatAria}
        aria-pressed={$repeat !== 'off'}
        title={repeatTitle}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="m17 2 4 4-4 4" />
          <path d="M3 11V9a4 4 0 0 1 4-4h14" />
          <path d="m7 22-4-4 4-4" />
          <path d="M21 13v2a4 4 0 0 1-4 4H3" />
        </svg>
        {#if $repeat === 'one'}
          <span class="studio-bar-badge" aria-hidden="true">1</span>
        {/if}
      </button>
    </div>

    <div class="studio-bar-progress">
      <span class="studio-bar-time">{$formattedCurrentTime}</span>
      <div
        class="studio-bar-seek"
        class:is-seeking={$isSeeking}
        role="slider"
        tabindex="0"
        aria-label="Seek"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={Math.round($progress)}
        aria-valuetext="{$formattedCurrentTime} of {$formattedDuration}"
        bind:this={seekEl}
        on:pointerdown={handleSeekDown}
        on:pointermove={handleSeekMove}
        on:pointerup={handleSeekUp}
        on:pointercancel={handleSeekCancel}
        on:keydown={handleSeekKeydown}
      >
        <div class="studio-bar-seek-track">
          <div class="studio-bar-seek-fill" style="width: {$progress}%">
            <span class="studio-bar-seek-thumb" aria-hidden="true"></span>
          </div>
        </div>
      </div>
      <span class="studio-bar-time studio-bar-time--total">{$formattedDuration}</span>
    </div>
  </div>

  <!-- Volume -->
  <div class="studio-bar-right">
    <button
      type="button"
      class="studio-bar-btn"
      class:is-active={$volume === 0}
      on:click={toggleMute}
      aria-label={$volume === 0 ? 'Unmute' : 'Mute'}
      aria-pressed={$volume === 0}
      title={`Volume: {$volume}% (M)`}
    >
      {#if $volume === 0}
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M11 5 6 9H2v6h4l5 4V5z" fill="currentColor" stroke="none" />
          <path d="m16 9 6 6" />
          <path d="m22 9-6 6" />
        </svg>
      {:else if $volume < 50}
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M11 5 6 9H2v6h4l5 4V5z" fill="currentColor" stroke="none" />
          <path d="M15.5 9.5a3.5 3.5 0 0 1 0 5" />
        </svg>
      {:else}
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M11 5 6 9H2v6h4l5 4V5z" fill="currentColor" stroke="none" />
          <path d="M15.5 9.5a3.5 3.5 0 0 1 0 5" />
          <path d="M18.5 6.5a8 8 0 0 1 0 11" />
        </svg>
      {/if}
    </button>

    <div
      class="studio-bar-volume"
      role="slider"
      tabindex="0"
      aria-label="Volume"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={$volume}
      aria-valuetext="{$volume}%"
      bind:this={volumeEl}
      on:pointerdown={handleVolumeDown}
      on:pointermove={handleVolumeMove}
      on:pointerup={handleVolumeUp}
      on:pointercancel={handleVolumeCancel}
      on:keydown={handleVolumeKeydown}
    >
      <div class="studio-bar-volume-track">
        <div class="studio-bar-volume-fill" style="width: {$volume}%"></div>
      </div>
    </div>
  </div>
</footer>
