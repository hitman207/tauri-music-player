import { invoke } from '@tauri-apps/api/core';

export type SongSource = 'youtube' | 'soundcloud' | 'bilibili' | 'niconico' | 'local';

/** Song as returned by the Rust backend (serde camelCase). */
export interface Song {
  id: string;
  title: string;
  artist: string;
  path: string;
  duration: number;
  downloadedAt?: string;
  source: SongSource;
  artwork?: string | null;
}

export async function getLibrary(): Promise<Song[]> {
  return await invoke<Song[]>('get_library');
}

export async function addToLibrary(song: Song): Promise<void> {
  return await invoke('add_to_library', { song });
}

/** Copies/registers dropped files into the library; returns the registered songs. */
export async function importFiles(paths: string[]): Promise<Song[]> {
  return await invoke<Song[]>('import_files', { paths });
}

/** Fetches the embedded cover art (data URL) for an audio file, or null if none. */
export async function getSongArtwork(path: string): Promise<string | null> {
  return await invoke<string | null>('get_song_artwork', { path });
}

/** Permanently removes a song from the library (and its app-saves copy, if any). */
export async function removeFromLibrary(songId: string): Promise<void> {
  return await invoke('remove_from_library', { songId });
}
