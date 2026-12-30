// SPDX-License-Identifier: GPL-3.0-or-later
import { Suspense, useLayoutEffect, useRef, useState } from 'react';
import { Outlet, useLocation } from 'react-router';
import { cn } from '../components/ui/cn';
import { useHeightVariable } from '../components/useHeightVariable';
import { useScanProgressListener } from '../features/local/scanStore';
import { MiniPlayer } from '../features/player/MiniPlayer';
import { SearchOverlay } from '../features/search/SearchOverlay';
import { PlayerBar, ResumeQuestion } from '../features/player/PlayerBar';
import { usePlayerStore } from '../features/player/store';
import { BannerSlot } from './BannerSlot';
import { TopNav } from './TopNav';
import { useScrollRestoration } from './useScrollRestoration';

/** What surrounds every screen except setup and the player (docs/02, App shell). */
export function Shell() {
  const screen = useRef<HTMLElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const miniActive = usePlayerStore(
    (state) =>
      state.snapshot !== null &&
      state.snapshot.backend === 'embedded' &&
      state.snapshot.state !== 'idle' &&
      state.snapshot.state !== 'error',
  );
  const location = useLocation();
  const [first] = useState(location);
  useScrollRestoration(screen);
  useScanProgressListener();
  // The screen begins below what lies over it, which is as tall as its banner and the text size
  // make it.
  useHeightVariable(top, '--shell-top');
  // What lies over it ends where the scrollbar begins, if that takes room of its own.
  const [scrollbar, setScrollbar] = useState(0);
  useLayoutEffect(() => {
    const element = screen.current;
    if (!element) return;
    const observer = new ResizeObserver(() => setScrollbar(element.offsetWidth - element.clientWidth));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  return (
    // The layout classes go by this width, which is the window's. The hole for the mini player is
    // measured from the lower edge of the window, so nothing moves that while there is one.
    <div className={cn('@container flex h-dvh flex-col', !miniActive && 'pb-[var(--hint-bar-height,0px)]')}>
      <div
        className={cn(
          'relative flex min-h-0 flex-1 flex-col bg-canvas layout-classes',
          miniActive && 'mini-player-cutout',
        )}
      >
        {/* Before the screen, as Tab goes, and over it. Beside the banner the screen can be pressed. */}
        <div ref={top} className="pointer-events-none absolute start-0 top-0" style={{ insetInlineEnd: scrollbar }}>
          <TopNav />
          <BannerSlot />
        </div>
        <main
          ref={screen}
          data-went={location === first ? undefined : ''}
          className={cn(
            'relative isolate min-h-0 flex-1 scroll-pt-(--shell-top) overflow-auto px-(--page-padding) pt-(--page-top) pb-8 [--page-top:calc(var(--shell-top)+(--spacing(6)))]',
            // The end of a page, and what has the focus, come clear of the mini player.
            miniActive && 'scroll-pb-49 pb-55',
          )}
        >
          <Suspense>
            <Outlet />
          </Suspense>
        </main>
      </div>
      <SearchOverlay />
      <Suspense>
        <PlayerBar />
        <MiniPlayer />
        <ResumeQuestion />
      </Suspense>
    </div>
  );
}
