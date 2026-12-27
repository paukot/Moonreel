// SPDX-License-Identifier: GPL-3.0-or-later
import { Suspense, useRef } from 'react';
import { Outlet } from 'react-router';
import { DownloadDialog } from '../features/downloads/DownloadDialog';
import { UntestedDialog } from '../features/engine/UntestedDialog';
import { PlayerBar, ResumeQuestion } from '../features/player/PlayerBar';
import { BannerSlot } from './BannerSlot';
import { Rail } from './Rail';
import { TopBar } from './TopBar';
import { useScrollRestoration } from './useScrollRestoration';

/** What surrounds every screen except setup and the player (docs/02, App shell). */
export function Shell() {
  const screen = useRef<HTMLElement>(null);
  useScrollRestoration(screen);

  return (
    <div className="flex h-dvh">
      <Rail />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        <BannerSlot />
        {/* Positioned, so that what a screen places absolutely (the sr-only words) scrolls with
            it and does not stretch the document. */}
        <main ref={screen} className="relative min-h-0 flex-1 overflow-auto p-6 min-[100rem]:p-8">
          <Suspense>
            <Outlet />
          </Suspense>
        </main>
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
    </div>
  );
}
