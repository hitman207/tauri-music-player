import { invoke } from '@tauri-apps/api/core';

export interface Track {
  id: number;
  title: string;
  artist: string;
  album: string;
  path: string;
}

export async function scanLibrary(dirPath: string): Promise<Track[]> {
  return await invoke('scan_library', { dirPath });
}
