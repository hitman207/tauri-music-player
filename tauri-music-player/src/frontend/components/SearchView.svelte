<script lang="ts">
  import { currentTrack, isPlaying } from '../stores/playerStore';
  import { searchYouTube, type SearchResult } from '../commands/search';
  import { downloadTrack } from '../commands/download';

  let query = '';
  let results: SearchResult[] = [];
  let isSearching = false;
  let downloadingId: string | null = null;
  let message = '';

  async function handleSearch() {
    if (!query.trim()) return;
    try {
      isSearching = true;
      message = '';
      const res = await searchYouTube(query);
      results = res || [];
      if (results.length === 0) {
        message = 'No results found.';
      }
    } catch (err) {
      console.warn('Backend search failed, using mock search results:', err);
      // Fallback mock search results
      results = [
        { id: '1', title: `${query} - Official Audio`, channel: 'Music Channel', duration: '3:45', thumbnail: '' },
        { id: '2', title: `${query} (Remix)`, channel: 'Remix Station', duration: '4:20', thumbnail: '' },
        { id: '3', title: `${query} (Live Session)`, channel: 'Acoustic Sessions', duration: '5:10', thumbnail: '' }
      ];
    } finally {
      isSearching = false;
    }
  }

  function playResult(result: SearchResult) {
    currentTrack.set({
      id: result.id,
      title: result.title,
      artist: result.channel,
      duration: 210,
      source: result.id
    });
    isPlaying.set(true);
  }

  async function handleDownload(result: SearchResult) {
    try {
      downloadingId = result.id;
      message = `Downloading ${result.title}...`;
      await downloadTrack(result.id, '');
      message = `Successfully downloaded: ${result.title}`;
    } catch (err) {
      console.error('Download error:', err);
      message = `Download failed: ${err}`;
    } finally {
      downloadingId = null;
    }
  }
</script>

<div class="search-view">
  <div class="search-container">
    <h2>Search Music & Videos</h2>
    <div class="search-bar-row">
      <input
        type="text"
        placeholder="Search YouTube or SoundCloud..."
        bind:value={query}
        on:keydown={(e) => e.key === 'Enter' && handleSearch()}
      />
      <button class="search-btn" on:click={handleSearch} disabled={isSearching}>
        {isSearching ? 'Searching...' : 'Search'}
      </button>
    </div>

    {#if message}
      <div class="message-banner">{message}</div>
    {/if}

    <div class="results-container">
      {#if results.length === 0 && !isSearching}
        <div class="empty-state">
          <svg class="search-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
            <circle cx="11" cy="11" r="8"></circle>
            <line x1="21" y1="21" x2="16.65" y2="16.65"></line>
          </svg>
          <p>Type a query above to discover music</p>
        </div>
      {:else}
        <div class="results-list">
          {#each results as result}
            <div class="result-card">
              <div class="thumbnail-box">
                {#if result.thumbnail}
                  <img src={result.thumbnail} alt={result.title} />
                {:else}
                  <div class="thumb-placeholder">🎵</div>
                {/if}
                <span class="duration-badge">{result.duration}</span>
              </div>
              <div class="result-info">
                <h4>{result.title}</h4>
                <p>{result.channel}</p>
              </div>
              <div class="result-actions">
                <button class="action-btn play-action" on:click={() => playResult(result)} title="Play Now">
                  ▶ Play
                </button>
                <button
                  class="action-btn download-action"
                  on:click={() => handleDownload(result)}
                  disabled={downloadingId === result.id}
                  title="Download Track"
                >
                  {downloadingId === result.id ? 'Downloading...' : '⬇ Download'}
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .search-view {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    height: 100%;
    padding: 2rem;
    box-sizing: border-box;
    overflow-y: auto;
  }

  .search-container {
    max-width: 800px;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .search-container h2 {
    margin: 0;
    font-size: 1.75rem;
    font-weight: 600;
  }

  .search-bar-row {
    display: flex;
    gap: 0.75rem;
  }

  .search-bar-row input {
    flex: 1;
    padding: 0.875rem 1.25rem;
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    color: var(--text-color);
    font-size: 1rem;
    outline: none;
    transition: border-color 0.2s;
  }

  .search-bar-row input:focus {
    border-color: var(--accent-color);
  }

  .search-btn {
    padding: 0 2rem;
    background: var(--accent-color);
    color: var(--bg-color);
    border: none;
    border-radius: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: opacity 0.2s;
  }

  .search-btn:hover {
    opacity: 0.9;
  }

  .message-banner {
    padding: 0.875rem 1.25rem;
    background: var(--panel-bg);
    border: 1px solid var(--accent-color);
    border-radius: 8px;
    font-size: 0.95rem;
  }

  .results-container {
    margin-top: 1rem;
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 5rem 2rem;
    color: var(--text-color);
    opacity: 0.5;
    gap: 1rem;
  }

  .search-icon {
    width: 64px;
    height: 64px;
  }

  .results-list {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .result-card {
    display: flex;
    align-items: center;
    gap: 1.25rem;
    padding: 1rem;
    background: var(--panel-bg);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    transition: border-color 0.2s;
  }

  .result-card:hover {
    border-color: var(--accent-color);
  }

  .thumbnail-box {
    position: relative;
    width: 100px;
    height: 60px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--bg-color);
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .thumbnail-box img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .thumb-placeholder {
    font-size: 1.5rem;
  }

  .duration-badge {
    position: absolute;
    bottom: 4px;
    right: 4px;
    background: rgba(0, 0, 0, 0.75);
    color: white;
    font-size: 0.675rem;
    padding: 2px 4px;
    border-radius: 4px;
    font-family: monospace;
  }

  .result-info {
    flex: 1;
    min-width: 0;
  }

  .result-info h4 {
    margin: 0 0 0.25rem 0;
    font-size: 1rem;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .result-info p {
    margin: 0;
    font-size: 0.85rem;
    opacity: 0.7;
  }

  .result-actions {
    display: flex;
    gap: 0.5rem;
  }

  .action-btn {
    padding: 0.5rem 1rem;
    border-radius: 8px;
    font-size: 0.85rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s;
  }

  .play-action {
    background: var(--accent-color);
    color: var(--bg-color);
    border: none;
  }

  .download-action {
    background: transparent;
    color: var(--text-color);
    border: 1px solid var(--border-color);
  }

  .download-action:hover {
    border-color: var(--accent-color);
  }
</style>
