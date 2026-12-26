// SPDX-License-Identifier: GPL-3.0-or-later
import { Suspense } from 'react';
import { Outlet } from 'react-router';
import { BannerSlot } from './BannerSlot';
import { Rail } from './Rail';
import { TopBar } from './TopBar';

/** What surrounds every screen except setup and the player (docs/02, App shell). */
export function Shell() {
  return (
    <div className="flex h-dvh">
      <Rail />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        <BannerSlot />
        {/* Positioned, so that what a screen places absolutely (the sr-only words) scrolls with
            it and does not stretch the document. */}
        <main className="relative min-h-0 flex-1 overflow-auto p-6 min-[100rem]:p-8">
          <Suspense>
            <Outlet />
          </Suspense>
        </main>
        {/* The now-playing bar belongs here, below the screen; toasts appear above it. */}
      </div>
    </div>
  );
}
