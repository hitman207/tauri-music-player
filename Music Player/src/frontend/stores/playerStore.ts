import { writable, derived, get } from 'svelte/store';
import { listen } from '@tauri-apps/api/event';
import {
  playTrack as playTrackCmd,
  pauseTrack as pauseTrackCmd,
  resumeTrack as resumeTrackCmd,
  setVolume as setVolumeCmd,
  seekTo as seekToCmd,
  stopTrack as stopTrackCmd,
  getPlaybackState,
  type PlaybackState,
} from '../commands/playback';
import { previewTrack as previewTrackCmd } from '../commands/download';
import { getSongArtwork, getLibrary, type Song } from '../commands/library';
import {
  isAccentColor,
  isDensityPreset,
  isNavStyle,
  isStartupView,
  isUiSkin,
  normalizeUiScale,
  readAccentColor,
  readArtworkSpin,
  readDensityPreset,
  readNavStyle,
  readShowNowPlayingBar,
  readStartupView,
  readUiScale,
  readUiSkin,
  type AccentColor,
  type DensityPreset,
  type NavStyle,
  type StartupView,
  type UiSkin,
} from '../lib/appearance';

export type Theme = 'retro' | 'classic' | 'zen' | 'dark' | 'light' | 'ocean' | 'neon' | 'forest' | 'gold' | 'ember';

export const currentTheme = writable<Theme>('zen');
export const currentTrack = writable<Track | null>(null);
export const isPlaying = writable(false);
export const volume = writable(50);
export const currentTime = writable(0);
export const duration = writable(0);
export const shuffle = writable(false);
export const repeat = writable<'off' | 'all' | 'one'>('off');
export const activeTab = writable<'player' | 'library' | 'search'>('player');
export const isSettingsOpen = writable(false);
export const lastPlaybackError = writable<string>('');
export const isSeeking = writable<boolean>(false);
export const endOfTrack = writable<boolean>(false);
export const skipRequest = writable<'next' | 'prev' | null>(null);

// Whether the current track was paused via playPause (vs. never started / finished).
let paused = false;
let togglePending = false;
let seekSeq = 0;
let seekChain: Promise<void> = Promise.resolve();
let seekPending = false;

// Settings stores (persisted to localStorage)
export const musicFolder = writable<string>(localStorage.getItem('music_folder') || '~/Music');
export const downloadLocation = writable<string>(localStorage.getItem('download_location') || '~/Downloads/Music');
export const playbackEngine = writable<'rodio' | 'cpal'>((localStorage.getItem('playback_engine') as 'rodio' | 'cpal') || 'rodio');
export const searchSources = writable<{ youtube: boolean; soundcloud: boolean; local: boolean }>(
  JSON.parse(localStorage.getItem('search_sources') || JSON.stringify({ youtube: true, soundcloud: true, local: true }))
);
export const audioQuality = writable<'low' | 'normal' | 'high' | 'lossless'>((localStorage.getItem('audio_quality') as 'low' | 'normal' | 'high' | 'lossless') || 'high');
export const searchLanguage = writable<string>(localStorage.getItem('search_language') || '');
export const searchRegion = writable<string>(localStorage.getItem('search_region') || '');
export const searchSafeSearch = writable<boolean>(localStorage.getItem('search_safe_search') === 'true');
export const searchDateAfter = writable<string>(localStorage.getItem('search_date_after') || '');
export const searchMusicOnly = writable<boolean>(localStorage.getItem('search_music_only') === 'true');
export const densityPreset = writable<DensityPreset>(readDensityPreset());
export const uiScale = writable<number>(readUiScale());
export const accentColor = writable<AccentColor>(readAccentColor());
export const artworkSpin = writable<boolean>(readArtworkSpin());
export const startupView = writable<StartupView>(readStartupView());
export const navStyle = writable<NavStyle>(readNavStyle());
export const showNowPlayingBar = writable<boolean>(readShowNowPlayingBar());
export const uiSkin = writable<UiSkin>(readUiSkin());

export interface PlayableTrack {
  id: string;
  title: string;
  artist: string;
  source: string; // absolute file path
  duration: number; // in seconds
  artwork?: string;
}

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
  densityPreset?: DensityPreset;
  uiScale?: number;
  searchLanguage?: string;
  searchRegion?: string;
  searchSafeSearch?: boolean;
  searchDateAfter?: string;
  searchMusicOnly?: boolean;
  accentColor?: AccentColor;
  artworkSpin?: boolean;
  startupView?: StartupView;
  navStyle?: NavStyle;
  showNowPlayingBar?: boolean;
  uiSkin?: UiSkin;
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
  if (settings.densityPreset !== undefined && isDensityPreset(settings.densityPreset)) {
    densityPreset.set(settings.densityPreset);
    localStorage.setItem('ui_density', settings.densityPreset);
  }
  if (settings.uiScale !== undefined) {
    const s = normalizeUiScale(settings.uiScale);
    uiScale.set(s);
    localStorage.setItem('ui_scale', String(s));
  }
  if (settings.searchLanguage !== undefined) {
    searchLanguage.set(settings.searchLanguage);
    localStorage.setItem('search_language', settings.searchLanguage);
  }
  if (settings.searchRegion !== undefined) {
    searchRegion.set(settings.searchRegion);
    localStorage.setItem('search_region', settings.searchRegion);
  }
  if (settings.searchSafeSearch !== undefined) {
    searchSafeSearch.set(settings.searchSafeSearch);
    localStorage.setItem('search_safe_search', String(settings.searchSafeSearch));
  }
  if (settings.searchDateAfter !== undefined) {
    searchDateAfter.set(settings.searchDateAfter);
    localStorage.setItem('search_date_after', settings.searchDateAfter);
  }
  if (settings.searchMusicOnly !== undefined) {
    searchMusicOnly.set(settings.searchMusicOnly);
    localStorage.setItem('search_music_only', String(settings.searchMusicOnly));
  }
  if (settings.accentColor !== undefined && isAccentColor(settings.accentColor)) {
    accentColor.set(settings.accentColor);
    localStorage.setItem('ui_accent', settings.accentColor);
  }
  if (settings.artworkSpin !== undefined) {
    artworkSpin.set(settings.artworkSpin);
    localStorage.setItem('ui_artwork_spin', String(settings.artworkSpin));
  }
  if (settings.startupView !== undefined && isStartupView(settings.startupView)) {
    startupView.set(settings.startupView);
    localStorage.setItem('ui_startup_view', settings.startupView);
  }
  if (settings.navStyle !== undefined && isNavStyle(settings.navStyle)) {
    navStyle.set(settings.navStyle);
    localStorage.setItem('ui_nav_style', settings.navStyle);
  }
  if (settings.showNowPlayingBar !== undefined) {
    showNowPlayingBar.set(settings.showNowPlayingBar);
    localStorage.setItem('ui_show_now_playing_bar', String(settings.showNowPlayingBar));
  }
  if (settings.uiSkin !== undefined && isUiSkin(settings.uiSkin)) {
    uiSkin.set(settings.uiSkin);
    localStorage.setItem('ui_skin', settings.uiSkin);
  }
}

export function resetSettings() {
  musicFolder.set('~/Music');
  downloadLocation.set('~/Downloads/Music');
  playbackEngine.set('rodio');
  searchSources.set({ youtube: true, soundcloud: true, local: true });
  audioQuality.set('high');
  densityPreset.set('comfortable');
  uiScale.set(100);

  localStorage.setItem('music_folder', '~/Music');
  localStorage.setItem('download_location', '~/Downloads/Music');
  localStorage.setItem('playback_engine', 'rodio');
  localStorage.setItem('search_sources', JSON.stringify({ youtube: true, soundcloud: true, local: true }));
  localStorage.setItem('audio_quality', 'high');
  localStorage.setItem('ui_density', 'comfortable');
  localStorage.setItem('ui_scale', '100');
  searchLanguage.set('');
  searchRegion.set('');
  searchSafeSearch.set(false);
  searchDateAfter.set('');
  searchMusicOnly.set(false);
  accentColor.set('default');
  artworkSpin.set(true);
  startupView.set('player');
  navStyle.set('full');
  showNowPlayingBar.set(true);
  uiSkin.set('studio');

  localStorage.setItem('search_language', '');
  localStorage.setItem('search_region', '');
  localStorage.setItem('search_safe_search', 'false');
  localStorage.setItem('search_date_after', '');
  localStorage.setItem('search_music_only', 'false');
  localStorage.setItem('ui_accent', 'default');
  localStorage.setItem('ui_artwork_spin', 'true');
  localStorage.setItem('ui_startup_view', 'player');
  localStorage.setItem('ui_nav_style', 'full');
  localStorage.setItem('ui_show_now_playing_bar', 'true');
  localStorage.setItem('ui_skin', 'studio');
}

export const playerStore = derived(
  [currentTheme, currentTrack, isPlaying, volume, currentTime, duration, shuffle, repeat, activeTab, isSettingsOpen],
  ([$currentTheme, $currentTrack, $isPlaying, $volume, $currentTime, $duration, $shuffle, $repeat, $activeTab, $isSettingsOpen]) => ({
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
export async function setCurrentAndPlay(track: PlayableTrack, opts?: { preview?: boolean }): Promise<void> {
  if (!opts?.preview) {
    if (previewTimer) { clearTimeout(previewTimer); previewTimer = null; }
    isPreviewing.set(false);
    previewInputId = null;
    previewSeq++;
  }
  currentTrack.set(track);
  currentTime.set(0);
  endOfTrack.set(false);
  duration.set(track.duration > 0 ? track.duration : 0);
  lastPlaybackError.set('');
  paused = false;
  try {
    await playTrackCmd(track.source);
    isPlaying.set(true);
    getSongArtwork(track.source).then(url => { if (url && get(currentTrack)?.id === track.id) currentTrack.update(t => (t ? { ...t, artwork: url } : t)); }).catch(() => {});
  } catch (err) {
    lastPlaybackError.set(String(err));
    isPlaying.set(false);
    console.error('Failed to play track:', err);
  }
}

export const isPreviewing = writable(false);
export interface PreviewInput { id: string; title: string; artist: string; artwork?: string; url: string; }
let previewTimer: ReturnType<typeof setTimeout> | null = null;
let previewSeq = 0;
let previewInputId: string | null = null;

export async function stopPreview(): Promise<void> {
  previewSeq++;
  if (previewTimer) { clearTimeout(previewTimer); previewTimer = null; }
  isPreviewing.set(false);
  previewInputId = null;
  await stopTrackCmd().catch(() => {});
  isPlaying.set(false);
}

export async function playPreview(input: PreviewInput): Promise<boolean> {
  if (previewInputId === input.id && get(isPreviewing)) { await stopPreview(); return false; }
  const seq = ++previewSeq;
  if (previewTimer) { clearTimeout(previewTimer); previewTimer = null; }
  const wasPreview = get(isPreviewing);
  isPreviewing.set(false);
  previewInputId = input.id;
  if (wasPreview) await stopTrackCmd().catch(() => {});   // release old temp file before backend cleanup on next fetch
  let path: string;
  try {
    path = await previewTrackCmd(input.url);
  } catch (err) {
    if (seq === previewSeq) previewInputId = null;
    throw err;
  }
  if (seq !== previewSeq) return false; // superseded while downloading
  await setCurrentAndPlay(
    { id: `preview-${input.id}`, title: input.title, artist: input.artist, artwork: input.artwork, source: path, duration: 0 },
    { preview: true },
  );
  if (seq !== previewSeq) return false;
  isPreviewing.set(true);
  previewTimer = setTimeout(() => { void stopPreview(); }, 15_000);
  return true;
}

export async function playPause(): Promise<void> {
  if (togglePending) return;
  const track = get(currentTrack);
  if (!track) return;
  const playing = get(isPlaying);
  togglePending = true;
  try {
    if (playing) {
      isPlaying.set(false);
      await pauseTrackCmd();
      paused = true;
    } else {
      isPlaying.set(true);
      if (paused) {
        await resumeTrackCmd();
        const st = await getPlaybackState().catch(() => null);
        if (st && !st.playing) {
          await playTrackCmd(track.source);
        }
      } else {
        await playTrackCmd(track.source);
      }
      paused = false;
    }
  } catch (err) {
    lastPlaybackError.set(String(err));
    console.error('Playback error:', err);
    if (!playing) {
      isPlaying.set(false);
    } else {
      isPlaying.set(true);
    }
  } finally {
    togglePending = false;
  }
}

async function dispatchSeekMs(ms: number): Promise<void> {
  const seq = ++seekSeq;
  seekPending = true;
  const task = async () => {
    if (seq !== seekSeq) return; // superseded while queued -> coalesce away
    try { await seekToCmd(ms); }
    catch (err) { console.error('Seek failed:', err); lastPlaybackError.set(String(err)); }
    finally { if (seq === seekSeq) seekPending = false; }
  };
  seekChain = seekChain.then(task, task);
  await seekChain;
}

export async function seek(percent: number): Promise<void> {
  percent = Math.max(0, Math.min(100, percent));
  const d = get(duration);
  if (d <= 0) {
    lastPlaybackError.set('Cannot seek yet: duration unknown');
    return;
  }
  const targetSec = (percent / 100) * d;
  currentTime.set(targetSec);
  const ms = d > 1
    ? Math.min(Math.round(targetSec * 1000), Math.max(0, Math.round(d * 1000) - 1000))
    : Math.round(targetSec * 1000);
  await dispatchSeekMs(ms);
}

export async function skipForward(): Promise<void> {
  const cur = get(currentTime);
  const dur = get(duration);
  const target = Math.min(Math.max(cur + 15, 0), dur > 0 ? dur : Infinity);
  currentTime.set(target);
  await dispatchSeekMs(Math.round(target * 1000));
}

export async function skipBackward(): Promise<void> {
  const cur = get(currentTime);
  const dur = get(duration);
  const target = Math.min(Math.max(cur - 15, 0), dur > 0 ? dur : Infinity);
  currentTime.set(target);
  await dispatchSeekMs(Math.round(target * 1000));
}

export function setVolume(vol: number) {
  const clamped = Math.max(0, Math.min(100, vol));
  volume.set(clamped);
  setVolumeCmd(clamped / 100).catch(err => {
    lastPlaybackError.set(String(err));
  });
}

export function toggleMute() {
  setVolume(get(volume) === 0 ? 50 : 0);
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
  skipRequest.set('prev');
}

export function nextTrack() {
  skipRequest.set('next');
}

let lastSyncedPath: string | null | undefined = undefined;
let libraryCache: Song[] | null = null;
let syncSeq = 0;

async function syncTrackFromPath(path: string): Promise<void> {
  try {
    const seq = ++syncSeq;
    let fetchedFresh = false;
    if (!libraryCache) {
      try {
        libraryCache = await getLibrary();
        fetchedFresh = true;
      } catch {
        return;
      }
    }
    let song = libraryCache.find(s => s.path === path);
    if (!song && !fetchedFresh) {
      // Pre-existing cache may be stale — refetch once.
      try {
        libraryCache = await getLibrary();
        song = libraryCache.find(s => s.path === path);
      } catch {
        // Keep existing cache; song stays undefined.
      }
    }
    if (!song || seq !== syncSeq || get(currentTrack)?.source === path) return;
    currentTrack.set({
      id: song.id,
      title: song.title,
      artist: song.artist,
      source: song.path,
      duration: (song.duration ?? 0) / 1000,
    });
    getSongArtwork(path)
      .then(url => {
        if (url && seq === syncSeq && get(currentTrack)?.source === path) {
          currentTrack.update(t => (t ? { ...t, artwork: url } : t));
        }
      })
      .catch(() => {});
  } catch {
    // Never throw from playback-state sync.
  }
}

// Sync local state with backend playback events (position/duration are ms -> seconds).
try {
  listen<PlaybackState>('playback-state', event => {
    try {
      const payload = event.payload;
      if (!payload) return;
      if (typeof payload.playing === 'boolean') {
        if (!togglePending) {
          isPlaying.set(payload.playing);
        }
        if (payload.playing) paused = false;
        else paused = payload.position > 0 && !(payload.duration > 0 && payload.position >= payload.duration);
      }
      if (typeof payload.position === 'number') {
        if (!get(isSeeking) && !seekPending) {
          currentTime.set(payload.position / 1000);
        }
      }
      if (typeof payload.duration === 'number' && payload.duration > 0) {
        duration.set(payload.duration / 1000);
      }
      if (typeof payload.volume === 'number') volume.set(Math.round(payload.volume * 100));
      if ('currentPath' in payload && (typeof payload.currentPath === 'string' || payload.currentPath === null)) {
        if (payload.currentPath !== lastSyncedPath) {
          lastSyncedPath = payload.currentPath;
          if (typeof payload.currentPath === 'string' && get(currentTrack)?.source !== payload.currentPath) {
            void syncTrackFromPath(payload.currentPath);
          }
          // null (stopped): keep existing currentTrack — do nothing.
        }
      }
    } catch {
      // Ignore malformed payloads.
    }
  }).catch(() => {
    // Not running under Tauri (e.g. plain browser) — swallow silently.
  });
  listen<PlaybackState>('track-ended', () => {
    if (!get(endOfTrack) && !get(isPreviewing)) {
      endOfTrack.set(true);
    }
  }).catch(() => {
    // Not running under Tauri (e.g. plain browser) — swallow silently.
  });
} catch {
  // listen unavailable — swallow silently.
}
