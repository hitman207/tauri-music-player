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
