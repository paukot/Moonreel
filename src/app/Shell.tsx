// SPDX-License-Identifier: GPL-3.0-or-later
import { Suspense, useLayoutEffect, useRef } from 'react';
import { Outlet } from 'react-router';
import { cn } from '../components/ui/cn';
import { useScanProgressListener } from '../features/local/scanStore';
import { MiniPlayer } from '../features/player/MiniPlayer';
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
  useScrollRestoration(screen);
  useScanProgressListener();
  // The screen begins below what floats over it, which is as tall as its banner and the text
  // size make it.
  useLayoutEffect(() => {
    const element = top.current;
    if (!element) return;
    const { style } = document.documentElement;
    const tell = () => style.setProperty('--shell-top', `${element.offsetHeight}px`);
    const observer = new ResizeObserver(tell);
    observer.observe(element, { box: 'border-box' });
    tell();
    return () => {
      observer.disconnect();
      style.removeProperty('--shell-top');
    };
  }, []);

  return (
    <div className="flex h-dvh flex-col">
      <div className={cn('relative flex min-h-0 flex-1 flex-col bg-canvas', miniActive && 'mini-player-cutout')}>
        {/* Before the screen, as Tab goes, and over it. Beside the bars the screen can be pressed. */}
        <div
          ref={top}
          className="pointer-events-none absolute inset-x-0 top-0 z-10 flex flex-col gap-2 px-6 py-3 min-[100rem]:px-8"
        >
          <TopNav />
          <BannerSlot />
        </div>
        <main
          ref={screen}
          className="relative isolate min-h-0 flex-1 scroll-pt-(--shell-top) overflow-auto p-6 pt-[calc(var(--shell-top)+(--spacing(3)))] min-[100rem]:p-8 min-[100rem]:pt-[calc(var(--shell-top)+(--spacing(5)))]"
        >
          <Suspense>
            <Outlet />
          </Suspense>
        </main>
      </div>
      <Suspense>
        <PlayerBar />
        <MiniPlayer />
        <ResumeQuestion />
      </Suspense>
    </div>
  );
}
