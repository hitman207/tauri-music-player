import type { Theme } from '../stores/playerStore';

/**
 * Apply a theme across the app.
 *
 * - Sets the active theme class on <html> (for any `.theme-*` selectors).
 * - Persists the choice to localStorage.
 * - Swaps the dynamically-loaded theme stylesheet (single source of truth so
 *   only one theme's `:root` variables are ever active at a time).
 *
 * Shared by App.svelte (reactive) and SettingsModal (on save) so both apply
 * themes identically.
 */
export function loadTheme(themeName: Theme): Promise<void> {
  document.documentElement.className = `theme-${themeName}`;
  localStorage.setItem('theme', themeName);

  const linkId = 'dynamic-theme-css';
  let link = document.getElementById(linkId) as HTMLLinkElement | null;
  if (!link) {
    link = document.createElement('link');
    link.id = linkId;
    link.rel = 'stylesheet';
    document.head.appendChild(link);
  }
  const href = `./themes/${themeName}.css`;
  return new Promise<void>((resolve) => {
    try {
      const el = link as HTMLLinkElement;
      // Already loaded with the same href: resolve immediately.
      try {
        if (el.getAttribute('href') === href && el.sheet) {
          resolve();
          return;
        }
      } catch {}
      let settled = false;
      const done = () => {
        if (settled) return;
        settled = true;
        el.removeEventListener('load', done);
        el.removeEventListener('error', done);
        resolve();
      };
      el.addEventListener('load', done);
      el.addEventListener('error', done);
      el.href = href;
    } catch {
      resolve();
    }
  });
}
