<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { emitTo, listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import {
    currentTrack,
    isPlaying,
    isSeeking,
    volume,
    progress,
    formattedCurrentTime,
    formattedDuration,
    playPause,
    seek,
    setVolume
  } from '../stores/playerStore';

  // Show the main window in full-player view
  async function showFullPlayer() {
    await invoke('show_main_window').catch(() => {});
  }

  // Show the main window, then ask it to open its settings modal
  async function openSettings() {
    await invoke('show_main_window').catch(() => {});
    await emitTo('main', 'open-settings', null).catch(() => {});
  }

  let autoPlayOn = (localStorage.getItem('auto_play') ?? 'on') !== 'off';
  let unlistenAutoPlayState: (() => void) | undefined;

  function handleStorage(e: StorageEvent) {
    if (e.key === 'auto_play') autoPlayOn = e.newValue !== 'off';
  }

  onMount(async () => {
    window.addEventListener('storage', handleStorage);
    try {
      unlistenAutoPlayState = await listen('autoplay-state', (e) => {
        autoPlayOn = Boolean(e.payload);
      });
    } catch {}
  });

  onDestroy(() => {
    window.removeEventListener('storage', handleStorage);
    unlistenAutoPlayState?.();
  });

  async function autoPlay() {
    await emitTo('main', 'tray-autoplay', { enabled: !autoPlayOn }).catch(() => {});
  }

  async function hidePanel() {
    await invoke('hide_mini_panel').catch(async () => {
      try { await getCurrentWindow().hide(); } catch {}
    });
  }

  let sliderValue: number | null = null;

  function handleProgressInput(e: Event) {
    if (sliderValue === null) isSeeking.set(true);
    sliderValue = parseInt((e.target as HTMLInputElement).value);
  }

  async function handleProgressCommit() {
    try {
      await seek(sliderValue ?? $progress);
    } finally {
      isSeeking.set(false);
      sliderValue = null;
    }
  }

  function handleVolumeChange(e: Event) {
    const value = parseInt((e.target as HTMLInputElement).value);
    setVolume(value);
  }
</script>

<div class="system-tray-player p-4 w-full h-full flex flex-col text-[var(--text-primary,#f1f5f9)]">
  <!-- Track Info -->
  <div class="flex items-center gap-2 mb-3">
    <div class="w-11 h-11 rounded-lg overflow-hidden bg-[var(--bg-primary,#0a0e14)] border border-[var(--border-color,#1e293b)] flex-shrink-0">
      {#if $currentTrack?.artwork}
        <img src={$currentTrack.artwork} alt={$currentTrack.title} class="w-full h-full object-cover" />
      {:else}
        <div class="w-full h-full flex items-center justify-center opacity-30">
          <svg class="w-6 h-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M9 18V5l12-2v13"></path>
            <circle cx="6" cy="18" r="3"></circle>
            <circle cx="18" cy="16" r="3"></circle>
          </svg>
        </div>
      {/if}
    </div>
    <div class="flex-1 min-w-0 overflow-hidden">
      <h3 class="text-sm font-bold truncate">{$currentTrack?.title || 'No Track'}</h3>
      <p class="text-xs opacity-70 truncate">{$currentTrack?.artist || 'Unknown Artist'}</p>
    </div>
    <button on:click={showFullPlayer} class="w-8 h-8 flex items-center justify-center p-2 hover:bg-[var(--accent-faint)] rounded-md transition-colors shrink-0" title="Show Full Player">
      <svg class="w-4 h-4 block" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" />
      </svg>
    </button>
  </div>

  <!-- Progress -->
  <div class="mb-3">
    <div class="flex justify-between text-[10px] opacity-60 mb-1 font-mono">
      <span>{$formattedCurrentTime}</span>
      <span>{$formattedDuration}</span>
    </div>
    <input
      type="range"
      min="0"
      max="100"
      value={sliderValue ?? $progress}
      on:input={handleProgressInput}
      on:change={handleProgressCommit}
      class="w-full h-1 bg-[var(--bg-primary,#0a0e14)] rounded-lg appearance-none cursor-pointer accent-[var(--accent,#67e8f9)]"
    />
  </div>

  <!-- Controls -->
  <div class="flex items-center justify-between gap-2 mb-3">
    <button on:click={() => { void emitTo('main', 'tray-skip', 'prev').catch(() => { /* fallback: local no-op */ }); }} class="w-9 h-9 flex items-center justify-center p-2 hover:text-[var(--accent,#67e8f9)] transition-colors shrink-0">
      <svg class="w-5 h-5 block" viewBox="0 0 24 24" fill="currentColor">
        <path d="M6 6h2v12H6zm3.5 6l8.5 6V6z" />
      </svg>
    </button>
    <button
      on:click={playPause}
      class="w-9 h-9 rounded-full bg-[var(--accent,#67e8f9)] text-[var(--bg-primary,#0a0e14)] flex items-center justify-center hover:scale-105 active:scale-95 transition-all shadow-lg"
    >
      {#if $isPlaying}
        <svg class="w-5 h-5 block" viewBox="0 0 24 24" fill="currentColor">
          <path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
        </svg>
      {:else}
        <svg class="w-5 h-5 ml-1 block" viewBox="0 0 24 24" fill="currentColor">
          <path d="M8 5v14l11-7z" />
        </svg>
      {/if}
    </button>
    <button on:click={() => { void emitTo('main', 'tray-skip', 'next').catch(() => { /* fallback: local no-op */ }); }} class="w-9 h-9 flex items-center justify-center p-2 hover:text-[var(--accent,#67e8f9)] transition-colors shrink-0">
      <svg class="w-5 h-5 block" viewBox="0 0 24 24" fill="currentColor">
        <path d="M6 18l8.5-6L6 6zM16 6h2v12h-2z" />
      </svg>
    </button>
  </div>

  <!-- Volume -->
  <div class="flex items-center gap-2 mb-3 px-2">
    <svg class="w-4 h-4 opacity-60 shrink-0 block" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <path d="M11 5L6 9H2v6h4l5 4V5zM19.07 4.93a10 10 0 0 1 0 14.14M15.54 8.46a5 5 0 0 1 0 7.07" />
    </svg>
    <input
      type="range"
      min="0"
      max="100"
      value={$volume}
      on:input={handleVolumeChange}
      class="flex-1 h-1 bg-[var(--bg-primary,#0a0e14)] rounded-lg appearance-none cursor-pointer accent-[var(--accent,#67e8f9)]"
    />
    <span class="text-[10px] font-mono opacity-60 w-6">{$volume}%</span>
  </div>

  <!-- Footer Actions -->
  <div class="flex items-center justify-between pt-2 mt-auto border-t border-[var(--border-color,#1e293b)]">
    <button
      on:click={autoPlay}
      class="flex items-center gap-1.5 text-xs hover:text-[var(--accent,#67e8f9)] transition-colors rounded px-1 {autoPlayOn ? 'text-[var(--accent,#67e8f9)] bg-[var(--accent-faint)]' : 'opacity-60'}"
      aria-pressed={autoPlayOn}
      title="Toggle automatic next-song playback from the selected playlist or library"
    >
      <svg class="w-3.5 h-3.5 block shrink-0" viewBox="0 0 24 24" fill="currentColor">
        <path d="M8 5v14l11-7z" />
      </svg>
      Auto Play: {autoPlayOn ? 'On' : 'Off'}
    </button>
    <button on:click={openSettings} class="flex items-center gap-1.5 text-xs hover:text-[var(--accent,#67e8f9)] transition-colors opacity-80">
      <svg class="w-3.5 h-3.5 block shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M12.22 2h-.44a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2v.44a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2v-.44a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2z" />
        <circle cx="12" cy="12" r="3" />
      </svg>
      Settings
    </button>
    <button on:click={hidePanel} aria-label="Hide panel" class="text-xs hover:text-[var(--accent,#67e8f9)] transition-colors opacity-80 flex items-center gap-1.5">
      <svg class="w-3.5 h-3.5 block shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5l-5-5M21 12H9" />
      </svg>
      Hide
    </button>
  </div>
</div>

<style>
  /* Custom styles for the input range to match themes more closely if needed */
  input[type='range']::-webkit-slider-thumb {
    appearance: none;
    width: 10px;
    height: 10px;
    background: var(--accent,#67e8f9);
    border-radius: 50%;
    cursor: pointer;
    border: 2px solid var(--bg-secondary,#111827);
    box-shadow: 0 0 5px rgba(0, 0, 0, 0.2);
  }

  .system-tray-player {
    font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  }
</style>
