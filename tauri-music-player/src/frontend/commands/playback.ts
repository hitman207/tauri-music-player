import { invoke } from '@tauri-apps/api/core';

export async function playTrack(filePath: string): Promise<void> {
  return await invoke('play_track', { filePath });
}

export async function pauseTrack(): Promise<void> {
  return await invoke('pause_track');
}

export async function stopTrack(): Promise<void> {
  return await invoke('stop_track');
}

export async function setVolume(volume: number): Promise<void> {
  return await invoke('set_volume', { volume });
}
