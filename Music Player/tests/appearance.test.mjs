import test from 'node:test';
import assert from 'node:assert/strict';
import * as appearance from '../src/frontend/lib/appearance.ts';

function withStorage(getItem, fn) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    writable: true,
    value: { getItem },
  });
  try {
    return fn();
  } finally {
    if (previous) Object.defineProperty(globalThis, 'localStorage', previous);
    else delete globalThis.localStorage;
  }
}

function readFrom(entries, fn) {
  return withStorage((key) => (key in entries ? entries[key] : null), fn);
}

test('accent guards accept the known accent ids and reject anything else', () => {
  for (const id of ['default', 'cyan', 'violet', 'rose', 'amber', 'emerald', 'blue', 'slate']) {
    assert.equal(appearance.isAccentColor(id), true, id);
  }
  for (const value of [null, undefined, '', 'purple', 'DEFAULT', 'violet ', 3, {}]) {
    assert.equal(appearance.isAccentColor(value), false, String(value));
  }
});

test('accentVars returns null for theme default', () => {
  assert.equal(appearance.accentVars('default', 'zen'), null);
  assert.equal(appearance.accentVars('default', 'light'), null);
});

test('accentVars selects the dark palette on dark themes', () => {
  assert.deepEqual(appearance.accentVars('cyan', 'zen'), {
    '--accent': '#67e8f9',
    '--accent-faint': '#67e8f925',
    '--accent-contrast': '#06121a',
  });
  assert.deepEqual(appearance.accentVars('violet', 'neon'), {
    '--accent': '#c084fc',
    '--accent-faint': '#c084fc25',
    '--accent-contrast': '#1b0f2b',
  });
});

test('accentVars selects the light palette on light and classic themes', () => {
  assert.deepEqual(appearance.accentVars('violet', 'light'), {
    '--accent': '#6d28d9',
    '--accent-faint': '#6d28d925',
    '--accent-contrast': '#ffffff',
  });
  assert.deepEqual(appearance.accentVars('amber', 'classic'), {
    '--accent': '#b45309',
    '--accent-faint': '#b4530925',
    '--accent-contrast': '#ffffff',
  });
});

test('accentVars rejects an unknown accent', () => {
  assert.equal(appearance.accentVars('purple', 'zen'), null);
});

test('readAccentColor uses valid saved values and falls back on bad or unavailable storage', () => {
  assert.equal(readFrom({}, () => appearance.readAccentColor()), 'default');
  assert.equal(readFrom({ ui_accent: 'violet' }, () => appearance.readAccentColor()), 'violet');
  assert.equal(readFrom({ ui_accent: 'purple' }, () => appearance.readAccentColor()), 'default');
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readAccentColor()),
    'default'
  );
});

test('startup view reader accepts player, library and search only', () => {
  assert.equal(readFrom({}, () => appearance.readStartupView()), 'player');
  assert.equal(readFrom({ ui_startup_view: 'library' }, () => appearance.readStartupView()), 'library');
  assert.equal(readFrom({ ui_startup_view: 'search' }, () => appearance.readStartupView()), 'search');
  assert.equal(readFrom({ ui_startup_view: 'settings' }, () => appearance.readStartupView()), 'player');
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readStartupView()),
    'player'
  );
});

test('nav style reader accepts full and icons only', () => {
  assert.equal(readFrom({}, () => appearance.readNavStyle()), 'full');
  assert.equal(readFrom({ ui_nav_style: 'icons' }, () => appearance.readNavStyle()), 'icons');
  assert.equal(readFrom({ ui_nav_style: 'compact' }, () => appearance.readNavStyle()), 'full');
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readNavStyle()),
    'full'
  );
});

test('ui skin guard accepts classic and studio only', () => {
  for (const skin of ['classic', 'studio']) {
    assert.equal(appearance.isUiSkin(skin), true, skin);
  }
  for (const value of [null, undefined, '', 'classic ', 'Studio', 'STUDIO', 'modern', 1, {}]) {
    assert.equal(appearance.isUiSkin(value), false, String(value));
  }
});

test('ui skin reader defaults to studio, accepts classic, and falls back on bad or unavailable storage', () => {
  assert.equal(readFrom({}, () => appearance.readUiSkin()), 'studio');
  assert.equal(readFrom({ ui_skin: 'classic' }, () => appearance.readUiSkin()), 'classic');
  assert.equal(readFrom({ ui_skin: 'studio' }, () => appearance.readUiSkin()), 'studio');
  assert.equal(readFrom({ ui_skin: 'modern' }, () => appearance.readUiSkin()), 'studio');
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readUiSkin()),
    'studio'
  );
});

test('applyUiSkin writes the dataset attribute and falls back to studio', () => {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'document');
  const dataset = {};
  Object.defineProperty(globalThis, 'document', {
    configurable: true,
    writable: true,
    value: { documentElement: { dataset } },
  });
  try {
    appearance.applyUiSkin('studio');
    assert.equal(dataset.uiSkin, 'studio');
    appearance.applyUiSkin('classic');
    assert.equal(dataset.uiSkin, 'classic');
    appearance.applyUiSkin('bogus');
    assert.equal(dataset.uiSkin, 'studio');
  } finally {
    if (previous) Object.defineProperty(globalThis, 'document', previous);
    else delete globalThis.document;
  }
});

test('artwork spin defaults on and only accepts true or false', () => {
  assert.equal(readFrom({}, () => appearance.readArtworkSpin()), true);
  assert.equal(readFrom({ ui_artwork_spin: 'true' }, () => appearance.readArtworkSpin()), true);
  assert.equal(readFrom({ ui_artwork_spin: 'false' }, () => appearance.readArtworkSpin()), false);
  assert.equal(readFrom({ ui_artwork_spin: 'off' }, () => appearance.readArtworkSpin()), true);
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readArtworkSpin()),
    true
  );
});

test('now playing bar defaults on and only accepts true or false', () => {
  assert.equal(readFrom({}, () => appearance.readShowNowPlayingBar()), true);
  assert.equal(readFrom({ ui_show_now_playing_bar: 'false' }, () => appearance.readShowNowPlayingBar()), false);
  assert.equal(readFrom({ ui_show_now_playing_bar: 'true' }, () => appearance.readShowNowPlayingBar()), true);
  assert.equal(readFrom({ ui_show_now_playing_bar: 'nope' }, () => appearance.readShowNowPlayingBar()), true);
  assert.equal(
    withStorage(() => { throw new Error('blocked'); }, () => appearance.readShowNowPlayingBar()),
    true
  );
});
