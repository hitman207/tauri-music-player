<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { loadTheme } from './lib/theme';
  import { applyAppearance } from './lib/appearance';
  import {
    densityPreset,
    uiScale,
    isPlaying,
    duration,
    currentTime,
    volume,
    type Theme
  } from './stores/playerStore';
  import { getPlaybackState } from './commands/playback';
  import SystemTray from './components/SystemTray.svelte';

  function seed() {
    const theme = (localStorage.getItem('theme') || 'zen') as Theme;
    loadTheme(theme);
    applyAppearance(get(densityPreset), get(uiScale));
    getPlaybackState().then(state => {
      if (state) {
        isPlaying.set(state.playing);
        if (state.duration > 0) duration.set(state.duration / 1000);
        currentTime.set(state.position / 1000);
        volume.set(Math.round(state.volume * 100));
      }
    }).catch(() => {});
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      invoke('hide_mini_panel').catch(() => getCurrentWindow().hide().catch(() => {}));
    }
  }

  function onThemeStorage(e: StorageEvent) {
    if (e.key === 'theme' && e.newValue) loadTheme(e.newValue as Theme);
  }

  onMount(() => {
    seed();
    window.addEventListener('focus', seed);
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('storage', onThemeStorage);
  });

  onDestroy(() => {
    window.removeEventListener('focus', seed);
    window.removeEventListener('keydown', handleKeyDown);
    window.removeEventListener('storage', onThemeStorage);
  });
</script>

<div class="mini-root"><SystemTray /></div>

<style>
  :global(html),
  :global(body),
  :global(#app) {
    height: 100%;
  }

  :global(body) {
    margin: 0;
    background: var(--bg-secondary, #111827);
  }

  .mini-root {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    background: var(--bg-secondary, #111827);
  }
</style>
