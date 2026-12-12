import { writable, derived } from 'svelte/store';

export type Theme = 'retro' | 'classic' | 'zen' | 'dark' | 'light' | 'ocean' | 'neon' | 'forest' | 'gold';

export const currentTheme = writable<Theme>('zen');
export const currentTrack = writable<Track | null>(null);
export const isPlaying = writable(false);
export const volume = writable(80);
export const currentTime = writable(0);
export const duration = writable(0);
export const shuffle = writable(false);
export const repeat = writable<'off' | 'all' | 'one'>('off');
export const showMiniPlayer = writable(false);
export const activeTab = writable<'player' | 'library' | 'search'>('player');
export const isSettingsOpen = writable(false);

// Settings stores (persisted to localStorage)
export const musicFolder = writable<string>(localStorage.getItem('music_folder') || '~/Music');
export const downloadLocation = writable<string>(localStorage.getItem('download_location') || '~/Downloads/Music');
export const playbackEngine = writable<'rodio' | 'cpal'>((localStorage.getItem('playback_engine') as 'rodio' | 'cpal') || 'rodio');
export const searchSources = writable<{ youtube: boolean; soundcloud: boolean; local: boolean }>(
  JSON.parse(localStorage.getItem('search_sources') || JSON.stringify({ youtube: true, soundcloud: true, local: true }))
);
export const audioQuality = writable<'low' | 'normal' | 'high' | 'lossless'>((localStorage.getItem('audio_quality') as 'low' | 'normal' | 'high' | 'lossless') || 'high');

export interface Track {
  id: string;
  title: string;
  artist: string;
  album?: string;
  artwork?: string;
  duration: number; // in seconds
  source: string; // URL or file path
}

export function saveSettings(settings: {
  musicFolder?: string;
  downloadLocation?: string;
  playbackEngine?: 'rodio' | 'cpal';
  searchSources?: { youtube: boolean; soundcloud: boolean; local: boolean };
  audioQuality?: 'low' | 'normal' | 'high' | 'lossless';
}) {
  if (settings.musicFolder !== undefined) {
    musicFolder.set(settings.musicFolder);
    localStorage.setItem('music_folder', settings.musicFolder);
  }
  if (settings.downloadLocation !== undefined) {
    downloadLocation.set(settings.downloadLocation);
    localStorage.setItem('download_location', settings.downloadLocation);
  }
  if (settings.playbackEngine !== undefined) {
    playbackEngine.set(settings.playbackEngine);
    localStorage.setItem('playback_engine', settings.playbackEngine);
  }
  if (settings.searchSources !== undefined) {
    searchSources.set(settings.searchSources);
    localStorage.setItem('search_sources', JSON.stringify(settings.searchSources));
  }
  if (settings.audioQuality !== undefined) {
    audioQuality.set(settings.audioQuality);
    localStorage.setItem('audio_quality', settings.audioQuality);
  }
}

export function resetSettings() {
  musicFolder.set('~/Music');
  downloadLocation.set('~/Downloads/Music');
  playbackEngine.set('rodio');
  searchSources.set({ youtube: true, soundcloud: true, local: true });
  audioQuality.set('high');

  localStorage.setItem('music_folder', '~/Music');
  localStorage.setItem('download_location', '~/Downloads/Music');
  localStorage.setItem('playback_engine', 'rodio');
  localStorage.setItem('search_sources', JSON.stringify({ youtube: true, soundcloud: true, local: true }));
  localStorage.setItem('audio_quality', 'high');
}

export const playerStore = derived(
  [currentTheme, currentTrack, isPlaying, volume, currentTime, duration, shuffle, repeat, showMiniPlayer, activeTab, isSettingsOpen],
  ([$currentTheme, $currentTrack, $isPlaying, $volume, $currentTime, $duration, $shuffle, $repeat, $showMiniPlayer, $activeTab, $isSettingsOpen]) => ({
    theme: $currentTheme,
    currentTheme: $currentTheme,
    track: $currentTrack,
    currentTrack: $currentTrack,
    isPlaying: $isPlaying,
    volume: $volume,
    currentTime: $currentTime,
    duration: $duration,
    shuffle: $shuffle,
    repeat: $repeat,
    showMiniPlayer: $showMiniPlayer,
    activeTab: $activeTab,
    isSettingsOpen: $isSettingsOpen
  })
);

export const progress = derived(
  [currentTime, duration],
  ([$currentTime, $duration]) => {
    if ($duration === 0) return 0;
    return ($currentTime / $duration) * 100;
  }
);

export const formattedCurrentTime = derived(currentTime, ($currentTime) =>
  formatTime($currentTime)
);

export const formattedDuration = derived(duration, ($duration) =>
  formatTime($duration)
);

function formatTime(seconds: number): string {
  if (isNaN(seconds) || !isFinite(seconds)) return '0:00';
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

// Action functions
export function playPause() {
  isPlaying.update(playing => !playing);
}

export function seek(percent: number) {
  duration.subscribe(d => {
    if (d > 0) {
      currentTime.set((percent / 100) * d);
    }
  })();
}

export function skipForward() {
  currentTime.update(t => Math.min(t + 15, 0));
}

export function skipBackward() {
  currentTime.update(t => Math.max(t - 15, 0));
}

export function setVolume(vol: number) {
  volume.set(Math.max(0, Math.min(100, vol)));
}

export function toggleMute() {
  volume.update(v => (v === 0 ? 80 : 0));
}

export function toggleShuffle() {
  shuffle.update(s => !s);
}

export function cycleRepeat() {
  repeat.update(r => {
    if (r === 'off') return 'all';
    if (r === 'all') return 'one';
    return 'off';
  });
}

export function previousTrack() {
  console.log('Previous track');
}

export function nextTrack() {
  console.log('Next track');
}
