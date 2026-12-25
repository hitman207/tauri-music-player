<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import {
    currentTheme,
    isPlaying,
    volume,
    currentTime,
    duration,
    progress,
    formattedCurrentTime,
    formattedDuration,
    shuffle,
    repeat,
    playPause,
    seek,
    skipForward,
    skipBackward,
    setVolume,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
    previousTrack,
    nextTrack,
    lastPlaybackError,
    isSeeking,
    type Theme
  } from '../stores/playerStore';

  let volumeBeforeMute = 80;
  let rafId: number;

  // Keyboard shortcuts
  function handleKeyDown(e: KeyboardEvent) {
    // Don't trigger shortcuts when typing in inputs
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) {
      return;
    }

    switch (e.code) {
      case 'Space': {
        const t = e.target as HTMLElement | null;
        if (e.repeat) return;
        if (t && (t.tagName === 'BUTTON' || t.tagName === 'A' || t.tagName === 'SELECT' || t.closest?.('button'))) return;
        e.preventDefault();
        playPause();
        break;
      }
      case 'ArrowRight':
        if (e.shiftKey) {
          // App.svelte has no Shift guard, so stop its plain-arrow handler too.
          e.preventDefault();
          e.stopImmediatePropagation();
          nextTrack();
        }
        break;
      case 'ArrowLeft':
        if (e.shiftKey) {
          e.preventDefault();
          e.stopImmediatePropagation();
          previousTrack();
        }
        break;
      // Plain arrows / volume / M / S / R are handled globally in App.svelte.
      // Handling them here too double-fired (e.g. ±30s jumps, double toggles).
    }
  }

  onMount(() => {
    window.addEventListener('keydown', handleKeyDown);
  });

  onDestroy(() => {
    window.removeEventListener('keydown', handleKeyDown);
  });

  // Handle progress bar click/drag
  function removeProgressListeners() {
    window.removeEventListener('mousemove', handleProgressMouseMove);
    window.removeEventListener('mouseup', handleProgressMouseUp);
    window.removeEventListener('touchmove', handleProgressTouchMove);
    window.removeEventListener('touchend', handleProgressTouchEnd);
    window.removeEventListener('touchcancel', handleProgressCancel);
    window.removeEventListener('blur', handleProgressCancel);
  }

  function cleanupProgressDrag() {
    removeProgressListeners();
    isSeeking.set(false);
  }

  function handleProgressCancel() {
    cleanupProgressDrag();
  }

  function handleProgressMouseDown(e: MouseEvent) {
    isSeeking.set(true);
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const percent = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
    if ($duration > 0) {
      currentTime.set((percent / 100) * $duration);
    }
    window.addEventListener('mousemove', handleProgressMouseMove);
    window.addEventListener('mouseup', handleProgressMouseUp);
    window.addEventListener('touchcancel', handleProgressCancel);
    window.addEventListener('blur', handleProgressCancel);
  }

  function handleProgressMouseMove(e: MouseEvent) {
    if ((e as MouseEvent).buttons !== 1) { cleanupProgressDrag(); return; }
    if (!$isSeeking) return;
    const progressBar = document.querySelector('.progress-bar') as HTMLElement;
    if (progressBar) {
      const rect = progressBar.getBoundingClientRect();
      const percent = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
      const d = $duration;
      if (d > 0) {
        currentTime.set((percent / 100) * d);
      }
    }
  }

  async function handleProgressMouseUp(e: MouseEvent) {
    const progressBar = document.querySelector('.progress-bar') as HTMLElement;
    let percent: number | null = null;
    if (progressBar) {
      const rect = progressBar.getBoundingClientRect();
      percent = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
    }
    removeProgressListeners();
    try {
      if (percent !== null) {
        await seek(percent);
      }
    } finally {
      isSeeking.set(false);
    }
  }

  // Touch support for mobile
  function handleProgressTouchStart(e: TouchEvent) {
    e.preventDefault();
    isSeeking.set(true);
    const touch = e.touches[0];
    const progressBar = e.currentTarget as HTMLElement;
    const rect = progressBar.getBoundingClientRect();
    const percent = Math.max(0, Math.min(100, ((touch.clientX - rect.left) / rect.width) * 100));
    if ($duration > 0) {
      currentTime.set((percent / 100) * $duration);
    }
    window.addEventListener('touchmove', handleProgressTouchMove, { passive: false });
    window.addEventListener('touchend', handleProgressTouchEnd);
    window.addEventListener('touchcancel', handleProgressCancel);
    window.addEventListener('blur', handleProgressCancel);
  }

  function handleProgressTouchMove(e: TouchEvent) {
    if (!$isSeeking) return;
    e.preventDefault();
    const touch = e.touches[0];
    const progressBar = document.querySelector('.progress-bar') as HTMLElement;
    if (progressBar) {
      const rect = progressBar.getBoundingClientRect();
      const percent = Math.max(0, Math.min(100, ((touch.clientX - rect.left) / rect.width) * 100));
      const d = $duration;
      if (d > 0) {
        currentTime.set((percent / 100) * d);
      }
    }
  }

  async function handleProgressTouchEnd(e: TouchEvent) {
    const touch = e.changedTouches[0];
    const progressBar = document.querySelector('.progress-bar') as HTMLElement;
    let percent: number | null = null;
    if (progressBar && touch) {
      const rect = progressBar.getBoundingClientRect();
      percent = Math.max(0, Math.min(100, ((touch.clientX - rect.left) / rect.width) * 100));
    }
    removeProgressListeners();
    try {
      if (percent !== null) {
        await seek(percent);
      }
    } finally {
      isSeeking.set(false);
    }
  }

  // Volume slider handlers
  function handleVolumeClick(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const percent = ((e.clientX - rect.left) / rect.width) * 100;
    setVolume(percent);
  }

  function handleVolumeMouseDown(e: MouseEvent) {
    handleVolumeClick(e);
    window.addEventListener('mousemove', handleVolumeMouseMove);
    window.addEventListener('mouseup', handleVolumeMouseUp);
  }

  function handleVolumeMouseMove(e: MouseEvent) {
    const volumeBar = /** @type {HTMLElement} */ (document.querySelector('.volume-bar'));
    if (volumeBar) {
      const rect = volumeBar.getBoundingClientRect();
      const percent = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
      setVolume(percent);
    }
  }

  function handleVolumeMouseUp() {
    window.removeEventListener('mousemove', handleVolumeMouseMove);
    window.removeEventListener('mouseup', handleVolumeMouseUp);
  }

  // Volume touch support
  function handleVolumeTouchStart(e: TouchEvent) {
    const touch = e.touches[0];
    const volumeBar = e.currentTarget as HTMLElement;
    const rect = volumeBar.getBoundingClientRect();
    const percent = ((touch.clientX - rect.left) / rect.width) * 100;
    setVolume(percent);
    window.addEventListener('touchmove', handleVolumeTouchMove, { passive: false });
    window.addEventListener('touchend', handleVolumeTouchEnd);
  }

  function handleVolumeTouchMove(e: TouchEvent) {
    e.preventDefault();
    const touch = e.touches[0];
    const volumeBar = /** @type {HTMLElement} */ (document.querySelector('.volume-bar'));
    if (volumeBar) {
      const rect = volumeBar.getBoundingClientRect();
      const percent = Math.max(0, Math.min(100, ((touch.clientX - rect.left) / rect.width) * 100));
      setVolume(percent);
    }
  }

  function handleVolumeTouchEnd() {
    window.removeEventListener('touchmove', handleVolumeTouchMove);
    window.removeEventListener('touchend', handleVolumeTouchEnd);
  }
</script>

<div class="player-controls" role="region" aria-label="Music player controls">
  <!-- Progress Bar Section -->
  <div class="progress-section" aria-label="Playback progress">
    <div
      class="progress-bar"
      class:seeking={$isSeeking}
      role="slider"
      aria-label="Seek"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={$progress}
      aria-valuetext="{$formattedCurrentTime} of {$formattedDuration}"
      tabindex="0"
      on:mousedown={handleProgressMouseDown}
      on:touchstart={handleProgressTouchStart}
      on:keydown={(e) => {
        if (e.key === 'ArrowRight') {
          e.preventDefault(); e.stopPropagation();
          skipForward();
        } else if (e.key === 'ArrowLeft') {
          e.preventDefault(); e.stopPropagation();
          skipBackward();
        }
      }}
    >
      <div
        class="progress-fill"
        style="width: {$progress}%"
        aria-hidden="true"
      >
        <div class="progress-handle" aria-hidden="true"></div>
      </div>
      <div class="progress-buffer" aria-hidden="true"></div>
    </div>
    <div class="time-display" aria-live="polite" aria-atomic="true">
      <span class="current-time">{$formattedCurrentTime}</span>
      <span class="time-separator" aria-hidden="true">/</span>
      <span class="total-time">{$formattedDuration}</span>
    </div>
  </div>

  <!-- Main Controls Row -->
  <div class="main-controls" role="group" aria-label="Playback controls">
    <!-- Shuffle -->
    <button
      class="control-btn shuffle-btn"
      class:active={$shuffle}
      on:click={toggleShuffle}
      aria-label="Toggle shuffle"
      aria-pressed={$shuffle}
      title="Shuffle (S)"
    >
      <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M19 3l-5 5" />
        <path d="M21 3l-5 5" />
        <path d="M4 9l5 5" />
        <path d="M6 9l5 5" />
        <path d="M19 21l-5-5" />
        <path d="M21 21l-5-5" />
        <path d="M4 15l5-5" />
        <path d="M6 15l5-5" />
      </svg>
    </button>

    <!-- Skip Backward 15s -->
    <button
      class="control-btn skip-btn"
      on:click={skipBackward}
      aria-label="Skip backward 15 seconds"
      title="Skip back 15s (←)"
    >
      <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <polygon points="19 20 9 12 19 4 19 20" />
        <line x1="5" y1="19" x2="5" y2="5" />
      </svg>
      <span class="skip-label">15s</span>
    </button>

    <!-- Previous Track -->
    <button
      class="control-btn prev-btn"
      on:click={previousTrack}
      aria-label="Previous track"
      title="Previous track (Shift+←)"
    >
      <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
        <path d="M6 6h2v12H6zm3.5-6l8.5 6-8.5 6z" />
      </svg>
    </button>

    <!-- Play/Pause - Large Central Button -->
    <button
      class="control-btn play-pause-btn"
      class:playing={$isPlaying}
      on:click={playPause}
      aria-label={$isPlaying ? 'Pause' : 'Play'}
      aria-pressed={$isPlaying}
      title={$isPlaying ? 'Pause (Space)' : 'Play (Space)'}
    >
      {#if $isPlaying}
        <svg class="icon pause-icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
        </svg>
      {:else}
        <svg class="icon play-icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M8 5v14l11-7z" />
        </svg>
      {/if}
      <div class="button-glow" aria-hidden="true"></div>
    </button>

    <!-- Next Track -->
    <button
      class="control-btn next-btn"
      on:click={nextTrack}
      aria-label="Next track"
      title="Next track (Shift+→)"
    >
      <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
        <path d="M6 18l8.5-6L6 6z" />
        <path d="M16 6h2v12h-2z" />
      </svg>
    </button>

    <!-- Skip Forward 15s -->
    <button
      class="control-btn skip-btn"
      on:click={skipForward}
      aria-label="Skip forward 15 seconds"
      title="Skip forward 15s (→)"
    >
      <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <polygon points="5 4 15 12 5 20 5 4" />
        <line x1="19" y1="5" x2="19" y2="19" />
      </svg>
      <span class="skip-label">15s</span>
    </button>

    <!-- Repeat -->
    <button
      class="control-btn repeat-btn"
      class:active={$repeat !== 'off'}
      class:repeat-one={$repeat === 'one'}
      on:click={cycleRepeat}
      aria-label={$repeat === 'off' ? 'Enable repeat' : $repeat === 'all' ? 'Repeat one' : 'Disable repeat'}
      aria-pressed={$repeat !== 'off'}
      title={`Repeat: ${$repeat === 'off' ? 'Off' : $repeat === 'all' ? 'All' : 'One'} (R)`}
    >
      <svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M17 1l4 4-4 4" />
        <path d="M3 11v8a2 2 0 0 0 2 2h14" />
        <path d="M7 23l-4-4 4-4" />
        <path d="M21 13V3a2 2 0 0 0-2-2H7" />
      </svg>
      {#if $repeat === 'one'}
        <span class="repeat-one-badge">1</span>
      {/if}
    </button>
  </div>

  <!-- Volume Section -->
  <div class="volume-section" role="group" aria-label="Volume controls">
    <button
      class="control-btn volume-btn"
      class:muted={$volume === 0}
      on:click={toggleMute}
      aria-label={$volume === 0 ? 'Unmute' : 'Mute'}
      aria-pressed={$volume === 0}
      title={`Volume: {$volume}% (M)`}
    >
      {#if $volume === 0}
        <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M11 5L6 9H2v6h4l5 4V5z" />
          <line x1="23" y1="9" x2="17" y2="15" />
          <line x1="17" y1="9" x2="23" y2="15" />
        </svg>
      {:else if $volume < 30}
        <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M11 5L6 9H2v6h4l5 4V5z" />
        </svg>
      {:else if $volume < 70}
        <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M11 5L6 9H2v6h4l5 4V5z" />
          <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
        </svg>
      {:else}
        <svg class="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d="M11 5L6 9H2v6h4l5 4V5z" />
          <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
          <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
        </svg>
      {/if}
    </button>

    <div
      class="volume-bar"
      role="slider"
      aria-label="Volume"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={$volume}
      aria-valuetext="{$volume}%"
      tabindex="0"
      on:click={handleVolumeClick}
      on:mousedown={handleVolumeMouseDown}
      on:touchstart={handleVolumeTouchStart}
      on:keydown={(e) => {
        if (e.key === 'ArrowRight') {
          e.preventDefault(); e.stopPropagation();
          volume.update(v => Math.min(100, v + 5));
        } else if (e.key === 'ArrowLeft') {
          e.preventDefault(); e.stopPropagation();
          volume.update(v => Math.max(0, v - 5));
        } else if (e.key === 'Home') {
          e.preventDefault(); e.stopPropagation();
          setVolume(100);
        } else if (e.key === 'End') {
          e.preventDefault(); e.stopPropagation();
          setVolume(0);
        }
      }}
    >
      <div
        class="volume-fill"
        style="width: {$volume}%"
        aria-hidden="true"
      >
        <div class="volume-handle" aria-hidden="true"></div>
      </div>
    </div>
  </div>

  {#if $lastPlaybackError}<div class="playback-error" role="alert">{$lastPlaybackError}</div>{/if}
</div>

<style>
  /* Base component styles */
  .player-controls {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    max-width: 600px;
    padding: var(--space-4);
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 16px;
    color: var(--text-color);
    font-family: inherit;
  }

  .playback-error {
    color: #ef4444;
    font-size: 0.875rem;
    text-align: center;
    padding: 0.25rem 0.5rem;
  }

  /* Progress Section */
  .progress-section {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
  }

  .progress-bar {
    position: relative;
    width: 100%;
    height: 6px;
    background: var(--bg-color);
    border-radius: 3px;
    cursor: pointer;
    transition: height 0.2s ease;
    border: 1px solid var(--border-color);
  }

  .progress-bar:hover {
    height: 8px;
  }

  .progress-bar:focus-visible {
    outline: 2px solid var(--accent-color);
    outline-offset: 2px;
    height: 8px;
  }

  .progress-fill {
    position: absolute;
    top: 0;
    left: 0;
    height: 100%;
    background: var(--accent-color);
    border-radius: 3px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    transition: width 0.1s linear;
  }

  .progress-handle {
    width: 14px;
    height: 14px;
    background: var(--accent-color);
    border: 2px solid var(--panel-bg);
    border-radius: 50%;
    transform: translateX(50%) scale(0);
    opacity: 0;
    transition: transform 0.2s ease, opacity 0.2s ease;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.3);
  }

  .progress-bar:hover .progress-handle,
  .progress-bar:focus-visible .progress-handle,
  .progress-bar.seeking .progress-handle {
    transform: translateX(50%) scale(1);
    opacity: 1;
  }

  .progress-buffer {
    position: absolute;
    top: 0;
    left: 0;
    height: 100%;
    background: var(--accent-color);
    border-radius: 3px;
    opacity: 0.3;
  }

  .time-display {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-variant-numeric: tabular-nums;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 0.875rem;
    color: var(--text-color);
    opacity: 0.8;
  }

  .current-time {
    min-width: 4ch;
    text-align: right;
  }

  .total-time {
    min-width: 4ch;
    text-align: left;
  }

  /* Main Controls */
  .main-controls {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
    justify-content: center;
  }

  .control-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-color);
    color: var(--text-color);
    border: 1px solid var(--border-color);
    border-radius: 50%;
    cursor: pointer;
    transition: all 0.2s ease;
    position: relative;
    overflow: hidden;
  }

  .control-btn:focus-visible {
    outline: 2px solid var(--accent-color);
    outline-offset: 2px;
  }

  .control-btn:hover {
    border-color: var(--accent-color);
    color: var(--accent-color);
  }

  .control-btn.active {
    background: var(--accent-color);
    color: var(--accent-contrast);
    border-color: var(--accent-color);
  }

  .icon {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
  }

  /* Shuffle Button */
  .shuffle-btn {
    width: var(--control-size-sm);
    height: var(--control-size-sm);
  }

  /* Skip Buttons (15s) */
  .skip-btn {
    width: var(--control-size-md);
    height: var(--control-size-md);
    flex-direction: column;
    gap: 2px;
    padding: 4px;
    border-radius: 12px;
  }

  .skip-label {
    font-size: 0.625rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    opacity: 0.7;
  }

  /* Previous/Next Buttons */
  .prev-btn,
  .next-btn {
    width: var(--control-size-md);
    height: var(--control-size-md);
  }

  .prev-btn .icon,
  .next-btn .icon {
    width: 24px;
    height: 24px;
  }

  /* Play/Pause Button - Large Central */
  .play-pause-btn {
    width: var(--control-size-lg);
    height: var(--control-size-lg);
    border-radius: 50%;
    z-index: 1;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.3);
  }

  .play-pause-btn .icon {
    width: 32px;
    height: 32px;
  }

  .play-pause-btn .play-icon {
    margin-left: 4px;
  }

  .play-pause-btn:hover {
    transform: scale(1.05);
  }

  .play-pause-btn:active {
    transform: scale(0.98);
  }

  .button-glow {
    position: absolute;
    inset: -4px;
    border-radius: 50%;
    opacity: 0;
    transition: opacity 0.3s ease;
    pointer-events: none;
  }

  .play-pause-btn:hover .button-glow {
    opacity: 0.4;
  }

  /* Repeat Button */
  .repeat-btn {
    width: var(--control-size-sm);
    height: var(--control-size-sm);
    position: relative;
  }

  .repeat-btn.repeat-one .icon {
    opacity: 0.5;
  }

  .repeat-one-badge {
    position: absolute;
    top: -2px;
    right: -2px;
    width: 16px;
    height: 16px;
    background: var(--accent-color);
    color: var(--accent-contrast);
    border-radius: 50%;
    font-size: 0.625rem;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--panel-bg);
  }

  /* Volume Section */
  .volume-section {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    width: 100%;
    max-width: calc(var(--control-size-sm) * 5);
  }

  .volume-btn {
    width: var(--control-size-sm);
    height: var(--control-size-sm);
    flex-shrink: 0;
  }

  .volume-bar {
    flex: 1;
    height: 6px;
    background: var(--bg-color);
    border-radius: 3px;
    cursor: pointer;
    border: 1px solid var(--border-color);
    position: relative;
    transition: height 0.2s ease;
  }

  .volume-bar:hover {
    height: 8px;
  }

  .volume-bar:focus-visible {
    outline: 2px solid var(--accent-color);
    outline-offset: 2px;
    height: 8px;
  }

  .volume-fill {
    position: absolute;
    top: 0;
    left: 0;
    height: 100%;
    background: var(--accent-color);
    border-radius: 3px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    transition: width 0.1s linear;
  }

  .volume-handle {
    width: 14px;
    height: 14px;
    background: var(--accent-color);
    border: 2px solid var(--panel-bg);
    border-radius: 50%;
    transform: translateX(50%) scale(0);
    opacity: 0;
    transition: transform 0.2s ease, opacity 0.2s ease;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.3);
  }

  .volume-bar:hover .volume-handle,
  .volume-bar:focus-visible .volume-handle {
    transform: translateX(50%) scale(1);
    opacity: 1;
  }

  /* Theme-specific customizations */
  :global(.theme-retro) .player-controls {
    box-shadow:
      0 0 20px rgba(255, 198, 109, 0.2),
      inset 0 1px 0 rgba(255, 255, 255, 0.1);
  }

  :global(.theme-retro) .play-pause-btn {
    background: linear-gradient(135deg, var(--bg-color), var(--panel-bg));
    border: 2px solid var(--accent-color);
    box-shadow:
      0 0 30px rgba(255, 198, 109, 0.4),
      0 4px 20px rgba(0, 0, 0, 0.3);
  }

  :global(.theme-retro) .play-pause-btn .button-glow {
    background: radial-gradient(circle, var(--accent-color) 0%, transparent 70%);
  }

  :global(.theme-retro) .play-pause-btn:hover {
    box-shadow:
      0 0 40px rgba(255, 198, 109, 0.6),
      0 6px 25px rgba(0, 0, 0, 0.4);
    transform: scale(1.05);
  }

  :global(.theme-retro) .control-btn.active {
    background: linear-gradient(135deg, var(--accent-color), #e8b05a);
    box-shadow: 0 0 15px rgba(255, 198, 109, 0.5);
  }

  :global(.theme-retro) .progress-fill,
  :global(.theme-retro) .volume-fill {
    background: linear-gradient(90deg, var(--accent-color), #ffdd99);
  }

  :global(.theme-retro) .progress-handle,
  :global(.theme-retro) .volume-handle {
    background: var(--accent-color);
    box-shadow: 0 0 10px rgba(255, 198, 109, 0.8);
  }

  :global(.theme-classic) .player-controls {
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.1);
  }

  :global(.theme-classic) .play-pause-btn {
    background: var(--panel-bg);
    border: 2px solid var(--border-color);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
  }

  :global(.theme-classic) .play-pause-btn:hover {
    background: var(--bg-color);
    border-color: var(--accent-color);
    transform: scale(1.05);
    box-shadow: 0 4px 16px rgba(0, 102, 204, 0.2);
  }

  :global(.theme-classic) .play-pause-btn .button-glow {
    background: radial-gradient(circle, var(--accent-color) 0%, transparent 70%);
  }

  :global(.theme-classic) .control-btn {
    border-width: 2px;
  }

  :global(.theme-classic) .control-btn.active {
    background: var(--accent-color);
    border-color: var(--accent-color);
  }

  :global(.theme-classic) .progress-bar,
  :global(.theme-classic) .volume-bar {
    border-width: 2px;
  }

  :global(.theme-zen) .player-controls {
    box-shadow: 0 4px 24px rgba(0, 0, 0, 0.4);
    border-color: var(--border-color);
  }

  :global(.theme-zen) .play-pause-btn {
    background: var(--panel-bg);
    border: none;
    box-shadow:
      0 8px 32px rgba(76, 175, 80, 0.15),
      inset 0 1px 0 rgba(255, 255, 255, 0.05);
  }

  :global(.theme-zen) .play-pause-btn:hover {
    box-shadow:
      0 12px 40px rgba(76, 175, 80, 0.25),
      inset 0 1px 0 rgba(255, 255, 255, 0.1);
    transform: scale(1.03);
  }

  :global(.theme-zen) .play-pause-btn .button-glow {
    background: radial-gradient(circle, var(--accent-color) 0%, transparent 70%);
  }

  :global(.theme-zen) .control-btn {
    background: transparent;
    border: 1px solid var(--border-color);
  }

  :global(.theme-zen) .control-btn:hover {
    background: rgba(255, 255, 255, 0.05);
    border-color: var(--accent-color);
  }

  :global(.theme-zen) .control-btn.active {
    background: var(--accent-color);
    border-color: var(--accent-color);
    box-shadow: 0 0 20px rgba(76, 175, 80, 0.3);
  }

  :global(.theme-zen) .progress-bar,
  :global(.theme-zen) .volume-bar {
    background: rgba(255, 255, 255, 0.05);
    border-color: var(--border-color);
  }

  :global(.theme-zen) .progress-bar:hover,
  :global(.theme-zen) .volume-bar:hover {
    background: rgba(255, 255, 255, 0.1);
  }

  /* Responsive adjustments */
  @media (max-width: 640px) {
    .player-controls {
      padding: 1rem;
      gap: 0.75rem;
      border-radius: 12px;
    }

    .play-pause-btn {
      width: 64px;
      height: 64px;
    }

    .play-pause-btn .icon {
      width: 28px;
      height: 28px;
    }

    .prev-btn,
    .next-btn {
      width: 44px;
      height: 44px;
    }

    .prev-btn .icon,
    .next-btn .icon {
      width: 22px;
      height: 22px;
    }

    .shuffle-btn,
    .repeat-btn {
      width: 36px;
      height: 36px;
    }

    .skip-btn {
      width: 40px;
      height: 40px;
    }

    .skip-label {
      font-size: 0.5625rem;
    }

    .volume-section {
      max-width: 150px;
    }

    .volume-btn {
      width: 36px;
      height: 36px;
    }
  }

  @media (max-width: 480px) {
    .main-controls {
      gap: 0.5rem;
    }

    .skip-btn .skip-label {
      display: none;
    }

    .skip-btn {
      width: 36px;
      height: 36px;
      padding: 0;
      border-radius: 50%;
    }
  }

  /* Reduced motion */
  @media (prefers-reduced-motion: reduce) {
    .control-btn,
    .progress-fill,
    .volume-fill,
    .progress-handle,
    .volume-handle,
    .button-glow {
      transition: none !important;
    }
  }

  /* High contrast mode */
  @media (prefers-contrast: high) {
    .control-btn {
      border-width: 3px;
    }

    .progress-bar,
    .volume-bar {
      border-width: 2px;
    }

    .progress-handle,
    .volume-handle {
      border-width: 3px;
    }
  }
</style>
