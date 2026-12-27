// SPDX-License-Identifier: GPL-3.0-or-later
// Run by the host in the window before the page's own scripts, so that no other look is seen
// first. It says what `src/app/useAppearance.ts` says once the settings are there.
function firstPaint(start) {
  // The host's values are of its start. After a reload, those the page last applied are newer.
  let last = null;
  try {
    last = JSON.parse(window.sessionStorage.getItem('moonreel.look'));
  } catch {
    // Nothing that can be read: the values of the start are used.
  }
  const set = { ...start, ...last };
  const paint = () => {
    const root = document.documentElement;
    if (!root) return false;
    const system = (query) => window.matchMedia(query).matches;
    const theme = set.theme === 'system' ? (system('(prefers-color-scheme: light)') ? 'light' : 'dark') : set.theme;
    const reduced = set.motion === 'on' || (set.motion === 'system' && system('(prefers-reduced-motion: reduce)'));
    root.dataset.theme = theme;
    root.dataset.motion = reduced ? 'reduced' : 'full';
    root.style.fontSize = set.textScale === 100 ? '' : `${set.textScale}%`;
    return true;
  };
  // The root element may not be there yet.
  if (paint()) return;
  new MutationObserver((_, watch) => {
    if (paint()) watch.disconnect();
  }).observe(document, { childList: true });
}
