<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { currentTrack, isPlaying, formattedCurrentTime, formattedDuration, progress, activeTab } from '../stores/playerStore';
  import { importTracks, refreshLibrary, setActiveSection, songToTrack } from '../stores/libraryStore';
  import type { Song } from '../commands/library';
  import PlayerControls from './PlayerControls.svelte';

  let isUploading = false;
  let uploadMessage = '';
  let uploadError = '';

  const AUDIO_EXT = /\.(mp3|flac|wav|ogg|m4a|aac|opus)$/i;

  async function handleUploadFromComputer(): Promise<void> {
    if (isUploading) return;
    uploadMessage = '';
    uploadError = '';
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        multiple: true,
        directory: false,
        title: 'Select audio files to upload',
        filters: [
          { name: 'Audio files', extensions: ['mp3', 'flac', 'wav', 'ogg', 'm4a', 'aac', 'opus'] },
        ],
      });
      if (!selected) return;
      const paths = (Array.isArray(selected) ? selected : [selected]).filter(
        (p): p is string => typeof p === 'string',
      );
      const audio = paths.filter(p => AUDIO_EXT.test(p));
      if (audio.length === 0) {
        uploadError = 'No audio files selected.';
        return;
      }
      isUploading = true;
      const songs = await invoke<Song[]>('import_files', { paths: audio });
      importTracks(songs.map(songToTrack));
      setActiveSection('downloads');
      uploadMessage =
        songs.length > 0
          ? `Added ${songs.length} song${songs.length === 1 ? '' : 's'} to your library.`
          : 'No new songs were added — those files may already be in your library.';
      await refreshLibrary();
      activeTab.set('library');
    } catch (err) {
      console.error('Upload from computer failed:', err);
      uploadError = `Upload failed: ${String(err)}`;
    } finally {
      isUploading = false;
    }
  }
</script>

<div class="player-view">
  <div class="now-playing-container">
    <div class="artwork-wrapper">
      {#if $currentTrack?.artwork}
        <img src={$currentTrack.artwork} alt={$currentTrack.title} class="artwork" />
      {:else}
        <div class="artwork-placeholder">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" class="music-icon">
            <path d="M9 18V5l12-2v13"></path>
            <circle cx="6" cy="18" r="3"></circle>
            <circle cx="18" cy="16" r="3"></circle>
          </svg>
        </div>
      {/if}
      {#if $isPlaying}
        <div class="vinyl-grooves"></div>
      {/if}
    </div>

    <div class="player-side">
      <div class="track-details">
        <h2 class="track-title">{$currentTrack?.title || 'No Track Playing'}</h2>
        <p class="track-artist">{$currentTrack?.artist || 'Select a song from your library or search'}</p>
        {#if $currentTrack?.album}
          <p class="track-album">{$currentTrack.album}</p>
        {/if}
      </div>

      <div class="upload-section">
        <button
          class="btn primary"
          on:click={handleUploadFromComputer}
          disabled={isUploading}
          aria-label="Upload audio files from your computer"
        >
          {isUploading ? 'Uploading…' : '⬆ Upload from Computer'}
        </button>
        {#if uploadMessage}
          <p class="upload-status ok" role="status">{uploadMessage}</p>
        {:else if uploadError}
          <p class="upload-status error" role="alert">{uploadError}</p>
        {/if}
      </div>

      <div class="controls-wrapper">
        <PlayerControls />
      </div>
    </div>
  </div>
</div>

<style>
  .player-view {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    box-sizing: border-box;
    width: 100%;
    padding: min(var(--space-5), 3vh) var(--space-5);
  }

  .now-playing-container {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    max-width: 600px;
    max-height: 100%;
    min-height: 0;
    width: 100%;
    gap: min(var(--space-5), 3vh);
  }

  /* Column mode: transparent wrapper, so the container's flex column (and
     its gap) governs details/upload/controls exactly as before. Wide row
     mode below turns this into the right-hand column. */
  .player-side {
    display: contents;
  }

  .artwork-wrapper {
    position: relative;
    width: max(120px, min(var(--artwork-size), 32vh));
    height: max(120px, min(var(--artwork-size), 32vh));
    flex-shrink: 1;
    min-width: 0;
    min-height: 0;
    border-radius: 16px;
    overflow: hidden;
    box-shadow: 0 12px 36px rgba(0, 0, 0, 0.4);
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
  }

  .artwork {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .artwork-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-color);
    color: var(--text-color);
    opacity: 0.5;
  }

  .music-icon {
    width: 80px;
    height: 80px;
  }

  .vinyl-grooves {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px dashed rgba(255, 255, 255, 0.1);
    animation: spin 20s linear infinite;
    pointer-events: none;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .track-details {
    text-align: center;
    width: 100%;
    flex-shrink: 0;
  }

  .track-title {
    font-size: 1.75rem;
    font-weight: 600;
    color: var(--text-color);
    margin: 0 0 0.5rem 0;
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-artist {
    font-size: 1.1rem;
    color: var(--text-color);
    opacity: 0.8;
    margin: 0 0 0.25rem 0;
  }

  .track-album {
    font-size: 0.9rem;
    color: var(--text-color);
    opacity: 0.6;
    margin: 0;
  }

  .upload-section {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    flex-shrink: 0;
  }

  .btn {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    background: transparent;
    color: var(--text-color);
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
    transition: background 0.15s ease, transform 0.1s ease, border-color 0.15s ease;
  }

  .btn:hover:not(:disabled) {
    border-color: var(--accent-color, #4f8cff);
    background: color-mix(in srgb, var(--accent-color, #4f8cff) 12%, transparent);
  }

  .btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .btn.primary {
    background: var(--accent-color, #4f8cff);
    border-color: var(--accent-color, #4f8cff);
    color: var(--bg-color, #12141a);
    font-weight: 600;
  }

  .btn.primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent-color, #4f8cff) 85%, white);
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .upload-status {
    margin: 0;
    font-size: 0.85rem;
    text-align: center;
    color: var(--text-color);
    opacity: 0.8;
  }

  .upload-status.ok {
    color: #22c55e;
    opacity: 1;
  }

  .upload-status.error {
    color: #ef4444;
    opacity: 1;
  }

  .controls-wrapper {
    width: 100%;
    flex-shrink: 0;
  }

  /* Short windows: tighten padding/gaps and shrink the (column-mode)
     artwork so the whole stack fits the content area without scrolling.
     Placed before the wide/narrow queries below, which override the
     parts that apply to them (row-mode artwork/gaps win over these). */
  @media (max-height: 760px) {
    .player-view {
      padding: var(--space-3) var(--space-4);
    }
    .now-playing-container {
      gap: var(--space-2);
    }
    .artwork-wrapper {
      width: max(120px, min(var(--artwork-size), 24vh));
      height: max(120px, min(var(--artwork-size), 24vh));
    }
    .track-title {
      font-size: 1.4rem;
      margin-bottom: 0.25rem;
    }
  }

  /* Wide windows: 2-column row — artwork left, details/upload/controls
     stacked and vertically centered in the right column. */
  @media (min-width: 900px) {
    .now-playing-container {
      flex-direction: row;
      flex-wrap: nowrap;
      max-width: 980px;
      gap: var(--space-5);
    }
    .artwork-wrapper {
      width: max(120px, min(var(--artwork-size), 55vh));
      height: max(120px, min(var(--artwork-size), 55vh));
      flex-shrink: 0;
    }
    .player-side {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: var(--space-3);
      flex: 1 1 0;
      min-width: 0;
      min-height: 0;
    }
    .player-side .track-details,
    .player-side .upload-section {
      flex-shrink: 1;
      min-height: 0;
    }
    .controls-wrapper {
      display: flex;
      justify-content: center;
    }
  }

  /* Narrow wide windows (incl. the 1024px minimum window, whose content
     column is only ~744px): cap the artwork so the right column keeps
     enough width (>= ~396px) that the controls card wraps to at most
     2 rows instead of 3, which would threaten the fit at 700px height. */
  @media (min-width: 900px) and (max-width: 1180px) {
    .now-playing-container {
      gap: var(--space-4);
    }
    .artwork-wrapper {
      width: max(120px, min(var(--artwork-size), 55vh, 240px));
      height: max(120px, min(var(--artwork-size), 55vh, 240px));
    }
  }

  /* Wide + short: the row's column gap and right-column gaps tighten;
     artwork/padding are already handled by the queries above. */
  @media (min-width: 900px) and (max-height: 760px) {
    .now-playing-container {
      gap: var(--space-4);
    }
    .player-side {
      gap: var(--space-2);
    }
  }

  @media (max-width: 640px) {
    .artwork-wrapper {
      width: 200px;
      height: 200px;
    }
    .track-title {
      font-size: 1.35rem;
    }
  }
</style>
