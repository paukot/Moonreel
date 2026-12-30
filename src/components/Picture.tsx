// SPDX-License-Identifier: GPL-3.0-or-later
import { useCallback, useState } from 'react';
import type { PictureSource } from '../api/images';
import { cn } from './ui/cn';

/** From which width of the window on a class such as `xl:w-44` holds. */
const WINDOWS = { sm: '40rem', lg: '64rem', xl: '80rem', '2xl': '96rem', wide: '2000px' } as const;

/**
 * How wide the picture stands: as wide as the window, so many pixels, or in steps of the spacing
 * scale, the same as in the classes of its box (`w-37 xl:w-44` is `{ base: 37, xl: 44 }`).
 */
export type PictureWidth = 'window' | number | ({ base: number } & Partial<Record<keyof typeof WINDOWS, number>>);

/** The `sizes` of an `img`: the first condition that holds decides, so the widest window comes first. */
function sizesOf(width: PictureWidth): string {
  if (width === 'window') return '100vw';
  if (typeof width === 'number') return `${Math.ceil(width)}px`;
  // Boxes grow with the text (`ui.text_scale`), and a length in `sizes` does not: a `rem` is always 16 px there.
  const step = (Number.parseInt(document.documentElement.style.fontSize) || 100) / 400;
  const wider = (['wide', '2xl', 'xl', 'lg', 'sm'] as const).flatMap((window) => {
    const steps = width[window];
    return steps === undefined ? [] : [`(min-width: ${WINDOWS[window]}) ${steps * step}rem`];
  });
  return [...wider, `${width.base * step}rem`].join(', ');
}

interface PictureProps {
  image: PictureSource;
  width: PictureWidth;
  alt?: string;
  className?: string;
  /** Asked for only near the view. */
  lazy?: boolean;
  /** Asked for before the others: for the one large picture of a screen. */
  first?: boolean;
  /** It cannot be shown. */
  onFail?: () => void;
}

/**
 * A picture of the host, in the size its box needs, which fades in once it is there. The box and
 * the colour behind it belong to the caller.
 */
export function Picture(props: PictureProps) {
  // A new picture is a new element, so that it fades in as well.
  return <Loading key={props.image.src} {...props} />;
}

function Loading({ image, width, alt = '', className, lazy, first, onFail }: PictureProps) {
  const [loaded, setLoaded] = useState(false);
  const [sizes] = useState(() => sizesOf(width));
  // One that is still in memory is there at once: a card that is scrolled back does not fade again.
  const look = useCallback((element: HTMLImageElement | null) => {
    if (element?.complete && element.naturalWidth > 0) setLoaded(true);
  }, []);

  return (
    <img
      ref={look}
      alt={alt}
      loading={lazy ? 'lazy' : undefined}
      decoding="async"
      fetchPriority={first ? 'high' : undefined}
      // Before the addresses, or the browser may choose one without it.
      sizes={image.srcSet && sizes}
      srcSet={image.srcSet}
      src={image.src}
      onLoad={() => setLoaded(true)}
      onError={onFail}
      className={cn(
        'object-cover transition-opacity duration-(--duration-base) ease-standard',
        !loaded && 'opacity-0',
        className,
      )}
    />
  );
}
