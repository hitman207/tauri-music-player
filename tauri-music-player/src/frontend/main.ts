import './tailwind.css';
import './density.css';
import { loadTheme } from './lib/theme';
import type { Theme } from './stores/playerStore';
import { getCurrentWindow } from '@tauri-apps/api/window';

let isMini = false;
try { isMini = getCurrentWindow().label === 'mini'; } catch { isMini = false; }

const target = document.getElementById('app') as HTMLElement;
async function mount() {
  if (isMini) {
    try { const t = (localStorage.getItem('theme') || 'zen') as Theme; await loadTheme(t); } catch {}
  }
  const component = isMini ? (await import('./MiniPanel.svelte')).default : (await import('./App.svelte')).default;
  new component({ target });
}
void mount();
