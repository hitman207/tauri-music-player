<script lang="ts">
  import { currentTrack, isPlaying, artworkSpin } from '../stores/playerStore';
  import PlayerControls from './PlayerControls.svelte';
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
      {#if $isPlaying && $artworkSpin}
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
    gap: min(var(--space-5), 2.5vh);
  }

  .player-side {
    display: contents;
  }

  .artwork-wrapper {
    position: relative;
    width: max(120px, min(var(--artwork-size), 30vh));
    height: max(120px, min(var(--artwork-size), 30vh));
    margin-inline: auto;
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
    align-self: stretch;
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

  .controls-wrapper {
    width: 100%;
    display: flex;
    justify-content: center;
    flex-shrink: 0;
  }

  /* Short windows: tighten padding/gaps and shrink artwork so the centered
     column fits without scrolling. */
  @media (max-height: 760px) {
    .player-view { padding: var(--space-3) var(--space-4); }
    .now-playing-container { gap: var(--space-2); }
    .artwork-wrapper {
      width: max(120px, min(var(--artwork-size), 24vh));
      height: max(120px, min(var(--artwork-size), 24vh));
    }
    .track-title { font-size: 1.4rem; margin-bottom: 0.25rem; }
  }

  @media (max-width: 640px) {
    .artwork-wrapper { width: 200px; height: 200px; }
    .track-title { font-size: 1.35rem; }
  }
</style>
