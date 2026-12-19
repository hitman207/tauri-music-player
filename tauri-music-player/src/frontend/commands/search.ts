import { invoke } from '@tauri-apps/api/core';

export interface SearchOptions {
  limit?: number;
  dateAfter?: string;
  language?: string;
  region?: string;
  musicOnly?: boolean;
  safeSearch?: boolean;
}

export interface BackendTrack {
  id: string;
  title: string;
  artist: string;
  url: string;
  thumbnail: string | null;
  duration: number | null;
  source: string;
  uploadDate?: string | null;
  viewCount?: number | null;
}

export function runSearchQuery(command: string, query: string, options?: SearchOptions) {
  return invoke<BackendTrack[]>('search_query', { command, query, options: options ?? null });
}
