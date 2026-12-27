<script lang="ts">
  import {
    currentTheme,
    isSettingsOpen,
    musicFolder,
    downloadLocation,
    playbackEngine,
    searchSources,
    audioQuality,
    densityPreset,
    uiScale,
    searchLanguage,
    searchRegion,
    searchSafeSearch,
    searchDateAfter,
    searchMusicOnly,
    accentColor,
    artworkSpin,
    startupView,
    navStyle,
    showNowPlayingBar,
    uiSkin,
    saveSettings,
    type Theme
  } from '../stores/playerStore';
  import { onMount, onDestroy } from 'svelte';
  import { get } from 'svelte/store';
  import { fade, fly, scale } from 'svelte/transition';
  import { loadTheme } from '../lib/theme';
  import {
    applyAppearance,
    applyAccent,
    ACCENT_COLORS,
    STARTUP_VIEWS,
    NAV_STYLES,
    UI_SKINS,
    type DensityPreset,
    type AccentColor,
    type StartupView,
    type NavStyle,
    type UiSkin
  } from '../lib/appearance';

  let currentTab: 'general' | 'playback' | 'appearance' | 'sources' | 'search' = 'general';

  // Local state for editing before saving
  let localMusicFolder = '';
  let localDownloadLocation = '';
  let localPlaybackEngine: 'rodio' | 'cpal' = 'rodio';
  let localSearchSources = { youtube: true, soundcloud: true, local: true };
  let localAudioQuality: 'low' | 'normal' | 'high' | 'lossless' = 'high';
  let localTheme: Theme = 'zen';
  let localDensity: DensityPreset = 'comfortable';
  let localUiScale = 100;
  let localSearchLanguage = '';
  let localSearchRegion = '';
  let localSearchSafeSearch = false;
  let localSearchDateAfter = '';
  let localSearchMusicOnly = false;
  let localAccentColor: AccentColor = 'default';
  let localArtworkSpin = true;
  let localStartupView: StartupView = 'player';
  let localNavStyle: NavStyle = 'full';
  let localShowNowPlayingBar = true;
  let localUiSkin: UiSkin = 'studio';
  let dialogEl: HTMLDivElement;
  let returnFocus: HTMLElement | null = null;

  onMount(() => {
    localMusicFolder = get(musicFolder);
    localDownloadLocation = get(downloadLocation);
    localPlaybackEngine = get(playbackEngine);
    localSearchSources = { ...get(searchSources) };
    localAudioQuality = get(audioQuality);
    localTheme = get(currentTheme);
    localDensity = get(densityPreset);
    localUiScale = get(uiScale);
    localSearchLanguage = get(searchLanguage);
    localSearchRegion = get(searchRegion);
    localSearchSafeSearch = get(searchSafeSearch);
    localSearchDateAfter = get(searchDateAfter);
    localSearchMusicOnly = get(searchMusicOnly);
    localAccentColor = get(accentColor);
    localArtworkSpin = get(artworkSpin);
    localStartupView = get(startupView);
    localNavStyle = get(navStyle);
    localShowNowPlayingBar = get(showNowPlayingBar);
    localUiSkin = get(uiSkin);
    returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialogEl?.focus();
  });

  onDestroy(() => {
    if (returnFocus?.isConnected) returnFocus.focus();
  });

  const themes: { id: Theme; label: string; colors: string[] }[] = [
    { id: 'zen', label: 'Zen', colors: ['#0a0e14', '#67e8f9'] },
    { id: 'retro', label: 'Retro', colors: ['#0d0d1a', '#00ffff'] },
    { id: 'classic', label: 'Classic', colors: ['#ffffff', '#2563eb'] },
    { id: 'dark', label: 'Dark', colors: ['#120f1d', '#a855f7'] },
    { id: 'light', label: 'Light', colors: ['#f8fafc', '#1e40af'] },
    { id: 'ocean', label: 'Ocean', colors: ['#031124', '#38bdf8'] },
    { id: 'neon', label: 'Neon', colors: ['#050505', '#ff007f'] },
    { id: 'forest', label: 'Forest', colors: ['#0f1c14', '#4ade80'] },
    { id: 'gold', label: 'Gold', colors: ['#0a0a0a', '#d4a843'] },
    { id: 'ember', label: 'Ember', colors: ['#14100e', '#fb923c'] }
  ];

  $: themeAccent = themes.find(t => t.id === localTheme)?.colors[1] ?? '#67e8f9';

  async function browseFolder(target: 'music' | 'download') {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        directory: true,
        multiple: false,
        title: target === 'music' ? 'Select Music Folder' : 'Select Download Location'
      });

      if (selected && typeof selected === 'string') {
        if (target === 'music') localMusicFolder = selected;
        else localDownloadLocation = selected;
      }
    } catch (e) {
      console.log('Tauri dialog API not available, using prompt');
      const fallback = prompt('Enter folder path:', target === 'music' ? localMusicFolder : localDownloadLocation);
      if (fallback) {
        if (target === 'music') localMusicFolder = fallback;
        else localDownloadLocation = fallback;
      }
    }
  }

  function handleAccent(id: AccentColor) {
    localAccentColor = id;
    applyAccent(id, get(currentTheme));
  }

  function handleSave() {
    saveSettings({
      musicFolder: localMusicFolder,
      downloadLocation: localDownloadLocation,
      playbackEngine: localPlaybackEngine,
      searchSources: localSearchSources,
      audioQuality: localAudioQuality,
      densityPreset: localDensity,
      uiScale: localUiScale,
      searchLanguage: localSearchLanguage,
      searchRegion: localSearchRegion,
      searchSafeSearch: localSearchSafeSearch,
      searchDateAfter: localSearchDateAfter,
      searchMusicOnly: localSearchMusicOnly,
      accentColor: localAccentColor,
      artworkSpin: localArtworkSpin,
      startupView: localStartupView,
      navStyle: localNavStyle,
      showNowPlayingBar: localShowNowPlayingBar,
      uiSkin: localUiSkin
    });
    // Persist + load the theme stylesheet (shared util) and sync the store
    loadTheme(localTheme);
    currentTheme.set(localTheme);
    isSettingsOpen.set(false);
  }

  function handleReset() {
    localMusicFolder = '~/Music';
    localDownloadLocation = '~/Downloads/Music';
    localPlaybackEngine = 'rodio';
    localSearchSources = { youtube: true, soundcloud: true, local: true };
    localAudioQuality = 'high';
    localTheme = 'zen';
    localDensity = 'comfortable';
    localUiScale = 100;
    localSearchLanguage = '';
    localSearchRegion = '';
    localSearchSafeSearch = false;
    localSearchDateAfter = '';
    localSearchMusicOnly = false;
    localAccentColor = 'default';
    localArtworkSpin = true;
    localStartupView = 'player';
    localNavStyle = 'full';
    localShowNowPlayingBar = true;
    localUiSkin = 'studio';
    applyAppearance('comfortable', 100);
    applyAccent('default', get(currentTheme));
  }

  function closeModal() {
    applyAppearance(get(densityPreset), get(uiScale));
    applyAccent(get(accentColor), get(currentTheme));
    isSettingsOpen.set(false);
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!get(isSettingsOpen)) return;
    if (event.key === 'Escape') {
      closeModal();
      return;
    }
    if (event.key !== 'Tab' || !dialogEl) return;
    const items = Array.from(
      dialogEl.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])')
    ).filter((el) => !el.hasAttribute('disabled') && el.getClientRects().length > 0);
    if (items.length === 0) {
      event.preventDefault();
      dialogEl.focus();
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement;
    if (event.shiftKey) {
      if (active === dialogEl || active === first || !dialogEl.contains(active)) {
        event.preventDefault();
        last.focus();
      }
    } else if (active === dialogEl || active === last || !dialogEl.contains(active)) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if $isSettingsOpen}
<!-- Escape is handled globally; the backdrop only mirrors that close action. -->
<!-- svelte-ignore a11y-click-events-have-key-events a11y-no-static-element-interactions -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center p-4 sm:p-6 bg-black/60 backdrop-blur-sm"
  on:click|self={closeModal}
  transition:fade={{ duration: 200 }}
>
  <div
    bind:this={dialogEl}
    tabindex="-1"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    class="w-full max-w-5xl flex flex-col overflow-hidden outline-none bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-2xl shadow-2xl text-[var(--text-color)]"
    style="height: min(46rem, 90vh);"
    transition:fly={{ y: 20, duration: 300 }}
  >
    <!-- Header -->
    <div class="shrink-0 flex items-center justify-between p-4 sm:p-6 border-b border-[var(--border-color,#1e293b)]">
      <div class="flex items-center gap-3">
        <div class="p-2 rounded-lg bg-[var(--accent-faint)] text-[var(--accent-color)]">
          <svg class="w-6 h-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M12.22 2h-.44a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2v.44a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2v-.44a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2z" />
            <circle cx="12" cy="12" r="3" />
          </svg>
        </div>
        <h2 id="settings-title" class="text-xl font-bold">Settings</h2>
      </div>
      <button
        type="button"
        on:click={closeModal}
        aria-label="Close settings"
        class="p-2 hover:bg-[var(--bg-color)] rounded-full transition-colors"
      >
        <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M18 6L6 18M6 6l12 12" />
        </svg>
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 min-h-0 flex flex-col sm:flex-row overflow-hidden">
      <!-- Tabs -->
      <div class="w-full sm:w-56 shrink-0 flex flex-row sm:flex-col gap-1 p-2 sm:p-4 overflow-x-auto border-b sm:border-b-0 sm:border-r border-[var(--border-color,#1e293b)] bg-[var(--bg-color)]">
        <button
          type="button"
          on:click={() => currentTab = 'general'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all whitespace-nowrap shrink-0 justify-center sm:justify-start {currentTab === 'general' ? 'bg-[var(--accent-color)] text-[var(--accent-contrast)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          General
        </button>
        <button
          type="button"
          on:click={() => currentTab = 'playback'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all whitespace-nowrap shrink-0 justify-center sm:justify-start {currentTab === 'playback' ? 'bg-[var(--accent-color)] text-[var(--accent-contrast)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Playback
        </button>
        <button
          type="button"
          on:click={() => currentTab = 'appearance'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all whitespace-nowrap shrink-0 justify-center sm:justify-start {currentTab === 'appearance' ? 'bg-[var(--accent-color)] text-[var(--accent-contrast)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Appearance
        </button>
        <button
          type="button"
          on:click={() => currentTab = 'sources'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all whitespace-nowrap shrink-0 justify-center sm:justify-start {currentTab === 'sources' ? 'bg-[var(--accent-color)] text-[var(--accent-contrast)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Sources
        </button>
        <button
          type="button"
          on:click={() => currentTab = 'search'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all whitespace-nowrap shrink-0 justify-center sm:justify-start {currentTab === 'search' ? 'bg-[var(--accent-color)] text-[var(--accent-contrast)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Search
        </button>
      </div>

      <!-- Tab Content -->
      <div class="flex-1 min-w-0 min-h-0 overflow-y-auto p-6 sm:p-8 bg-[var(--panel-bg)]">
        {#if currentTab === 'general'}
          <div class="space-y-6" in:fade>
            <div class="grid gap-5 lg:grid-cols-2">
              <div class="min-w-0">
                <label for="settings-music-folder" class="block text-sm font-semibold mb-2 opacity-80">Music Library Folder</label>
                <div class="flex gap-2">
                  <input
                    id="settings-music-folder"
                    type="text"
                    bind:value={localMusicFolder}
                    class="flex-1 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                  />
                  <button
                    type="button"
                    on:click={() => browseFolder('music')}
                    class="shrink-0 px-4 py-2 bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-lg text-sm hover:border-[var(--accent-color)] transition-all font-medium"
                  >
                    Browse
                  </button>
                </div>
                <p class="mt-1 text-[10px] opacity-50">Folder to scan for local music files.</p>
              </div>

              <div class="min-w-0">
                <label for="settings-download-location" class="block text-sm font-semibold mb-2 opacity-80">Download Location</label>
                <div class="flex gap-2">
                  <input
                    id="settings-download-location"
                    type="text"
                    bind:value={localDownloadLocation}
                    class="flex-1 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                  />
                  <button
                    type="button"
                    on:click={() => browseFolder('download')}
                    class="shrink-0 px-4 py-2 bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-lg text-sm hover:border-[var(--accent-color)] transition-all font-medium"
                  >
                    Browse
                  </button>
                </div>
                <p class="mt-1 text-[10px] opacity-50">Where downloaded tracks will be saved.</p>
              </div>
            </div>

            <div class="space-y-5 border-t border-[var(--border-color,#1e293b)] pt-6">
              <h3 class="text-sm font-semibold opacity-80">Interface</h3>

              <div>
                <label for="settings-startup-view" class="block text-sm font-medium mb-2 opacity-80">Startup view</label>
                <select
                  id="settings-startup-view"
                  bind:value={localStartupView}
                  class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2.5 text-sm focus:border-[var(--accent-color)] outline-none appearance-none"
                >
                  {#each STARTUP_VIEWS as view}
                    <option value={view.id}>{view.label}</option>
                  {/each}
                </select>
                <p class="mt-1 text-xs opacity-50">View opened when the app launches.</p>
              </div>

              <div>
                <label for="settings-nav-style" class="block text-sm font-medium mb-2 opacity-80">Navigation style</label>
                <select
                  id="settings-nav-style"
                  bind:value={localNavStyle}
                  class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2.5 text-sm focus:border-[var(--accent-color)] outline-none appearance-none"
                >
                  {#each NAV_STYLES as style}
                    <option value={style.id}>{style.label}</option>
                  {/each}
                </select>
                <p class="mt-1 text-xs opacity-50">Icons only hides side-nav labels on desktop-width windows.</p>
              </div>

              <label class="flex items-center justify-between gap-4 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                <span class="min-w-0">
                  <span class="block text-sm font-medium">Show now playing bar</span>
                  <span class="block text-[10px] opacity-60 mt-0.5">Track info and controls along the bottom of every view.</span>
                </span>
                <input
                  type="checkbox"
                  bind:checked={localShowNowPlayingBar}
                  class="w-5 h-5 shrink-0 accent-[var(--accent-color)]"
                />
              </label>
            </div>
          </div>

        {:else if currentTab === 'playback'}
          <div class="space-y-6" in:fade>
            <div>
              <span class="block text-sm font-semibold mb-3 opacity-80">Playback Engine</span>
              <div class="grid gap-3 md:grid-cols-2">
                <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localPlaybackEngine} value="rodio" class="accent-[var(--accent-color)] w-4 h-4 shrink-0" />
                  <div class="min-w-0">
                    <span class="block text-sm font-bold">Rodio (Recommended)</span>
                    <span class="block text-[10px] opacity-60">Stable, cross-platform audio engine.</span>
                  </div>
                </label>
                <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localPlaybackEngine} value="cpal" class="accent-[var(--accent-color)] w-4 h-4 shrink-0" />
                  <div class="min-w-0">
                    <span class="block text-sm font-bold">CPAL (Experimental)</span>
                    <span class="block text-[10px] opacity-60">Lower latency, direct hardware access.</span>
                  </div>
                </label>
              </div>
            </div>

            <div>
              <label for="settings-audio-quality" class="block text-sm font-semibold mb-3 opacity-80">Audio Quality</label>
              <select
                id="settings-audio-quality"
                bind:value={localAudioQuality}
                class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-3 text-sm focus:border-[var(--accent-color)] outline-none appearance-none"
              >
                <option value="low">Low (64kbps - Data Saver)</option>
                <option value="normal">Normal (128kbps)</option>
                <option value="high">High (320kbps - Standard)</option>
                <option value="lossless">Lossless (FLAC/WAV - Highest)</option>
              </select>
            </div>
          </div>

        {:else if currentTab === 'appearance'}
          <div class="space-y-6" in:fade>
            <div>
              <span class="block text-sm font-semibold mb-3 opacity-80">Interface style</span>
              <div class="grid gap-3 md:grid-cols-2" role="group" aria-label="Interface style">
                {#each UI_SKINS as skin}
                  <button
                    type="button"
                    on:click={() => localUiSkin = skin.id}
                    aria-pressed={localUiSkin === skin.id}
                    class="flex items-start gap-3 p-4 min-w-0 text-left rounded-xl border-2 transition-all {localUiSkin === skin.id ? 'border-[var(--accent-color)] bg-[var(--accent-faint)]' : 'border-[var(--border-color,#1e293b)] bg-[var(--bg-color)] hover:border-[var(--accent-color)]'}"
                  >
                    <span class="min-w-0 flex-1">
                      <span class="block text-sm font-bold">{skin.label}</span>
                      <span class="block text-[10px] opacity-60 mt-0.5">{skin.description}</span>
                    </span>
                    {#if localUiSkin === skin.id}
                      <span class="shrink-0 bg-[var(--accent-color)] text-[var(--accent-contrast)] rounded-full p-0.5 shadow-sm" in:scale>
                        <svg class="w-3 h-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3">
                          <path d="M20 6L9 17l-5-5" />
                        </svg>
                      </span>
                    {/if}
                  </button>
                {/each}
              </div>
              <p class="mt-1 text-[10px] opacity-50">Applies after saving.</p>
            </div>

            <div>
              <span class="block text-sm font-semibold mb-3 opacity-80">Choose Theme</span>
              <div class="grid grid-cols-3 lg:grid-cols-5 gap-3">
                {#each themes as theme}
                  <button
                    type="button"
                    on:click={() => localTheme = theme.id}
                    aria-pressed={localTheme === theme.id}
                    class="group relative flex flex-col gap-2 p-2 rounded-xl border-2 transition-all {localTheme === theme.id ? 'border-[var(--accent-color)] bg-[var(--accent-faint)]' : 'border-transparent hover:bg-[var(--bg-color)]'}"
                  >
                    <div
                      class="w-full aspect-video rounded-lg shadow-inner flex flex-col overflow-hidden"
                      style="background: {theme.colors[0]}"
                    >
                      <div class="h-1/3 w-full bg-white/5 border-b border-white/10 flex items-center px-2">
                         <div class="w-2 h-2 rounded-full mr-1" style="background: {theme.colors[1]}"></div>
                         <div class="w-8 h-1 rounded bg-white/10"></div>
                      </div>
                      <div class="flex-1 flex items-center justify-center">
                         <div class="w-8 h-8 rounded-full flex items-center justify-center" style="background: {theme.colors[1]}">
                           <div class="w-0 h-0 border-t-[4px] border-t-transparent border-l-[6px] border-l-white border-b-[4px] border-b-transparent ml-0.5"></div>
                         </div>
                      </div>
                    </div>
                    <span class="text-xs font-medium text-center">{theme.label}</span>
                    {#if localTheme === theme.id}
                      <div class="absolute top-1 right-1 bg-[var(--accent-color)] text-[var(--accent-contrast)] rounded-full p-0.5 shadow-sm" in:scale>
                        <svg class="w-3 h-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3">
                          <path d="M20 6L9 17l-5-5" />
                        </svg>
                      </div>
                    {/if}
                  </button>
                {/each}
              </div>
            </div>

            <div>
              <span class="block text-sm font-semibold mb-3 opacity-80">Accent Color</span>
              <div class="flex flex-wrap gap-3" role="group" aria-label="Accent color">
                <button
                  type="button"
                  on:click={() => handleAccent('default')}
                  aria-pressed={localAccentColor === 'default'}
                  aria-label="Theme accent"
                  title="Theme accent"
                  class="flex flex-col items-center gap-1.5 p-1 rounded-lg transition-all focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-color)]"
                >
                  <span
                    class="relative flex items-center justify-center w-9 h-9 rounded-full border-2 transition-all {localAccentColor === 'default' ? 'border-[var(--accent-color)] ring-2 ring-[var(--accent-color)] ring-offset-2 ring-offset-[var(--panel-bg)]' : 'border-[var(--border-color,#1e293b)] hover:border-[var(--accent-color)]'}"
                    style="background: {themeAccent}"
                  >
                    {#if localAccentColor === 'default'}
                      <span class="absolute -top-1 -right-1 w-4 h-4 rounded-full flex items-center justify-center bg-[var(--accent-color)] text-[var(--accent-contrast)] shadow-sm" in:scale>
                        <svg class="w-2.5 h-2.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3">
                          <path d="M20 6L9 17l-5-5" />
                        </svg>
                      </span>
                    {/if}
                  </span>
                  <span class="text-[10px] font-medium {localAccentColor === 'default' ? 'text-[var(--accent-color)]' : 'opacity-70'}">Theme</span>
                </button>

                {#each ACCENT_COLORS as accent}
                  <button
                    type="button"
                    on:click={() => handleAccent(accent.id)}
                    aria-pressed={localAccentColor === accent.id}
                    aria-label={accent.label}
                    title={accent.label}
                    class="flex flex-col items-center gap-1.5 p-1 rounded-lg transition-all focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-color)]"
                  >
                    <span
                      class="relative flex items-center justify-center w-9 h-9 rounded-full border-2 transition-all {localAccentColor === accent.id ? 'border-[var(--accent-color)] ring-2 ring-[var(--accent-color)] ring-offset-2 ring-offset-[var(--panel-bg)]' : 'border-[var(--border-color,#1e293b)] hover:border-[var(--accent-color)]'}"
                      style="background: {accent.swatch}"
                    >
                      {#if localAccentColor === accent.id}
                        <span class="absolute -top-1 -right-1 w-4 h-4 rounded-full flex items-center justify-center bg-[var(--accent-color)] text-[var(--accent-contrast)] shadow-sm" in:scale>
                          <svg class="w-2.5 h-2.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3">
                            <path d="M20 6L9 17l-5-5" />
                          </svg>
                        </span>
                      {/if}
                    </span>
                    <span class="text-[10px] font-medium {localAccentColor === accent.id ? 'text-[var(--accent-color)]' : 'opacity-70'}">{accent.label}</span>
                  </button>
                {/each}
              </div>
            </div>

            <div>
              <span class="block text-sm font-semibold mb-3 opacity-80">Density</span>
              <div class="grid gap-3 md:grid-cols-3">
                <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="compact" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4 shrink-0" />
                  <div class="min-w-0">
                    <span class="block text-sm font-bold">Compact</span>
                    <span class="block text-[10px] opacity-60">More songs on screen (original sizing)</span>
                  </div>
                </label>
                <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="comfortable" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4 shrink-0" />
                  <div class="min-w-0">
                    <span class="block text-sm font-bold">Comfortable</span>
                    <span class="block text-[10px] opacity-60">Roomier rows and controls (default)</span>
                  </div>
                </label>
                <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="spacious" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4 shrink-0" />
                  <div class="min-w-0">
                    <span class="block text-sm font-bold">Spacious</span>
                    <span class="block text-[10px] opacity-60">Largest targets, fewer per screen</span>
                  </div>
                </label>
              </div>
            </div>

            <div>
              <label for="settings-ui-scale" class="block text-sm font-semibold mb-3 opacity-80">UI Scale</label>
              <div class="flex items-center gap-3">
                <input id="settings-ui-scale" type="range" min="90" max="125" step="5" bind:value={localUiScale} on:input={() => applyAppearance(localDensity, localUiScale)} class="flex-1 min-w-0 accent-[var(--accent-color)]" />
                <span class="text-sm font-medium w-12 text-right">{localUiScale}%</span>
              </div>
              <p class="mt-1 text-[10px] opacity-50">100% is the default size. Applies immediately.</p>
            </div>

            <label class="flex items-center justify-between gap-4 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
              <span class="min-w-0">
                <span class="block text-sm font-medium">Spin artwork while playing</span>
                <span class="block text-[10px] opacity-60 mt-0.5">Show a rotating groove ring over the artwork while a track plays.</span>
              </span>
              <input
                type="checkbox"
                bind:checked={localArtworkSpin}
                class="w-5 h-5 shrink-0 accent-[var(--accent-color)]"
              />
            </label>
          </div>

        {:else if currentTab === 'sources'}
          <div class="space-y-4" in:fade>
            <span class="block text-sm font-semibold opacity-80">Search Sources</span>
            <div class="grid gap-3 md:grid-cols-3">
              <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <span class="w-8 h-8 shrink-0 bg-red-500/10 text-red-500 rounded flex items-center justify-center">
                  <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M19.615 3.184c-3.604-.246-11.631-.245-15.23 0-3.897.266-4.356 2.62-4.385 8.816.029 6.185.484 8.549 4.385 8.816 3.6.245 11.626.246 15.23 0 3.897-.266 4.356-2.62 4.385-8.816-.029-6.185-.484-8.549-4.385-8.816zm-10.615 12.816v-8l8 3.993-8 4.007z"/></svg>
                </span>
                <span class="flex-1 min-w-0 text-sm font-medium leading-tight">YouTube Music</span>
                <input type="checkbox" bind:checked={localSearchSources.youtube} class="w-5 h-5 shrink-0 accent-[var(--accent-color)]" />
              </label>

              <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <span class="w-8 h-8 shrink-0 bg-orange-500/10 text-orange-500 rounded flex items-center justify-center">
                  <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M12 0C5.373 0 0 5.373 0 12s5.373 12 12 12 12-5.373 12-12S18.627 0 12 0zm5.174 14.12c-.113.385-.436.634-.823.634-.112 0-.226-.022-.338-.07-.384-.165-.568-.61-.403-.994.484-1.127.42-2.316-.182-3.32-.47-.783-1.3-1.254-2.22-1.254-1.393 0-2.527 1.134-2.527 2.527 0 .424-.344.768-.768.768-.424 0-.768-.344-.768-.768 0-2.24 1.822-4.062 4.062-4.062 1.483 0 2.822.766 3.58 2.046.88 1.482.973 3.23.25 4.913z"/></svg>
                </span>
                <span class="flex-1 min-w-0 text-sm font-medium leading-tight">SoundCloud</span>
                <input type="checkbox" bind:checked={localSearchSources.soundcloud} class="w-5 h-5 shrink-0 accent-[var(--accent-color)]" />
              </label>

              <label class="flex items-center gap-3 p-4 min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <span class="w-8 h-8 shrink-0 bg-[var(--accent-faint)] text-[var(--accent-color)] rounded flex items-center justify-center">
                  <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
                    <polyline points="9 22 9 12 15 12 15 22" />
                  </svg>
                </span>
                <span class="flex-1 min-w-0 text-sm font-medium leading-tight">Local Library</span>
                <input type="checkbox" bind:checked={localSearchSources.local} class="w-5 h-5 shrink-0 accent-[var(--accent-color)]" />
              </label>
            </div>
          </div>
        {:else if currentTab === 'search'}
          <div class="space-y-4" in:fade>
            <div>
              <span class="block text-sm font-semibold opacity-80">Advanced Search Options</span>
              <p class="text-xs opacity-50 mt-1">These tune the yt-dlp query when you search. Best-effort — some sites ignore them.</p>
            </div>

            <div class="grid gap-4 md:grid-cols-2">
              <div class="min-w-0">
                <label for="settings-search-language" class="block text-sm font-medium mb-1 opacity-80">Search language (e.g. en, es)</label>
                <input
                  id="settings-search-language"
                  type="text"
                  bind:value={localSearchLanguage}
                  placeholder="en"
                  class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                />
              </div>
              <div class="min-w-0">
                <label for="settings-search-region" class="block text-sm font-medium mb-1 opacity-80">Region code (e.g. US, GB)</label>
                <input
                  id="settings-search-region"
                  type="text"
                  bind:value={localSearchRegion}
                  placeholder="US"
                  class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                />
              </div>
            </div>

            <div>
              <label for="settings-search-date-after" class="block text-sm font-medium mb-1 opacity-80">Uploaded after (YYYYMMDD)</label>
              <input
                id="settings-search-date-after"
                type="text"
                bind:value={localSearchDateAfter}
                placeholder="20200101"
                class="w-full min-w-0 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
              />
            </div>

            <label class="flex items-center justify-between gap-4 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
              <span class="text-sm font-medium min-w-0">Restrict to age-appropriate results</span>
              <input type="checkbox" bind:checked={localSearchSafeSearch} class="w-5 h-5 shrink-0 accent-[var(--accent-color)]" />
            </label>
            <label class="flex items-center justify-between gap-4 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
              <span class="text-sm font-medium min-w-0">Music results only (length filter)</span>
              <input type="checkbox" bind:checked={localSearchMusicOnly} class="w-5 h-5 shrink-0 accent-[var(--accent-color)]" />
            </label>
          </div>
        {/if}
      </div>
    </div>

    <!-- Footer -->
    <div class="shrink-0 p-4 sm:p-6 border-t border-[var(--border-color,#1e293b)] bg-[var(--bg-color)] flex flex-wrap items-center justify-between gap-3">
      <button
        type="button"
        on:click={handleReset}
        class="text-sm text-red-500 hover:text-red-400 font-medium transition-colors"
      >
        Reset Defaults
      </button>
      <div class="flex gap-3">
        <button
          type="button"
          on:click={closeModal}
          class="px-4 sm:px-6 py-2 rounded-lg border border-[var(--border-color,#1e293b)] hover:bg-[var(--panel-bg)] transition-all text-sm font-medium"
        >
          Cancel
        </button>
        <button
          type="button"
          on:click={handleSave}
          class="px-5 sm:px-8 py-2 rounded-lg bg-[var(--accent-color)] text-[var(--accent-contrast)] hover:brightness-110 active:scale-95 transition-all text-sm font-bold shadow-lg"
        >
          Save Changes
        </button>
      </div>
    </div>
  </div>
</div>
{/if}

<style>
  input[type='checkbox']:checked {
    background-color: var(--accent-color);
  }

  select {
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' fill='none' viewBox='0 0 24 24' stroke='currentColor'%3E%3Cpath stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='M19 9l-7 7-7-7'%3E%3C/path%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 1rem center;
    background-size: 1rem;
  }
</style>
