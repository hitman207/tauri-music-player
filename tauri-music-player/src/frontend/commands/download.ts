import { invoke } from '@tauri-apps/api/core';

export async function downloadTrack(url: string, outputDir: string): Promise<string> {
  // Invokes yt-dlp wrapper in Rust backend
  return await invoke('download_track', { url, outputDir });
}
