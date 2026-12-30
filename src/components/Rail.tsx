// SPDX-License-Identifier: GPL-3.0-or-later
// A title over one row of cards that scrolls sideways (DESIGN.md, Rails). Only what is near
// the view is drawn.
import { defaultRangeExtractor, useVirtualizer, type Range, type Rect } from '@tanstack/react-virtual';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useContext, useEffectEvent, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation } from 'react-router';
import { CARD, type CardSize } from './card';
import { bringIntoView, CARD_MARGIN } from './intoView';
import { ListSize } from './listSize';
import { ListParts } from './ListParts';
import { useRailStore } from './railStore';
import { cn } from './ui/cn';
import { IconButton } from './ui/IconButton';
import { useHeldFocus } from './useHeldFocus';

/** Cards drawn beyond the view on each side, so that focus always has where to go. */
const OVERSCAN = 3;

export function Rail<T>({
  id,
  title,
  to,
  items,
  keyOf,
  card = CARD,
  empty,
  frame,
  menu,
  children,
}: {
  id: string;
  title: string;
  /** Where the title leads: the whole list. */
  to?: string;
  items: readonly T[];
  keyOf: (item: T) => string;
  /** What `children` draws, a poster card unless told. */
  card?: CardSize;
  /** Said instead of the row while nothing is left of it. */
  empty?: string;
  /** Puts something around the row, such as a filter. */
  frame?: (row: ReactNode) => ReactNode;
  /** The context menu of a card. */
  menu?: (item: T) => ReactNode;
  children: (item: T) => ReactNode;
}) {
  const { t } = useTranslation('a11y');
  const heading = useId();
  const { key: visit } = useLocation();
  const place = `${visit} ${id}`;
  const scroller = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const size = useContext(ListSize);
  const [focused, setFocused] = useState<string>();
  const focusedAt = focused === undefined ? -1 : items.findIndex((item) => keyOf(item) === focused);

  const [held, holding] = useHeldFocus();
  const stood = useRef(-1);
  const giveBack = useEffectEvent(() => {
    const at = focusedAt >= 0 ? focusedAt : Math.min(stood.current, items.length - 1);
    if (focusedAt >= 0) stood.current = focusedAt;
    if (held.current && at >= 0 && document.activeElement === document.body) {
      const item = list.current?.querySelector(`[aria-posinset="${at + 1}"]`);
      item?.querySelector<HTMLElement>('a, button')?.focus({ preventScroll: true });
    }
  });
  useLayoutEffect(() => giveBack(), [items, focusedAt]);

  // It hands out functions that must not be memoised, which nothing here does.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    horizontal: true,
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => card.width,
    gap: card.gap,
    overscan: OVERSCAN,
    initialOffset: () => useRailStore.getState().left[place] ?? 0,
    // The focused card stays, or a scroll with the pointer would drop the focus.
    rangeExtractor: (range: Range) => {
      const cards = defaultRangeExtractor(range);
      if (focusedAt < 0 || focusedAt >= range.count || cards.includes(focusedAt)) return cards;
      return [...cards, focusedAt].sort((a, b) => a - b);
    },
    // A test names the room, which has no layout of its own to measure.
    ...(size && {
      initialRect: size,
      observeElementRect: (_: unknown, report: (rect: Rect) => void) => {
        report(size);
        return () => {};
      },
    }),
  });

  const drawsRow = items.length > 0 || !empty;
  // Asked of the row as it goes, so that nothing has to follow the scroll.
  useLayoutEffect(() => {
    const element = drawsRow && scroller.current;
    if (!element) return;
    return () => useRailStore.setState(({ left }) => ({ left: { ...left, [place]: element.scrollLeft } }));
  }, [place, drawsRow]);

  const offset = virtualizer.scrollOffset ?? 0;
  const width = virtualizer.scrollRect?.width ?? 0;
  const before = offset > 1;
  const after = offset + width < virtualizer.getTotalSize() - 1;
  const page = (direction: -1 | 1) =>
    scroller.current?.scrollBy({ left: direction * Math.max(card.width, width - card.width) });

  let drawnTo = 0;
  const row = (
    <div className="group/rail relative">
      <div
        ref={scroller}
        // Room for the ring and the growth of a focused card. No scrollbar: the arrows are
        // the pointer's way along, and a key moves the row by moving the focus.
        className={cn(
          '-m-3 scrollbar-none overflow-x-auto p-3',
          before && 'mask-l-from-[calc(100%-(--spacing(6)))]',
          after && 'mask-r-from-[calc(100%-(--spacing(6)))]',
        )}
      >
        <div
          ref={list}
          role="list"
          aria-labelledby={heading}
          className="flex items-stretch"
          style={{ width: virtualizer.getTotalSize(), minHeight: card.height }}
          {...holding}
        >
          {virtualizer.getVirtualItems().map((drawn) => {
            const gap = drawn.start - drawnTo;
            drawnTo = drawn.end;
            const item = items[drawn.index];
            return (
              <div
                key={keyOf(item)}
                role="listitem"
                aria-setsize={items.length}
                aria-posinset={drawn.index + 1}
                data-index={drawn.index}
                ref={size ? undefined : virtualizer.measureElement}
                className={cn('shrink-0', CARD_MARGIN)}
                style={{ marginInlineStart: gap }}
                onFocus={(event) => {
                  setFocused(keyOf(item));
                  bringIntoView(event);
                }}
              >
                {children(item)}
              </div>
            );
          })}
        </div>
      </div>
      {/* For the pointer only: a key moves the row by moving the focus. So a press gives them
          none, which would be lost as the arrow goes at the end of the row. */}
      {before && (
        <IconButton
          label={t('scroll_back')}
          icon={<ChevronLeft />}
          variant="on-video"
          tabIndex={-1}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => page(-1)}
          className={cn('absolute start-1 opacity-0 group-hover/rail:opacity-100', card.arrows)}
        />
      )}
      {after && (
        <IconButton
          label={t('scroll_forward')}
          icon={<ChevronRight />}
          variant="on-video"
          tabIndex={-1}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => page(1)}
          className={cn('absolute end-1 opacity-0 group-hover/rail:opacity-100', card.arrows)}
        />
      )}
    </div>
  );
  const body = !drawsRow ? (
    <p className="text-text-secondary">{empty}</p>
  ) : (
    <ListParts items={items} keyOf={keyOf} menu={menu}>
      {row}
    </ListParts>
  );

  return (
    // A title that leads somewhere is as tall as a target, and takes that from the room below it.
    // The row's scroller reaches up into that room, so the link is stacked above it.
    <section className={cn('flex min-w-0 flex-col', to ? 'gap-2 controller:gap-1' : 'gap-3')}>
      <h2 id={heading} className="flex text-title wrap-anywhere">
        {to ? (
          <Link
            to={to}
            className="relative z-1 inline-flex min-h-9 items-center gap-1 rounded-sm hover:underline controller:min-h-12"
          >
            {title}
            <ChevronRight className="text-text-muted" />
          </Link>
        ) : (
          title
        )}
      </h2>
      {frame ? frame(body) : body}
    </section>
  );
}
