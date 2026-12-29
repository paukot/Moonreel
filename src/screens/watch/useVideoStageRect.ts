// SPDX-License-Identifier: GPL-3.0-or-later
// Synchronizes the native GtkGLArea video surface rectangle with the DOM video stage container.
import { useEffect, type RefObject } from 'react';
import { sendPlayer } from '../../features/player/play';

export function useVideoStageRect({
  embedded,
  fullWindow,
  stageRef,
  headerRef,
  scrollerRef,
}: {
  embedded: boolean;
  fullWindow: boolean;
  stageRef: RefObject<HTMLDivElement | null>;
  headerRef: RefObject<HTMLElement | null>;
  scrollerRef: RefObject<HTMLDivElement | null>;
}) {
  useEffect(() => {
    if (!embedded) return;
    let mounted = true;
    const syncRect = () => {
      if (!mounted) return;
      if (fullWindow) {
        void sendPlayer({ set_video_rect: null });
        return;
      }
      const el = stageRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const headerBottom = headerRef.current?.getBoundingClientRect().bottom ?? 0;
      const visibleTop = Math.max(r.top, headerBottom);
      const visibleHeight = r.bottom - visibleTop;
      if (r.width > 0 && visibleHeight > 0) {
        void sendPlayer({
          set_video_rect: {
            x: Math.round(r.left),
            y: Math.round(visibleTop),
            width: Math.round(r.width),
            height: Math.round(visibleHeight),
          },
        });
      } else {
        // Stage scrolled completely out of view: collapse the native GtkGLArea so it never freezes.
        void sendPlayer({
          set_video_rect: { x: 0, y: 0, width: 1, height: 1 },
        });
      }
    };
    syncRect();
    const el = stageRef.current;
    const scroller = scrollerRef.current;
    const observer = typeof ResizeObserver !== 'undefined' && el ? new ResizeObserver(syncRect) : null;
    if (el && observer) observer.observe(el);
    window.addEventListener('resize', syncRect);
    scroller?.addEventListener('scroll', syncRect, { passive: true });
    return () => {
      mounted = false;
      observer?.disconnect();
      window.removeEventListener('resize', syncRect);
      scroller?.removeEventListener('scroll', syncRect);
    };
  }, [embedded, fullWindow, headerRef, scrollerRef, stageRef]);
}
