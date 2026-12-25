<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { fade } from 'svelte/transition';
  import { listen, emitTo } from '@tauri-apps/api/event';
  import { invoke } from '@tauri-apps/api/core';
  import {
    playerStore,
    currentTheme,
    currentTrack,
    isPlaying,
    volume,
    currentTime,
    duration,
    shuffle,
    repeat,
    activeTab,
    isSettingsOpen,
    progress,
    formattedCurrentTime,
    formattedDuration,
    playPause,
    seek,
    skipForward,
    skipBackward,
    previousTrack,
    nextTrack,
    setVolume,
    toggleMute,
    toggleShuffle,
    cycleRepeat,
    densityPreset,
    uiScale,
    accentColor,
    startupView,
    navStyle,
    showNowPlayingBar
  } from './stores/playerStore';

  import PlayerView from './components/PlayerView.svelte';
  import LibraryView from './components/LibraryView.svelte';
  import SearchView from './components/SearchView.svelte';
  import SettingsModal from './components/SettingsModal.svelte';
  import { autoPlayEnabled, toggleAutoPlay, setAutoPlay } from './stores/libraryStore';
  import { loadTheme } from './lib/theme';
  import { applyAccent, applyAppearance } from './lib/appearance';
  import { truncateWords } from './lib/format';

  // Read saved theme before the first reactive loadTheme() run so a reload keeps it.
  const savedTheme = localStorage.getItem('theme');
  if (savedTheme) currentTheme.set(savedTheme as any);
  activeTab.set(get(startupView));

  // Reactive state based on playerStore
  $: theme = $playerStore.theme || 'zen';
  $: activeTabVal = $playerStore.activeTab || 'player';
  $: isSettings = $playerStore.isSettingsOpen || false;

  // Theme Manager: applies the active theme (shared util, persists + loads CSS)
  $: loadTheme(theme);
  $: applyAccent($accentColor, theme);
  $: applyAppearance($densityPreset, $uiScale);

  // Keyboard Shortcuts Handler
  function handleKeyDown(e: KeyboardEvent) {
    if (
      get(isSettingsOpen) ||
      e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLTextAreaElement ||
      e.target instanceof HTMLSelectElement
    ) {
      return;
    }

    switch (e.code) {
      case 'ArrowRight':
        e.preventDefault();
        skipForward();
        break;
      case 'ArrowLeft':
        e.preventDefault();
        skipBackward();
        break;
      case 'ArrowUp':
        e.preventDefault();
        volume.update(v => Math.min(100, v + 5));
        break;
      case 'ArrowDown':
        e.preventDefault();
        volume.update(v => Math.max(0, v - 5));
        break;
      case 'KeyM':
        toggleMute();
        break;
      case 'KeyS':
        toggleShuffle();
        break;
      case 'KeyR':
        cycleRepeat();
        break;
      case 'KeyF':
        e.preventDefault();
        if (document.fullscreenElement) {
          document.exitFullscreen();
        } else {
          document.documentElement.requestFullscreen().catch(() => {});
        }
        break;
    }
  }

  let unlistenTraySkip: (() => void) | undefined;
  let unlistenTrayAutoplay: (() => void) | undefined;
  let unlistenOpenSettings: (() => void) | undefined;
  let unsubscribeAutoPlay: (() => void) | undefined;

  onMount(async () => {
    window.addEventListener('keydown', handleKeyDown);

    // Mini panel (tray) integration: skip + settings forwarded from the mini panel window
    unsubscribeAutoPlay = autoPlayEnabled.subscribe((enabled) => {
      try {
        void invoke('set_tray_autoplay_state', { enabled }).catch(() => {});
        void emitTo('mini', 'autoplay-state', enabled).catch(() => {});
      } catch {}
    });
    try {
      unlistenTraySkip = await listen('tray-skip', (e) => {
        const dir = e.payload;
        if (dir === 'next') nextTrack();
        else if (dir === 'prev') previousTrack();
      });
    } catch {
      // Browser environment fallback
    }
    try {
      unlistenTrayAutoplay = await listen('tray-autoplay', (e) => {
        const payload = e.payload as { enabled?: boolean } | null | undefined;
        if (typeof payload?.enabled === 'boolean') setAutoPlay(payload.enabled);
        else toggleAutoPlay();
      });
    } catch {
      // Browser environment fallback
    }
    try {
      unlistenOpenSettings = await listen('open-settings', () => {
        isSettingsOpen.set(true);
        activeTab.set('player');
      });
    } catch {
      // Browser environment fallback
    }
  });

  onDestroy(() => {
    window.removeEventListener('keydown', handleKeyDown);
    unlistenTraySkip?.();
    unlistenTrayAutoplay?.();
    unlistenOpenSettings?.();
    unsubscribeAutoPlay?.();
  });
</script>

<div class="app-layout" class:nav-icons={$navStyle === 'icons'} class:no-now-playing-bar={!$showNowPlayingBar}>
  <!-- Main Navigation Sidebar / Bar -->
  <nav class="app-nav">
    <div class="nav-brand">
      <img src="/logo.png" alt="Music Player logo" class="brand-icon" />
      <span class="brand-title">Tauri Player</span>
    </div>

    <div class="nav-links">
      <button
        class="nav-btn"
        class:active={activeTabVal === 'player'}
        on:click={() => activeTab.set('player')}
        title="Player"
      >
        <span class="icon">🎧</span>
        <span class="label">Player</span>
      </button>

      <button
        class="nav-btn"
        class:active={activeTabVal === 'library'}
        on:click={() => activeTab.set('library')}
        title="Library"
      >
        <span class="icon">📚</span>
        <span class="label">Library</span>
      </button>

      <button
        class="nav-btn"
        class:active={activeTabVal === 'search'}
        on:click={() => activeTab.set('search')}
        title="Search"
      >
        <span class="icon">🔍</span>
        <span class="label">Search</span>
      </button>

      <button
        class="nav-btn mobile-settings-trigger"
        on:click={() => isSettingsOpen.set(true)}
        title="Settings"
      >
        <span class="icon">⚙️</span>
        <span class="label">Settings</span>
      </button>
    </div>

    <div class="nav-footer">
      <div class="theme-indicator" title="Current Theme: {theme}">
        <span class="dot"></span>
        <span class="theme-name">{theme}</span>
      </div>

      <button
        class="nav-btn settings-trigger"
        on:click={() => isSettingsOpen.set(true)}
        title="Settings"
      >
        <span class="icon">⚙️</span>
        <span class="label">Settings</span>
      </button>
    </div>
  </nav>

  <!-- Main Content Area with Fade Transitions -->
  <main class="content-area">
    {#key activeTabVal}
      <div class="view-wrapper" transition:fade={{ duration: 200 }}>
        {#if activeTabVal === 'player'}
          <PlayerView />
        {:else if activeTabVal === 'library'}
          <LibraryView />
        {:else if activeTabVal === 'search'}
          <SearchView />
        {/if}
      </div>
    {/key}
  </main>

  <!-- Global Now Playing Bar at Bottom — toggleable; controls/progress hidden in Player view -->
  {#if $showNowPlayingBar}
  <footer class="now-playing-bar">
    <div class="song-preview">
      <div class="mini-artwork">
        {#if $currentTrack?.artwork}
          <img src={$currentTrack.artwork} alt="" />
        {:else}
          <img src="/logo.png" alt="" class="mini-logo" />
        {/if}
      </div>
      <div class="mini-info">
        <span class="mini-title">{truncateWords($currentTrack?.title) || 'No Track Playing'}</span>
        <span class="mini-artist">{$currentTrack?.artist || 'Ready'}</span>
      </div>
    </div>

    {#if activeTabVal !== 'player'}
      <div class="global-controls">
        <button class="ctrl-sm" on:click={previousTrack} title="Previous track" aria-label="Previous track">⏮</button>
        <button class="ctrl-sm play-btn-sm" on:click={playPause} title={$isPlaying ? 'Pause' : 'Play'}>
          {$isPlaying ? '⏸' : '▶'}
        </button>
        <button class="ctrl-sm" on:click={nextTrack} title="Next track" aria-label="Next track">⏭</button>
      </div>

      <div class="global-progress-wrapper">
        <span class="time-txt">{$formattedCurrentTime}</span>
        <div
          class="global-progress-bar"
          on:click={(e) => {
            const rect = e.currentTarget.getBoundingClientRect();
            const percent = ((e.clientX - rect.left) / rect.width) * 100;
            seek(percent);
          }}
        >
          <div class="global-progress-fill" style="width: {$progress}%"></div>
        </div>
        <span class="time-txt">{$formattedDuration}</span>
      </div>
    {/if}
  </footer>
  {/if}

  <!-- Settings Modal Overlay -->
  {#if isSettings}
    <SettingsModal />
  {/if}
</div>

<style>
  :global(body) {
    margin: 0;
    padding: 0;
    font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
    background: var(--bg-color);
    color: var(--text-color);
    overflow: hidden;
  }

  .app-layout {
    display: grid;
    grid-template-columns: var(--shell-nav-width) 1fr;
    grid-template-rows: 1fr var(--now-playing-height);
    height: 100vh;
    width: 100vw;
    background: var(--bg-color);
    color: var(--text-color);
  }

  .app-layout.no-now-playing-bar {
    grid-template-rows: 1fr;
  }

  /* Navigation Sidebar */
  .app-nav {
    grid-row: 1 / 2;
    grid-column: 1 / 2;
    background: var(--panel-bg);
    border-right: 1px solid var(--border-color);
    display: flex;
    flex-direction: column;
    padding: 1.5rem 1rem;
    gap: 2rem;
    z-index: 10;
  }

  .nav-brand {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding-left: 0.5rem;
  }

  .brand-icon {
    width: 1.75rem;
    height: 1.75rem;
    object-fit: contain;
    border-radius: 6px;
  }

  .brand-title {
    font-size: 1.15rem;
    font-weight: 700;
    letter-spacing: -0.01em;
  }

  .nav-links {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    flex: 1;
  }

  .mobile-settings-trigger {
    display: none;
  }

  .nav-btn {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.875rem 1rem;
    background: transparent;
    color: var(--text-color);
    border: none;
    border-radius: 12px;
    cursor: pointer;
    font-size: 1rem;
    font-weight: 500;
    text-align: left;
    transition: all 0.2s ease;
    width: 100%;
  }

  .nav-btn:hover {
    background: rgba(255, 255, 255, 0.05);
  }

  .nav-btn.active {
    background: var(--accent-color);
    color: var(--accent-contrast);
    font-weight: 600;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.15);
  }

  .nav-footer {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    border-top: 1px solid var(--border-color);
    padding-top: 1rem;
  }

  .theme-indicator {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 1rem;
    font-size: 0.85rem;
    opacity: 0.8;
    text-transform: capitalize;
  }

  .theme-indicator .dot {
    width: 8px;
    height: 8px;
    background: var(--accent-color);
    border-radius: 50%;
  }

  /* Content Area */
  .content-area {
    grid-row: 1 / 2;
    grid-column: 2 / 3;
    position: relative;
    overflow: hidden;
    background: var(--bg-color);
  }

  .view-wrapper {
    position: absolute;
    inset: 0;
    overflow-y: auto;
  }

  /* Global Now Playing Bar */
  .now-playing-bar {
    grid-row: 2 / 3;
    grid-column: 1 / 3;
    background: var(--panel-bg);
    border-top: 1px solid var(--border-color);
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 0 2rem;
    z-index: 20;
  }

  .song-preview {
    display: flex;
    align-items: center;
    gap: 1rem;
    min-width: 220px;
    justify-self: start;
  }

  .mini-artwork {
    width: var(--thumb-size);
    height: var(--thumb-size);
    border-radius: 8px;
    background: var(--bg-color);
    border: 1px solid var(--border-color);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    flex-shrink: 0;
  }

  .mini-artwork img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .mini-artwork img.mini-logo {
    object-fit: contain;
  }

  .mini-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .mini-title {
    font-weight: 600;
    font-size: 0.9rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-artist {
    font-size: 0.75rem;
    opacity: 0.7;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .global-controls {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    justify-self: center;
  }

  .ctrl-sm {
    background: transparent;
    border: 1px solid var(--border-color);
    color: var(--text-color);
    width: var(--control-size-md);
    height: var(--control-size-md);
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 1.15rem;
    transition: all 0.2s;
  }

  .ctrl-sm:hover {
    border-color: var(--accent-color);
    color: var(--accent-color);
  }

  .play-btn-sm {
    background: var(--accent-color);
    color: var(--accent-contrast);
    border: none;
    font-size: 1.4rem;
  }

  .global-progress-wrapper {
    display: flex;
    align-items: center;
    gap: 1rem;
    flex: 1;
    max-width: 400px;
    justify-self: end;
  }

  .time-txt {
    font-size: 0.85rem;
    font-family: monospace;
    opacity: 0.7;
    min-width: 42px;
    text-align: center;
  }

  .global-progress-bar {
    flex: 1;
    height: 8px;
    background: var(--bg-color);
    border: 1px solid var(--border-color);
    border-radius: 3px;
    cursor: pointer;
    position: relative;
    overflow: hidden;
  }

  .global-progress-fill {
    position: absolute;
    top: 0;
    left: 0;
    height: 100%;
    background: var(--accent-color);
    border-radius: 3px;
  }

  @media (min-width: 769px) {
    .app-layout.nav-icons { grid-template-columns: 5.5rem 1fr; }
    .app-layout.nav-icons .app-nav { padding: 1.5rem 0.75rem; align-items: center; gap: 1.25rem; }
    .app-layout.nav-icons .brand-title,
    .app-layout.nav-icons .theme-indicator,
    .app-layout.nav-icons .nav-btn .label { display: none; }
    .app-layout.nav-icons .nav-btn { justify-content: center; padding: 0.9rem; }
  }

  @media (max-width: 768px) {
    .app-layout {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr 70px 70px;
    }
    .app-nav {
      grid-row: 3 / 4;
      grid-column: 1 / 2;
      flex-direction: row;
      justify-content: space-around;
      padding: 0.5rem;
      align-items: center;
    }
    .nav-brand, .nav-footer {
      display: none;
    }
    .nav-links {
      flex-direction: row;
      justify-content: space-around;
      width: 100%;
    }
    .mobile-settings-trigger {
      display: flex;
    }
    .nav-btn {
      justify-content: center;
      padding: 0.5rem;
    }
    .nav-btn .label {
      display: none;
    }
    .content-area {
      grid-row: 1 / 2;
      grid-column: 1 / 2;
    }
    .now-playing-bar {
      grid-row: 2 / 3;
      grid-column: 1 / 2;
      padding: 0 1rem;
    }
    .global-progress-wrapper {
      display: none;
    }
    .app-layout.no-now-playing-bar { grid-template-rows: 1fr 70px; }
    .app-layout.no-now-playing-bar .app-nav { grid-row: 2 / 3; }
  }
</style>
