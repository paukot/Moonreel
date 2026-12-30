// SPDX-License-Identifier: GPL-3.0-or-later
// A long list, or a grid of cards, of which only what is near the view is drawn (docs/14,
// Spatial navigation). The screen's own scroll area scrolls it.
import { defaultRangeExtractor, useVirtualizer, type Range, type Rect } from '@tanstack/react-virtual';
import {
  useContext,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { CardPlace, roomFor, type CardKind } from './cardRoom';
import { ListSize } from './listSize';
import { ListParts } from './ListParts';
import { useHeldFocus } from './useHeldFocus';
import { bringIntoView, CARD_MARGIN } from './intoView';
import { cn } from './ui/cn';

/** Rows drawn beyond the view in each direction, so that focus always has where to go. */
const OVERSCAN = 3;

/** What the rows turned out to be, by what was guessed for them. */
type Heights = ReadonlyMap<number, number>;
const NONE: Heights = new Map();
const median = (values: number[]) => values.sort((a, b) => a - b)[Math.floor(values.length / 2)]!;

export function VirtualRows<T>({
  label,
  items,
  keyOf,
  children,
  menu,
  rowHeight,
  gap: apart = 0,
  cardWidth,
  cards,
  preview,
  onQuickView,
  reveal,
  onNearEnd,
}: {
  label: string;
  items: readonly T[];
  keyOf: (item: T) => string;
  children: (item: T) => ReactNode;
  /** The context menu of an item. */
  menu?: (item: T) => ReactNode;
  /**
   * A first guess, for each item where rows differ, and so one for each kind of row. Once rows
   * are drawn, they have the say for the others of their kind.
   */
  rowHeight: number | ((item: T) => number);
  gap?: number;
  /** Makes it a grid: as many cards of this width in a row as fit, the rest of it in the gaps. */
  cardWidth?: number;
  /**
   * Makes it a grid of these cards, which share its width from edge to edge. The gap is that of the
   * cards, and a first guess for the height is for one of the least width.
   */
  cards?: CardKind;
  /** What a card holds back: a `PreviewCard`. */
  preview?: (item: T) => ReactNode;
  /** Asked for by the key of the preview where there is no room for one. */
  onQuickView?: (item: T) => void;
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
  const [layout, setLayout] = useState({ width: size?.width ?? 0, top: 0, card: cardWidth ?? 0, rows: NONE });
  /** How the cards of a grid share its width. Nothing before it is laid out. */
  const [shared, setShared] = useState<{ count: number; width: number; gap: number }>();
  const gap = shared?.gap ?? apart;
  const place = useMemo(() => shared && { width: shared.width }, [shared]);
  const isGrid = cardWidth !== undefined || cards !== undefined;
  const [focused, setFocused] = useState<string | undefined>(reveal?.key);
  // Kept mounted like a focused one, so that it is there to take the focus.
  const [asked, setAsked] = useState(reveal);
  if (reveal !== asked) {
    setAsked(reveal);
    if (reveal) setFocused(reveal.key);
  }
  const fitting = cardWidth ? Math.max(1, Math.floor((layout.width + gap) / (layout.card + gap))) : 1;
  const columns = shared?.count ?? fitting;
  const guessOf = (row: number) => (typeof rowHeight === 'number' ? rowHeight : rowHeight(items[row * columns]!));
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
    if (cards) {
      const room = roomFor(element, cards, false, size);
      const same = shared?.width === room.width && shared.count === room.count && shared.gap === room.gap;
      // The rows are of another height then, and are looked at once they are drawn anew.
      if (!same) return setShared({ count: room.count, width: room.width, gap: room.gap });
    }
    let next = { width: size?.width ?? 0, top: 0, card: cardWidth ?? 0, rows: NONE };
    // A test names the room, which has no layout of its own to measure.
    if (!size) {
      // A card is wider and taller in controller mode, so the drawn one has the say.
      const drawn = cardWidth ? element.querySelector<HTMLElement>('[role="listitem"] > *') : null;
      const card = cardWidth ? drawn?.offsetWidth || cardWidth : 0;
      // Where the list begins in the scrolled content, whatever it is positioned against.
      const top = element.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      // A guess in pixels knows nothing of the text size, or of a row that took a second line, so
      // the drawn rows have the say for the others of their kind, which is what brings Back to the
      // same place in a long one. Each kind is learned once for a width and a size of card. Rows
      // are not all as tall, and a guess that followed whichever of them is drawn first would
      // change what is drawn, and so itself, without end.
      const width = element.offsetWidth;
      const rows = new Map(width === layout.width && card === layout.card ? layout.rows : NONE);
      const seen = new Map<number, number[]>();
      for (const row of element.querySelectorAll<HTMLElement>(':scope > [data-index]')) {
        const guess = guessOf(Number(row.dataset.index));
        if (row.offsetHeight && !rows.has(guess)) seen.set(guess, [...(seen.get(guess) ?? []), row.offsetHeight]);
      }
      for (const [guess, tall] of seen) rows.set(guess, median(tall));
      next = { width, top: Math.round(top), card, rows };
    }
    const { width, top, card } = layout;
    const same = width === next.width && top === next.top && card === next.card;
    if (same && layout.rows.size === next.rows.size) return;
    setLayout(next);
  });
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => measure());
    // What the list stands in too: that grows with what is above the list, such as a header that
    // has loaded, which moves the list and leaves its size alone.
    for (let element: HTMLElement | null = list.current; element; element = element.parentElement) {
      observer.observe(element);
      if (element.tagName === 'MAIN') break;
    }
    return () => observer.disconnect();
  }, []);

  // It hands out functions that must not be memoised, which nothing here does.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: cards && !shared ? 0 : Math.ceil(items.length / columns),
    getScrollElement: () => list.current?.closest('main') ?? null,
    estimateSize: (row) => layout.rows.get(guessOf(row)) ?? guessOf(row),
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
  useLayoutEffect(() => virtualizer.measure({ keepMeasured: true }), [virtualizer, layout.rows]);

  // Working out what to draw brings the range in view up to date.
  const drawn = virtualizer.getVirtualItems();
  // At once, for a list that comes or changes, until it has said all there is to learn. From then on
  // a size that changes is what asks for it: a scroll would have the layout worked out each time.
  const isDrawn = drawn.length > 0;
  useLayoutEffect(() => measure(), [items, cardWidth, cards, shared, size, layout, isDrawn]);
  // Asked of the range in view, not of what is drawn: a focused row far down is drawn too.
  const nearEnd = (virtualizer.range?.endIndex ?? -1) >= Math.ceil(items.length / columns) - 1 - OVERSCAN;
  const reachedEnd = useEffectEvent(() => onNearEnd?.());
  useEffect(() => {
    if (nearEnd) reachedEnd();
  });

  return (
    <ListParts items={items} keyOf={keyOf} menu={menu} preview={preview} onQuickView={onQuickView}>
      <div
        ref={list}
        role="list"
        aria-label={label}
        data-nav-group="grid"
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
              gridTemplateColumns: cardWidth
                ? `repeat(${columns}, ${layout.card}px)`
                : `repeat(${columns}, minmax(0, 1fr))`,
              columnGap: gap,
              justifyContent: cardWidth ? 'space-between' : undefined,
            }}
          >
            {items.slice(row.index * columns, (row.index + 1) * columns).map((item, column) => (
              <div
                key={keyOf(item)}
                role="listitem"
                aria-setsize={items.length}
                aria-posinset={row.index * columns + column + 1}
                // As wide as its card and not as its place, or the measured card would be the guess.
                className={cn(cardWidth && 'w-fit', isGrid && CARD_MARGIN)}
                onFocus={(event) => {
                  setFocused(keyOf(item));
                  if (isGrid) bringIntoView(event);
                }}
              >
                {place ? <CardPlace value={place}>{children(item)}</CardPlace> : children(item)}
              </div>
            ))}
          </div>
        ))}
      </div>
    </ListParts>
  );
}
