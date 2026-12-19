import { invoke } from '@tauri-apps/api/core';

/**
 * Starts a download in the Rust backend.
 * @param url source URL (YouTube / SoundCloud)
 * @param path output directory; empty string lets the backend pick its default download dir
 * @param quality audio quality ('best' | 'high' | 'medium')
 * @returns backend download id
 */
export async function download(
  url: string,
  path: string,
  quality: string,
  title?: string | null,
  artist?: string | null
): Promise<string> {
  return await invoke<string>('download', { url, path, quality, title: title ?? null, artist: artist ?? null });
}

export async function previewTrack(url: string): Promise<string> {
  return await invoke<string>('preview_track', { url });
}
