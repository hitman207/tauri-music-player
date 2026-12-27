export type DensityPreset = 'compact' | 'comfortable' | 'spacious';

export const UI_SCALE_MIN = 90;
export const UI_SCALE_MAX = 125;
export const UI_SCALE_STEP = 5;
export const UI_SCALE_DEFAULT = 100;

export function isDensityPreset(v: unknown): v is DensityPreset {
  return v === 'compact' || v === 'comfortable' || v === 'spacious';
}

export function normalizeUiScale(v: unknown): number {
  try {
    const n = parseFloat(String(v));
    if (!Number.isFinite(n)) return UI_SCALE_DEFAULT;
    const clamped = Math.min(UI_SCALE_MAX, Math.max(UI_SCALE_MIN, n));
    return Math.round(clamped / UI_SCALE_STEP) * UI_SCALE_STEP;
  } catch {
    return UI_SCALE_DEFAULT;
  }
}

export function readDensityPreset(): DensityPreset {
  try {
    const v = localStorage.getItem('ui_density');
    return isDensityPreset(v) ? v : 'comfortable';
  } catch {
    return 'comfortable';
  }
}

export function readUiScale(): number {
  try {
    const v = localStorage.getItem('ui_scale');
    return v === null ? UI_SCALE_DEFAULT : normalizeUiScale(v);
  } catch {
    return UI_SCALE_DEFAULT;
  }
}

export function applyAppearance(density: DensityPreset, scalePercent: number): void {
  const d = document.documentElement;
  d.dataset.density = isDensityPreset(density) ? density : 'comfortable';
  d.style.fontSize = `${16 * normalizeUiScale(scalePercent) / 100}px`;
}

export type AccentColor = 'default' | 'cyan' | 'violet' | 'rose' | 'amber' | 'emerald' | 'blue' | 'slate';

// Light themes use a deeper accent with white text; dark themes use a bright accent with dark text.
type AccentPalette = { accent: string; on: string };

export const ACCENT_COLORS: {
  id: Exclude<AccentColor, 'default'>;
  label: string;
  swatch: string;
  dark: AccentPalette;
  light: AccentPalette;
}[] = [
  { id: 'cyan', label: 'Cyan', swatch: '#67e8f9', dark: { accent: '#67e8f9', on: '#06121a' }, light: { accent: '#0e7490', on: '#ffffff' } },
  { id: 'violet', label: 'Violet', swatch: '#c084fc', dark: { accent: '#c084fc', on: '#1b0f2b' }, light: { accent: '#6d28d9', on: '#ffffff' } },
  { id: 'rose', label: 'Rose', swatch: '#fb7185', dark: { accent: '#fb7185', on: '#2a0a10' }, light: { accent: '#be123c', on: '#ffffff' } },
  { id: 'amber', label: 'Amber', swatch: '#fbbf24', dark: { accent: '#fbbf24', on: '#211500' }, light: { accent: '#b45309', on: '#ffffff' } },
  { id: 'emerald', label: 'Emerald', swatch: '#34d399', dark: { accent: '#34d399', on: '#052018' }, light: { accent: '#047857', on: '#ffffff' } },
  { id: 'blue', label: 'Blue', swatch: '#60a5fa', dark: { accent: '#60a5fa', on: '#071a33' }, light: { accent: '#1d4ed8', on: '#ffffff' } },
  { id: 'slate', label: 'Slate', swatch: '#cbd5e1', dark: { accent: '#cbd5e1', on: '#0f172a' }, light: { accent: '#334155', on: '#ffffff' } }
];

export type StartupView = 'player' | 'library' | 'search';
export const STARTUP_VIEWS: { id: StartupView; label: string }[] = [
  { id: 'player', label: 'Player' },
  { id: 'library', label: 'Library' },
  { id: 'search', label: 'Search' }
];

export type NavStyle = 'full' | 'icons';
export const NAV_STYLES: { id: NavStyle; label: string }[] = [
  { id: 'full', label: 'Full labels' },
  { id: 'icons', label: 'Icons only' }
];

function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function readBool(key: string, fallback: boolean): boolean {
  const v = readStored(key);
  return v === 'true' ? true : v === 'false' ? false : fallback;
}

export function isAccentColor(v: unknown): v is AccentColor {
  return v === 'default' || ACCENT_COLORS.some((c) => c.id === v);
}

export function readAccentColor(): AccentColor {
  const v = readStored('ui_accent');
  return isAccentColor(v) ? v : 'default';
}

export function isStartupView(v: unknown): v is StartupView {
  return v === 'player' || v === 'library' || v === 'search';
}

export function readStartupView(): StartupView {
  const v = readStored('ui_startup_view');
  return isStartupView(v) ? v : 'player';
}

export function isNavStyle(v: unknown): v is NavStyle {
  return v === 'full' || v === 'icons';
}

export function readNavStyle(): NavStyle {
  const v = readStored('ui_nav_style');
  return isNavStyle(v) ? v : 'full';
}

export type UiSkin = 'classic' | 'studio';
export const DEFAULT_UI_SKIN: UiSkin = 'studio';
export const UI_SKINS: { id: UiSkin; label: string; description: string }[] = [
  { id: 'studio', label: 'Studio', description: 'Editorial top nav with theme-aware accents' },
  { id: 'classic', label: 'Classic', description: 'Original sidebar layout' }
];

export function isUiSkin(v: unknown): v is UiSkin {
  return v === 'classic' || v === 'studio';
}

export function readUiSkin(): UiSkin {
  const v = readStored('ui_skin');
  return isUiSkin(v) ? v : DEFAULT_UI_SKIN;
}

export function applyUiSkin(skin: UiSkin): void {
  try {
    document.documentElement.dataset.uiSkin = isUiSkin(skin) ? skin : DEFAULT_UI_SKIN;
  } catch {
    // No DOM available — ignore.
  }
}

export function readArtworkSpin(): boolean {
  return readBool('ui_artwork_spin', true);
}

export function readShowNowPlayingBar(): boolean {
  return readBool('ui_show_now_playing_bar', true);
}

export function accentVars(accent: AccentColor, theme: string): {
  '--accent': string;
  '--accent-faint': string;
  '--accent-contrast': string;
} | null {
  const entry = ACCENT_COLORS.find((c) => c.id === accent);
  if (!entry) return null;
  const palette = theme === 'light' || theme === 'classic' ? entry.light : entry.dark;
  return {
    '--accent': palette.accent,
    '--accent-faint': `${palette.accent}25`,
    '--accent-contrast': palette.on
  };
}

export function applyAccent(accent: AccentColor, theme: string): void {
  const style = document.documentElement.style;
  const keys = ['--accent', '--accent-faint', '--accent-contrast'] as const;
  const vars = accentVars(accent, theme);
  for (const key of keys) {
    if (vars) style.setProperty(key, vars[key]);
    else style.removeProperty(key);
  }
}
