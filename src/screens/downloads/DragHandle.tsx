// SPDX-License-Identifier: GPL-3.0-or-later
// The handle a row is dragged by. Pointer events, not the web view's drag and drop: the host
// takes that for files dropped on the window.
import { GripVertical } from 'lucide-react';
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { createPortal } from 'react-dom';
import { IconButton } from '../../components/ui/IconButton';
import { dropAt, type Box } from './drop';

/** How near to the top or bottom of the screen's scroll area the list goes on by itself. */
const EDGE = 48;
/** Pixels a millisecond, so that it is as fast on every screen. */
const SPEED = 0.5;
/** How far a pointer goes before a press is a drag: a hand does not hold quite still. */
const SLACK = 4;

interface Drag {
  pointer: number;
  /** Where it was pressed. */
  from: number;
  y: number;
  /** The place between the rows where it would land, counted from the top. */
  insert: number;
  frame: number;
}

export function DragHandle({ label, onDrop }: { label: string; onDrop: (insert: number) => void }) {
  const drag = useRef<Drag>(undefined);
  const [line, setLine] = useState<{ top: number; left: number; width: number }>();

  const end = () => {
    cancelAnimationFrame(drag.current?.frame ?? 0);
    drag.current = undefined;
    setLine(undefined);
  };
  useEffect(() => () => cancelAnimationFrame(drag.current?.frame ?? 0), []);

  /** Draws the line where the pointer is, and moves no row until it is let go. */
  const aim = (handle: Element) => {
    const at = drag.current;
    const list = handle.closest('[role="list"]');
    if (!at || !list) return;
    const boxes: Box[] = [...list.querySelectorAll('[role="listitem"]')].map((item) => {
      const { top, bottom } = item.getBoundingClientRect();
      return { index: Number(item.getAttribute('aria-posinset')) - 1, top, bottom };
    });
    const { insert, y } = dropAt(boxes, at.y);
    at.insert = insert;
    const { left, width } = list.getBoundingClientRect();
    setLine({ top: y, left, width });
  };

  /** Goes on with the list while the pointer is at an end of it, frame by frame. */
  const follow = (handle: Element, last: number) => (now: number) => {
    const at = drag.current;
    const scroller = handle.closest('main');
    if (!at || !scroller) return;
    const { top, bottom } = scroller.getBoundingClientRect();
    // The bars lie over the top of the screen, and what is behind them is not seen.
    const covered = parseFloat(getComputedStyle(scroller).scrollPaddingTop) || 0;
    const way = at.y < top + covered + EDGE ? -1 : at.y > bottom - EDGE ? 1 : 0;
    if (way) {
      scroller.scrollBy?.(0, way * SPEED * (now - last));
      aim(handle);
    }
    at.frame = requestAnimationFrame(follow(handle, now));
  };

  return (
    <>
      <IconButton
        label={label}
        aria-describedby="downloads-move-hint"
        icon={<GripVertical />}
        className="cursor-grab touch-none"
        onPointerDown={(event: PointerEvent<HTMLElement>) => {
          if (event.button !== 0) return;
          const handle = event.currentTarget;
          // WebKit does not focus a pressed button, and the list keeps the row with the focus.
          handle.focus({ preventScroll: true });
          handle.setPointerCapture?.(event.pointerId);
          const { pointerId, clientY } = event;
          drag.current = { pointer: pointerId, from: clientY, y: clientY, insert: -1, frame: 0 };
        }}
        onPointerMove={(event: PointerEvent<HTMLElement>) => {
          const at = drag.current;
          if (at?.pointer !== event.pointerId) return;
          at.y = event.clientY;
          if (!at.frame) {
            if (Math.abs(at.y - at.from) < SLACK) return;
            at.frame = requestAnimationFrame(follow(event.currentTarget, performance.now()));
          }
          aim(event.currentTarget);
        }}
        onPointerUp={(event: PointerEvent<HTMLElement>) => {
          const at = drag.current;
          if (at?.pointer !== event.pointerId) return;
          end();
          // A press that never moved is no drag.
          if (at.insert >= 0) onDrop(at.insert);
        }}
        onPointerCancel={end}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key !== 'Escape' || !drag.current) return;
          // Or the app would go back a screen.
          event.preventDefault();
          event.stopPropagation();
          end();
        }}
      />
      {line &&
        createPortal(
          <div
            data-drop-line
            className="pointer-events-none fixed z-50 h-0.5 -translate-y-1/2 rounded-full bg-accent"
            style={line}
          />,
          document.body,
        )}
    </>
  );
}
