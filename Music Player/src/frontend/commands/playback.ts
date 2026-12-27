import { invoke } from '@tauri-apps/api/core';

export interface PlaybackState {
  playing: boolean;
  position: number;
  duration: number;
  volume: number;
  currentPath: string | null;
}

export async function playTrack(filePath: string): Promise<void> {
  return invoke('play', { filePath });
}

export async function pauseTrack(): Promise<void> {
  return invoke('pause');
}

export async function resumeTrack(): Promise<void> {
  return invoke('resume');
}

export async function stopTrack(): Promise<void> {
  return invoke('stop');
}

export async function setVolume(volume01: number): Promise<void> {
  return invoke('set_volume', { volume: volume01 });
}

export async function seekTo(positionMs: number): Promise<void> {
  return invoke('seek', { position: positionMs });
}

export async function getPlaybackState(): Promise<PlaybackState> {
  return invoke<PlaybackState>('get_state');
}

export async function setPlaybackQueue(
  paths: string[],
  repeat: 'off' | 'all' | 'one',
  shuffle: boolean,
  autoplay: boolean
): Promise<void> {
  return invoke('set_playback_queue', { paths, repeat, shuffle, autoplay });
}

export async function skipTrack(direction: 'next' | 'prev'): Promise<void> {
  return invoke('skip_track', { direction });
}
