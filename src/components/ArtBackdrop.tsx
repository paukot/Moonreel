// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { cn } from './ui/cn';

/**
 * A wide picture behind the top of a screen, with `children` on the wash over it (DESIGN.md, Using
 * colour). It belongs at the start of a screen: it reaches up behind the bars and out to the
 * edges of the window, and it fades away in the room below `children` that the screen leaves
 * before what comes next. Without a picture `children` stand on the canvas, and are the same ones
 * when it comes or goes: what has the focus keeps it. The picture is part of the page, scrolls with it and stands still.
 */
export function ArtBackdrop({
  image,
  onFail,
  children,
}: {
  image?: string;
  /** The picture cannot be shown. */
  onFail: () => void;
  children: ReactNode;
}) {
  return (
    <div className="relative">
      {image && (
        <div
          aria-hidden="true"
          // The padding of the screen is taken back, and is given to the wash.
          className="absolute -inset-x-6 -top-[calc(var(--shell-top)+(--spacing(3)))] -bottom-8 -z-1 flex overflow-hidden min-[100rem]:-inset-x-8 min-[100rem]:-top-[calc(var(--shell-top)+(--spacing(5)))]"
        >
          <img src={image} alt="" className="absolute inset-0 size-full object-cover" onError={onFail} />
          {/* At its full strength as far as text can reach, and only then thinner. */}
          <div className="relative box-content w-full max-w-2xl shrink-0 bg-wash ps-6 min-[100rem]:ps-8" />
          <div className="relative w-80 bg-linear-to-r from-wash to-transparent" />
          <div className="absolute inset-x-0 bottom-0 h-12 bg-linear-to-t from-canvas to-transparent" />
        </div>
      )}
      {/* White on the wash in both themes, and so is the ring of what has the focus. */}
      <div className={cn('pb-4', image && 'max-w-2xl text-on-video [--color-focus:var(--color-on-video)]')}>
        {children}
      </div>
    </div>
  );
}
