import { invoke } from '@tauri-apps/api/core';

export interface SearchResult {
  id: string;
  title: string;
  channel: string;
  duration: string;
  thumbnail: string;
}

export async function searchYouTube(query: string): Promise<SearchResult[]> {
  // In real app, invokes Rust backend command: yt-dlp or API wrapper
  return await invoke('search_youtube', { query });
}
