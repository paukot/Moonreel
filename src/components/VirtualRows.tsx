// SPDX-License-Identifier: GPL-3.0-or-later
// A long list, or a grid of cards, of which only what is near the view is drawn (docs/14,
// Spatial navigation). The screen's own scroll area scrolls it.
import { defaultRangeExtractor, useVirtualizer, type Range, type Rect } from '@tanstack/react-virtual';
import { useContext, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { ListSize } from './listSize';
import { useHeldFocus } from './useHeldFocus';
import { bringIntoView, CARD_MARGIN } from './intoView';
import { cn } from './ui/cn';

/** Rows drawn beyond the view in each direction, so that focus always has where to go. */
const OVERSCAN = 3;

export function VirtualRows<T>({
  label,
  items,
  keyOf,
  children,
  rowHeight,
  gap = 0,
  cardWidth,
  reveal,
  onNearEnd,
}: {
  label: string;
  items: readonly T[];
  keyOf: (item: T) => string;
  children: (item: T) => ReactNode;
  /**
   * A first guess, for each item where rows differ. A drawn row is measured, and one that
   * was guessed wrongly has the list drawn once more. In a grid the drawn card has the say.
   */
  rowHeight: number | ((item: T) => number);
  gap?: number;
  /** Makes it a grid: as many cards of this width in a row as fit. */
  cardWidth?: number;
  /** An item to bring into view and focus. A new object asks again. */
  reveal?: { key: string };
  /**
   * Called each time the list is drawn with its end in or near the view. The caller says
   * whether there is more to read.
   */
  onNearEnd?: () => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const size = useContext(ListSize);
  const [layout, setLayout] = useState({ width: size?.width ?? 0, top: 0, card: cardWidth ?? 0, tall: 0 });
  const [focused, setFocused] = useState<string | undefined>(reveal?.key);
  // Kept mounted like a focused one, so that it is there to take the focus.
  const [asked, setAsked] = useState(reveal);
  if (reveal !== asked) {
    setAsked(reveal);
    if (reveal) setFocused(reveal.key);
  }
  const columns = cardWidth ? Math.max(1, Math.floor((layout.width + gap) / (layout.card + gap))) : 1;
  const focusedAt = focused === undefined ? -1 : items.findIndex((item) => keyOf(item) === focused);

  // A card that moves to another row, because the columns or the items changed, is drawn anew.
  const [held, holding] = useHeldFocus();
  // Where the focused item stood when it was last there.
  const stood = useRef(-1);
  const giveBack = useEffectEvent(() => {
    const at = focusedAt >= 0 ? focusedAt : Math.min(stood.current, items.length - 1);
    if (focusedAt >= 0) stood.current = focusedAt;
    if (held.current && at >= 0 && document.activeElement === document.body) {
      const item = list.current?.querySelector(`[aria-posinset="${at + 1}"]`);
      item?.querySelector<HTMLElement>('a, button')?.focus({ preventScroll: true });
    }
  });
  useLayoutEffect(() => giveBack(), [columns, items, focusedAt]);

  const show = useEffectEvent(() => {
    if (!reveal) return;
    const at = items.findIndex((item) => keyOf(item) === reveal.key);
    const target = list.current?.querySelector<HTMLElement>(`[aria-posinset="${at + 1}"] :is(a, button)`);
    target?.focus({ preventScroll: true });
    target?.scrollIntoView?.({ block: 'center' });
  });
  useLayoutEffect(() => show(), [reveal]);

  const measure = useEffectEvent(() => {
    const element = list.current;
    const scroller = element?.closest('main');
    if (!element || !scroller) return;
    let next = { width: size?.width ?? 0, top: 0, card: cardWidth ?? 0, tall: 0 };
    // A test names the room, which has no layout of its own to measure.
    if (!size) {
      // A card is wider and taller in controller mode, so the drawn one has the say. All cards
      // of a grid are as tall, and the rows that were never drawn are guessed by it, which is
      // what brings Back to the same place in a long one.
      const drawn = cardWidth ? element.querySelector<HTMLElement>('[role="listitem"] > *') : null;
      const card = cardWidth && (drawn?.offsetWidth || cardWidth);
      // Where the list begins in the scrolled content, whatever it is positioned against.
      const top = element.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      next = { width: element.offsetWidth, top: Math.round(top), card: card ?? 0, tall: drawn?.offsetHeight ?? 0 };
    }
    const { width, top, card, tall } = layout;
    if (width === next.width && top === next.top && card === next.card && tall === next.tall) return;
    setLayout(next);
  });
  // What is above the list can grow, such as a header that has loaded.
  useLayoutEffect(() => measure());
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => measure());
    if (list.current) observer.observe(list.current);
    return () => observer.disconnect();
  }, []);

  // It hands out functions that must not be memoised, which nothing here does.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: Math.ceil(items.length / columns),
    getScrollElement: () => list.current?.closest('main') ?? null,
    estimateSize: (row) => layout.tall || (typeof rowHeight === 'number' ? rowHeight : rowHeight(items[row * columns])),
    gap,
    overscan: OVERSCAN,
    scrollMargin: layout.top,
    // The focused row stays, or a scroll with the pointer would drop the focus.
    rangeExtractor: (range: Range) => {
      const rows = defaultRangeExtractor(range);
      const row = Math.floor(focusedAt / columns);
      if (focusedAt < 0 || row >= range.count || rows.includes(row)) return rows;
      return [...rows, row].sort((a, b) => a - b);
    },
    ...(size && {
      initialRect: size,
      observeElementRect: (_: unknown, report: (rect: Rect) => void) => {
        report(size);
        return () => {};
      },
    }),
  });

  // It works the rows out anew for other things than another guess.
  useLayoutEffect(() => virtualizer.measure({ keepMeasured: true }), [virtualizer, layout.tall]);

  // Working out what to draw brings the range in view up to date.
  const drawn = virtualizer.getVirtualItems();
  // Asked of the range in view, not of what is drawn: a focused row far down is drawn too.
  const nearEnd = (virtualizer.range?.endIndex ?? -1) >= Math.ceil(items.length / columns) - 1 - OVERSCAN;
  const reachedEnd = useEffectEvent(() => onNearEnd?.());
  useEffect(() => {
    if (nearEnd) reachedEnd();
  });

  return (
    <div
      ref={list}
      role="list"
      aria-label={label}
      className="relative w-full"
      style={{ height: virtualizer.getTotalSize() }}
      {...holding}
    >
      {drawn.map((row) => (
        <div
          key={row.key}
          // Only its items are told to a screen reader.
          role="presentation"
          ref={size ? undefined : virtualizer.measureElement}
          data-index={row.index}
          className="absolute inset-x-0 top-0 grid"
          style={{
            transform: `translateY(${row.start - layout.top}px)`,
            gridTemplateColumns: cardWidth ? `repeat(${columns}, ${layout.card}px)` : 'minmax(0, 1fr)',
            columnGap: gap,
          }}
        >
          {items.slice(row.index * columns, (row.index + 1) * columns).map((item, column) => (
            <div
              key={keyOf(item)}
              role="listitem"
              aria-setsize={items.length}
              aria-posinset={row.index * columns + column + 1}
              className={cn(cardWidth && CARD_MARGIN)}
              onFocus={(event) => {
                setFocused(keyOf(item));
                if (cardWidth) bringIntoView(event);
              }}
            >
              {children(item)}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
