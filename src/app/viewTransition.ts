// SPDX-License-Identifier: GPL-3.0-or-later
// The only place that starts a view transition. The styles of each kind are in styles/index.css.

let current: ViewTransition | undefined;

/**
 * Whether a change can be shown as one picture turning into another. Not with reduced motion, not in
 * a web view without them, and not while a video is seen through the page: the picture that is taken
 * of the page has no hole for it.
 */
export function canTransition(): boolean {
  const { motion, videoActive } = document.documentElement.dataset;
  return 'startViewTransition' in document && motion !== 'reduced' && videoActive !== 'true';
}

/** Does `change`, which is over with the page redrawn, as a transition or, where there is none, at once. */
export function transition(kind: 'show' | 'theme', change: () => void | Promise<void>): void {
  if (!canTransition()) {
    void change();
    return;
  }
  const root = document.documentElement;
  root.dataset.transition = kind;
  delete root.dataset.arrived;
  const running = document.startViewTransition(async () => {
    await change();
    // From here on the names of the styles belong to the new page.
    root.dataset.arrived = '';
  });
  current = running;
  // One that another cuts off, or that a hidden window skips, has made its change all the same.
  running.ready.catch(() => undefined);
  const end = () => {
    if (current !== running) return;
    delete root.dataset.transition;
    delete root.dataset.arrived;
  };
  running.finished.then(end, end);
}
