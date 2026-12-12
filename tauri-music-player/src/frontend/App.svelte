<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { fade } from 'svelte/transition';
  import { listen } from '@tauri-apps/api/event';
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
    showMiniPlayer,
    activeTab,
    isSettingsOpen,
    progress,
    formattedCurrentTime,
    formattedDuration,
    playPause,
    seek,
    skipForward,
    skipBackward,
    setVolume,
    toggleMute,
    toggleShuffle,
    cycleRepeat
  } from './stores/playerStore';

  import PlayerView from './components/PlayerView.svelte';
  import LibraryView from './components/LibraryView.svelte';
  import SearchView from './components/SearchView.svelte';
  import SettingsModal from './components/SettingsModal.svelte';
  import SystemTray from './components/SystemTray.svelte';
  import { loadTheme } from './lib/theme';

  // Reactive state based on playerStore
  $: theme = $playerStore.theme || 'zen';
  $: activeTabVal = $playerStore.activeTab || 'player';
  $: isSettings = $playerStore.isSettingsOpen || false;
  $: miniPlayer = $playerStore.showMiniPlayer || false;

  // Theme Manager: applies the active theme (shared util, persists + loads CSS)
  $: loadTheme(theme);

  // Keyboard Shortcuts Handler
  function handleKeyDown(e: KeyboardEvent) {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) {
      return;
    }

    switch (e.code) {
      case 'Space':
        e.preventDefault();
        playPause();
        break;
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

  onMount(async () => {
    const saved = localStorage.getItem('theme') || 'zen';
    currentTheme.set(saved as any);

    window.addEventListener('keydown', handleKeyDown);

    // System Tray Integration
    try {
      const unlisten = await listen('tray-click', () => {
        showMiniPlayer.update(s => !s);
      });
      return () => {
        unlisten();
        window.removeEventListener('keydown', handleKeyDown);
      };
    } catch {
      // Browser environment fallback
    }
  });

  onDestroy(() => {
    window.removeEventListener('keydown', handleKeyDown);
  });
</script>

<div class="app-layout">
  <!-- Main Navigation Sidebar / Bar -->
  <nav class="app-nav">
    <div class="nav-brand">
      <span class="brand-icon">🎵</span>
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

  <!-- Global Now Playing Bar at Bottom -->
  <footer class="now-playing-bar">
    <div class="song-preview">
      <div class="mini-artwork">
        {#if $currentTrack?.artwork}
          <img src={$currentTrack.artwork} alt="" />
        {:else}
          <span>🎵</span>
        {/if}
      </div>
      <div class="mini-info">
        <span class="mini-title">{$currentTrack?.title || 'No Track Playing'}</span>
        <span class="mini-artist">{$currentTrack?.artist || 'Ready'}</span>
      </div>
    </div>

    <div class="global-controls">
      <button class="ctrl-sm" on:click={skipBackward} title="Skip Back">⏮</button>
      <button class="ctrl-sm play-btn-sm" on:click={playPause} title={$isPlaying ? 'Pause' : 'Play'}>
        {$isPlaying ? '⏸' : '▶'}
      </button>
      <button class="ctrl-sm" on:click={skipForward} title="Skip Forward">⏭</button>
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
  </footer>

  <!-- Mini Player Overlay (Toggled by Tray) -->
  {#if miniPlayer}
    <div class="mini-player-overlay" transition:fade>
      <SystemTray />
    </div>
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
    grid-template-columns: 260px 1fr;
    grid-template-rows: 1fr 80px;
    height: 100vh;
    width: 100vw;
    background: var(--bg-color);
    color: var(--text-color);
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
    font-size: 1.5rem;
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
    color: var(--bg-color);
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
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2rem;
    z-index: 20;
    gap: 2rem;
  }

  .song-preview {
    display: flex;
    align-items: center;
    gap: 1rem;
    min-width: 220px;
  }

  .mini-artwork {
    width: 48px;
    height: 48px;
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
  }

  .ctrl-sm {
    background: transparent;
    border: 1px solid var(--border-color);
    color: var(--text-color);
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    font-size: 0.85rem;
    transition: all 0.2s;
  }

  .ctrl-sm:hover {
    border-color: var(--accent-color);
    color: var(--accent-color);
  }

  .play-btn-sm {
    background: var(--accent-color);
    color: var(--bg-color);
    border: none;
    font-size: 1rem;
  }

  .global-progress-wrapper {
    display: flex;
    align-items: center;
    gap: 1rem;
    flex: 1;
    max-width: 400px;
  }

  .time-txt {
    font-size: 0.75rem;
    font-family: monospace;
    opacity: 0.7;
    min-width: 35px;
    text-align: center;
  }

  .global-progress-bar {
    flex: 1;
    height: 6px;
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

  /* Mini Player Overlay */
  .mini-player-overlay {
    position: fixed;
    bottom: 90px;
    right: 20px;
    z-index: 100;
  }

  .mini-player-card {
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    padding: 1rem 1.5rem;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4);
    width: 250px;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .mini-player-card h3 {
    margin: 0;
    font-size: 0.9rem;
    opacity: 0.7;
  }

  .mini-player-card p {
    margin: 0;
    font-weight: 600;
    font-size: 0.95rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-actions {
    display: flex;
    gap: 0.5rem;
  }

  .mini-actions button {
    flex: 1;
    padding: 0.4rem;
    background: var(--accent-color);
    color: var(--bg-color);
    border: none;
    border-radius: 6px;
    cursor: pointer;
    font-weight: 600;
    font-size: 0.8rem;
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
  }
</style>
