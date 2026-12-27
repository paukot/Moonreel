// SPDX-License-Identifier: GPL-3.0-or-later
import { Suspense, useLayoutEffect, useRef } from 'react';
import { Outlet } from 'react-router';
import { DownloadDialog } from '../features/downloads/DownloadDialog';
import { UntestedDialog } from '../features/engine/UntestedDialog';
import { PlayerBar, ResumeQuestion } from '../features/player/PlayerBar';
import { BannerSlot } from './BannerSlot';
import { TopNav } from './TopNav';
import { useScrollRestoration } from './useScrollRestoration';

/** What surrounds every screen except setup and the player (docs/02, App shell). */
export function Shell() {
  const screen = useRef<HTMLElement>(null);
  const top = useRef<HTMLDivElement>(null);
  useScrollRestoration(screen);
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
      <div className="relative flex min-h-0 flex-1 flex-col">
        {/* Before the screen, as Tab goes, and over it. Beside the bars the screen can be pressed. */}
        <div
          ref={top}
          className="pointer-events-none absolute inset-x-0 top-0 z-10 flex flex-col gap-2 px-6 py-3 min-[100rem]:px-8"
        >
          <TopNav />
          <BannerSlot />
        </div>
        {/* Positioned, so that what a screen places absolutely (the sr-only words) scrolls with
            it and does not stretch the document. Isolated, so that artwork can lie behind a screen
            and nothing of it over the bars. What takes the focus stops below the bars, with the
            room under them for its ring. */}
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
        <ResumeQuestion />
      </Suspense>
      {/* Its own, so that its words coming in do not take the bar away. */}
      <Suspense>
        <DownloadDialog />
      </Suspense>
      <Suspense>
        <UntestedDialog />
      </Suspense>
    </div>
  );
}
