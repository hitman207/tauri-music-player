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
    saveSettings,
    type Theme
  } from '../stores/playerStore';
  import { onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { fade, fly, scale } from 'svelte/transition';
  import { loadTheme } from '../lib/theme';
  import { applyAppearance, type DensityPreset } from '../lib/appearance';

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

  onMount(() => {
    // Initialize local state from stores
    musicFolder.subscribe(v => localMusicFolder = v)();
    downloadLocation.subscribe(v => localDownloadLocation = v)();
    playbackEngine.subscribe(v => localPlaybackEngine = v)();
    searchSources.subscribe(v => localSearchSources = { ...v })();
    audioQuality.subscribe(v => localAudioQuality = v)();
    currentTheme.subscribe(v => localTheme = v)();
    densityPreset.subscribe(v => localDensity = v)();
    uiScale.subscribe(v => localUiScale = v)();
    searchLanguage.subscribe(v => localSearchLanguage = v)();
    searchRegion.subscribe(v => localSearchRegion = v)();
    searchSafeSearch.subscribe(v => localSearchSafeSearch = v)();
    searchDateAfter.subscribe(v => localSearchDateAfter = v)();
    searchMusicOnly.subscribe(v => localSearchMusicOnly = v)();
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
      searchMusicOnly: localSearchMusicOnly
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
    applyAppearance(localDensity, localUiScale);
  }

  function closeModal() {
    applyAppearance(get(densityPreset), get(uiScale));
    isSettingsOpen.set(false);
  }
</script>

{#if $isSettingsOpen}
<div
  class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm"
  on:click|self={closeModal}
  transition:fade={{ duration: 200 }}
>
  <div
    class="w-full max-w-2xl max-h-[80vh] overflow-hidden bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-2xl shadow-2xl flex flex-col text-[var(--text-color)]"
    transition:fly={{ y: 20, duration: 300 }}
  >
    <!-- Header -->
    <div class="flex items-center justify-between p-6 border-b border-[var(--border-color,#1e293b)]">
      <div class="flex items-center gap-3">
        <div class="p-2 rounded-lg bg-[var(--accent-faint)] text-[var(--accent-color)]">
          <svg class="w-6 h-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M12.22 2h-.44a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2a2 2 0 0 1-2 2a2 2 0 0 0-2 2v.44a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2a2 2 0 0 1 2 2a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2a2 2 0 0 1 2-2a2 2 0 0 0 2-2v-.44a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2a2 2 0 0 1-2-2a2 2 0 0 0-2-2z" />
            <circle cx="12" cy="12" r="3" />
          </svg>
        </div>
        <h2 class="text-xl font-bold">Settings</h2>
      </div>
      <button on:click={closeModal} class="p-2 hover:bg-[var(--bg-color)] rounded-full transition-colors">
        <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M18 6L6 18M6 6l12 12" />
        </svg>
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 flex overflow-hidden">
      <!-- Tabs -->
      <div class="w-48 border-r border-[var(--border-color,#1e293b)] bg-[var(--bg-color)] p-4 flex flex-col gap-2">
        <button
          on:click={() => currentTab = 'general'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all {currentTab === 'general' ? 'bg-[var(--accent-color)] text-[var(--bg-color)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          General
        </button>
        <button
          on:click={() => currentTab = 'playback'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all {currentTab === 'playback' ? 'bg-[var(--accent-color)] text-[var(--bg-color)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Playback
        </button>
        <button
          on:click={() => currentTab = 'appearance'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all {currentTab === 'appearance' ? 'bg-[var(--accent-color)] text-[var(--bg-color)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Appearance
        </button>
        <button
          on:click={() => currentTab = 'sources'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all {currentTab === 'sources' ? 'bg-[var(--accent-color)] text-[var(--bg-color)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Sources
        </button>
        <button
          on:click={() => currentTab = 'search'}
          class="flex items-center gap-3 px-4 py-2.5 rounded-lg text-sm transition-all {currentTab === 'search' ? 'bg-[var(--accent-color)] text-[var(--bg-color)] font-bold shadow-md' : 'hover:bg-[var(--accent-faint)]'}"
        >
          Search
        </button>
      </div>

      <!-- Tab Content -->
      <div class="flex-1 p-6 overflow-y-auto bg-[var(--panel-bg)]">
        {#if currentTab === 'general'}
          <div class="space-y-6" in:fade>
            <div>
              <label class="block text-sm font-semibold mb-2 opacity-80">Music Library Folder</label>
              <div class="flex gap-2">
                <input
                  type="text"
                  bind:value={localMusicFolder}
                  class="flex-1 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                />
                <button
                  on:click={() => browseFolder('music')}
                  class="px-4 py-2 bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-lg text-sm hover:border-[var(--accent-color)] transition-all font-medium"
                >
                  Browse
                </button>
              </div>
              <p class="mt-1 text-[10px] opacity-50">Folder to scan for local music files.</p>
            </div>

            <div>
              <label class="block text-sm font-semibold mb-2 opacity-80">Download Location</label>
              <div class="flex gap-2">
                <input
                  type="text"
                  bind:value={localDownloadLocation}
                  class="flex-1 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none"
                />
                <button
                  on:click={() => browseFolder('download')}
                  class="px-4 py-2 bg-[var(--panel-bg)] border border-[var(--border-color,#1e293b)] rounded-lg text-sm hover:border-[var(--accent-color)] transition-all font-medium"
                >
                  Browse
                </button>
              </div>
              <p class="mt-1 text-[10px] opacity-50">Where downloaded tracks will be saved.</p>
            </div>
          </div>

        {:else if currentTab === 'playback'}
          <div class="space-y-6" in:fade>
            <div>
              <label class="block text-sm font-semibold mb-3 opacity-80">Playback Engine</label>
              <div class="flex gap-4">
                <label class="flex-1 flex items-center gap-3 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localPlaybackEngine} value="rodio" class="accent-[var(--accent-color)] w-4 h-4" />
                  <div>
                    <span class="block text-sm font-bold">Rodio (Recommended)</span>
                    <span class="block text-[10px] opacity-60">Stable, cross-platform audio engine.</span>
                  </div>
                </label>
                <label class="flex-1 flex items-center gap-3 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localPlaybackEngine} value="cpal" class="accent-[var(--accent-color)] w-4 h-4" />
                  <div>
                    <span class="block text-sm font-bold">CPAL (Experimental)</span>
                    <span class="block text-[10px] opacity-60">Lower latency, direct hardware access.</span>
                  </div>
                </label>
              </div>
            </div>

            <div>
              <label class="block text-sm font-semibold mb-3 opacity-80">Audio Quality</label>
              <select
                bind:value={localAudioQuality}
                class="w-full bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-3 text-sm focus:border-[var(--accent-color)] outline-none appearance-none"
              >
                <option value="low">Low (64kbps - Data Saver)</option>
                <option value="normal">Normal (128kbps)</option>
                <option value="high">High (320kbps - Standard)</option>
                <option value="lossless">Lossless (FLAC/WAV - Highest)</option>
              </select>
            </div>
          </div>

        {:else if currentTab === 'appearance'}
          <div class="space-y-4" in:fade>
            <label class="block text-sm font-semibold opacity-80">Choose Theme</label>
            <div class="grid grid-cols-3 gap-3">
              {#each themes as theme}
                <button
                  on:click={() => localTheme = theme.id}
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
                    <div class="absolute top-1 right-1 bg-[var(--accent-color)] text-[var(--bg-color)] rounded-full p-0.5 shadow-sm" in:scale>
                      <svg class="w-3 h-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3">
                        <path d="M20 6L9 17l-5-5" />
                      </svg>
                    </div>
                  {/if}
                </button>
              {/each}
            </div>

            <div>
              <label class="block text-sm font-semibold mb-3 opacity-80">Density</label>
              <div class="flex flex-col gap-3">
                <label class="flex-1 flex items-center gap-3 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="compact" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4" />
                  <div>
                    <span class="block text-sm font-bold">Compact</span>
                    <span class="block text-[10px] opacity-60">More songs on screen (original sizing)</span>
                  </div>
                </label>
                <label class="flex-1 flex items-center gap-3 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="comfortable" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4" />
                  <div>
                    <span class="block text-sm font-bold">Comfortable</span>
                    <span class="block text-[10px] opacity-60">Roomier rows and controls (default)</span>
                  </div>
                </label>
                <label class="flex-1 flex items-center gap-3 p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-color)] transition-all">
                  <input type="radio" bind:group={localDensity} value="spacious" on:change={() => applyAppearance(localDensity, localUiScale)} class="accent-[var(--accent-color)] w-4 h-4" />
                  <div>
                    <span class="block text-sm font-bold">Spacious</span>
                    <span class="block text-[10px] opacity-60">Largest targets, fewer per screen</span>
                  </div>
                </label>
              </div>
            </div>

            <div>
              <label class="block text-sm font-semibold mb-3 opacity-80">UI Scale</label>
              <div class="flex items-center gap-3">
                <input type="range" min="90" max="125" step="5" bind:value={localUiScale} on:input={() => applyAppearance(localDensity, localUiScale)} class="flex-1 accent-[var(--accent-color)]" />
                <span class="text-sm font-medium w-12 text-right">{localUiScale}%</span>
              </div>
              <p class="mt-1 text-[10px] opacity-50">100% is the default size. Applies immediately.</p>
            </div>
          </div>

        {:else if currentTab === 'sources'}
          <div class="space-y-4" in:fade>
            <label class="block text-sm font-semibold opacity-80">Search Sources</label>
            <div class="space-y-2">
              <label class="flex items-center justify-between p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <div class="flex items-center gap-3">
                  <div class="w-8 h-8 bg-red-500/10 text-red-500 rounded flex items-center justify-center">
                    <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M19.615 3.184c-3.604-.246-11.631-.245-15.23 0-3.897.266-4.356 2.62-4.385 8.816.029 6.185.484 8.549 4.385 8.816 3.6.245 11.626.246 15.23 0 3.897-.266 4.356-2.62 4.385-8.816-.029-6.185-.484-8.549-4.385-8.816zm-10.615 12.816v-8l8 3.993-8 4.007z"/></svg>
                  </div>
                  <span class="text-sm font-medium">YouTube Music</span>
                </div>
                <input type="checkbox" bind:checked={localSearchSources.youtube} class="w-5 h-5 accent-[var(--accent-color)]" />
              </label>

              <label class="flex items-center justify-between p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <div class="flex items-center gap-3">
                  <div class="w-8 h-8 bg-orange-500/10 text-orange-500 rounded flex items-center justify-center">
                    <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M12 0C5.373 0 0 5.373 0 12s5.373 12 12 12 12-5.373 12-12S18.627 0 12 0zm5.174 14.12c-.113.385-.436.634-.823.634-.112 0-.226-.022-.338-.07-.384-.165-.568-.61-.403-.994.484-1.127.42-2.316-.182-3.32-.47-.783-1.3-1.254-2.22-1.254-1.393 0-2.527 1.134-2.527 2.527 0 .424-.344.768-.768.768-.424 0-.768-.344-.768-.768 0-2.24 1.822-4.062 4.062-4.062 1.483 0 2.822.766 3.58 2.046.88 1.482.973 3.23.25 4.913z"/></svg>
                  </div>
                  <span class="text-sm font-medium">SoundCloud</span>
                </div>
                <input type="checkbox" bind:checked={localSearchSources.soundcloud} class="w-5 h-5 accent-[var(--accent-color)]" />
              </label>

              <label class="flex items-center justify-between p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
                <div class="flex items-center gap-3">
                  <div class="w-8 h-8 bg-[var(--accent-faint)] text-[var(--accent-color)] rounded flex items-center justify-center">
                    <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
                      <polyline points="9 22 9 12 15 12 15 22" />
                    </svg>
                  </div>
                  <span class="text-sm font-medium">Local Library</span>
                </div>
                <input type="checkbox" bind:checked={localSearchSources.local} class="w-5 h-5 accent-[var(--accent-color)]" />
              </label>
            </div>
          </div>
        {:else if currentTab === 'search'}
          <div class="space-y-4" in:fade>
            <label class="block text-sm font-semibold opacity-80">Advanced Search Options</label>
            <p class="text-xs opacity-50 -mt-2">These tune the yt-dlp query when you search. Best-effort — some sites ignore them.</p>

            <div>
              <label class="block text-sm font-medium mb-1 opacity-80">Search language (e.g. en, es)</label>
              <input type="text" bind:value={localSearchLanguage} placeholder="en" class="w-full bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none" />
            </div>
            <div>
              <label class="block text-sm font-medium mb-1 opacity-80">Region code (e.g. US, GB)</label>
              <input type="text" bind:value={localSearchRegion} placeholder="US" class="w-full bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none" />
            </div>
            <div>
              <label class="block text-sm font-medium mb-1 opacity-80">Uploaded after (YYYYMMDD)</label>
              <input type="text" bind:value={localSearchDateAfter} placeholder="20200101" class="w-full bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-lg px-4 py-2 text-sm focus:border-[var(--accent-color)] outline-none" />
            </div>
            <label class="flex items-center justify-between p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
              <span class="text-sm font-medium">Restrict to age-appropriate results</span>
              <input type="checkbox" bind:checked={localSearchSafeSearch} class="w-5 h-5 accent-[var(--accent-color)]" />
            </label>
            <label class="flex items-center justify-between p-4 bg-[var(--bg-color)] border border-[var(--border-color,#1e293b)] rounded-xl cursor-pointer hover:border-[var(--accent-faint)] transition-all">
              <span class="text-sm font-medium">Music results only (length filter)</span>
              <input type="checkbox" bind:checked={localSearchMusicOnly} class="w-5 h-5 accent-[var(--accent-color)]" />
            </label>
          </div>
        {/if}
      </div>
    </div>

    <!-- Footer -->
    <div class="p-6 border-t border-[var(--border-color,#1e293b)] bg-[var(--bg-color)] flex items-center justify-between">
      <button
        on:click={handleReset}
        class="text-sm text-red-500 hover:text-red-400 font-medium transition-colors"
      >
        Reset Defaults
      </button>
      <div class="flex gap-3">
        <button
          on:click={closeModal}
          class="px-6 py-2 rounded-lg border border-[var(--border-color,#1e293b)] hover:bg-[var(--panel-bg)] transition-all text-sm font-medium"
        >
          Cancel
        </button>
        <button
          on:click={handleSave}
          class="px-8 py-2 rounded-lg bg-[var(--accent-color)] text-[var(--bg-color)] hover:brightness-110 active:scale-95 transition-all text-sm font-bold shadow-lg"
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
