// SPDX-License-Identifier: GPL-3.0-or-later
import type { PictureSource } from '../api/images';
import { BehindBar } from './BehindBar';
import { Picture } from './Picture';

/** White on the wash in both themes, and so is the ring of what has the focus. */
export const ON_ART = 'text-on-video [--color-focus:var(--color-on-video)]';

/**
 * The wide picture behind the top of a screen, up to the edges of the window and under the bar,
 * with the wash its words stand on. The box around it is `relative`, at the start of the screen.
 */
export function ArtBehind({ image, onFail }: { image: PictureSource; onFail: () => void }) {
  return (
    // The heading names the show, so the picture is not read.
    <div
      aria-hidden="true"
      data-show-art=""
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
  );
}
