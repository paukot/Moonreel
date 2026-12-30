// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import type { PictureSource } from '../api/images';
import { BehindBar } from './BehindBar';
import { Picture } from './Picture';
import { cn } from './ui/cn';

/**
 * A wide picture behind the top of a screen, with `children` on the wash over it (DESIGN.md, Using
 * colour). It belongs at the start of a screen: it reaches up behind the bar and out to the
 * edges of the window, and it fades away in the room below `children` that the screen leaves
 * before what comes next. Without a picture `children` stand on the canvas, and are the same ones
 * when it comes or goes: what has the focus keeps it. The picture is part of the page, scrolls with it and stands still.
 */
export function ArtBackdrop({
  image,
  onFail,
  children,
}: {
  image?: PictureSource;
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
          className="absolute -inset-x-(--page-padding) -top-(--page-top) -bottom-8 -z-1 overflow-hidden"
        >
          {/* A line shows where see-through edges meet within a pixel of the screen, as they do at a
              display scale of 125 %. So the picture and the wash end where the lower fade is all
              canvas, and the wash is one element: at its full strength as far as text can reach, and
              only then thinner. */}
          <Picture
            image={image}
            width="window"
            first
            className="absolute inset-x-0 top-0 h-[calc(100%-(--spacing(0.5)))] w-full"
            onFail={onFail}
          />
          <div className="absolute start-0 top-0 bottom-0.5 box-content w-full max-w-168 bg-linear-to-r from-wash from-[calc(100%-(--spacing(80)))] to-transparent ps-(--page-padding) pe-80" />
          <div className="absolute inset-x-0 bottom-0 h-12 bg-linear-to-t from-canvas from-8% to-transparent" />
          <BehindBar />
        </div>
      )}
      {/* White on the wash in both themes, and so is the ring of what has the focus. */}
      <div className={cn('pb-4', image && 'max-w-168 text-on-video [--color-focus:var(--color-on-video)]')}>
        {children}
      </div>
    </div>
  );
}
