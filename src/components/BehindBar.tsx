// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef } from 'react';
import { useBarStore } from './barStore';

/**
 * Lies on the top edge of a picture that reaches up behind the bar: the wash its words stand on,
 * and the line that tells the bar whether the page is still at its top (DESIGN.md, Parts of a page).
 */
export function BehindBar() {
  const line = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!line.current) return;
    // The scroll area clips the line, so it is out of sight as soon as the page has moved.
    const observer = new IntersectionObserver((entries) =>
      useBarStore.setState({ overArt: entries.at(-1)?.isIntersecting ?? false }),
    );
    observer.observe(line.current);
    return () => {
      observer.disconnect();
      useBarStore.setState({ overArt: false });
    };
  }, []);

  return (
    <div className="absolute inset-x-0 top-0 h-[calc(var(--bar-height)*2)] bg-linear-to-b from-wash to-transparent">
      <div ref={line} className="h-px" />
    </div>
  );
}
