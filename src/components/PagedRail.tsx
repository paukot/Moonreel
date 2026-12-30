// SPDX-License-Identifier: GPL-3.0-or-later
// A title over one row of cards, which shows whole cards and a part of the next one (DESIGN.md,
// Cards in rows and grids). It moves by pages for the pointer, and is one stop for the Tab key.
import { defaultRangeExtractor, useVirtualizer, type Range, type Rect } from '@tanstack/react-virtual';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import {
  use,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type FocusEvent,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation, type To } from 'react-router';
import { CardPlace, useCardRoom, type CardKind, type CardRoom } from './cardRoom';
import { bringIntoView, cameByKey, CARD_MARGIN_Y } from './intoView';
import { LandscapeCardSkeleton } from './LandscapeCard';
import { ListSize } from './listSize';
import { ListParts } from './ListParts';
import { PosterCardSkeleton } from './PosterCard';
import { useRailStore } from './railStore';
import { RankCardSkeleton } from './RankCard';
import { cn } from './ui/cn';
import { IconButton } from './ui/IconButton';
import { useHeldFocus } from './useHeldFocus';

/** Cards drawn beyond the view on each side, so that focus always has where to go. */
const OVERSCAN = 3;

/** More marks than this tell nobody anything, and would push at the title. */
const MOST_MARKS = 12;

/** Room for the ring and the growth of a focused card, which the row takes from what is around it. */
const RING = '-m-3 p-3';

const SKELETONS = { poster: PosterCardSkeleton, landscape: LandscapeCardSkeleton, rank: RankCardSkeleton };

export interface PagedRailProps<T> {
  id: string;
  title: string;
  /** Where the title leads: the whole list. */
  to?: To;
  /** Nothing while they are not known yet: the row then has skeletons of its cards. */
  items: readonly T[] | undefined;
  keyOf: (item: T) => string;
  /** What `children` draws. */
  kind?: CardKind;
  /** Said instead of the row while there is nothing in it. */
  empty?: string;
  /** The context menu of a card. */
  menu?: (item: T) => ReactNode;
  /** What a card holds back: a `PreviewCard`. */
  preview?: (item: T) => ReactNode;
  /** Asked for by the key of the preview where there is no room for one. */
  onQuickView?: (item: T) => void;
  children: (item: T) => ReactNode;
}

export function PagedRail<T>({ title, to, empty, kind = 'poster', items, ...row }: PagedRailProps<T>) {
  const heading = useId();
  const [ref, room] = useCardRoom<HTMLElement>(kind);
  /** The page that is seen, counted from zero. */
  const [page, setPage] = useState(0);
  const pages = room && items ? Math.ceil(items.length / room.count) : 0;

  return (
    // A title that leads somewhere is as tall as a target, and takes that from the room below it.
    // The row's scroller reaches up into that room, so the link is stacked above it.
    <section ref={ref} className={cn('flex min-w-0 flex-col', to ? 'gap-2 controller:gap-1' : 'gap-3')}>
      <div className="flex items-center gap-4">
        <h2 id={heading} className="flex min-w-0 flex-1 text-title wrap-anywhere">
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
        {pages > 1 && pages <= MOST_MARKS && <PageMarks pages={pages} page={Math.min(page, pages - 1)} />}
      </div>
      {room && !items && <Skeletons kind={kind} room={room} />}
      {room && items && items.length === 0 && empty && <p className="text-text-secondary">{empty}</p>}
      {room && items && items.length > 0 && (
        <Row {...row} items={items} room={room} heading={heading} onPage={setPage} />
      )}
    </section>
  );
}

/** Seen only: a screen reader is told of the whole row, and a key moves it card by card. */
function PageMarks({ pages, page }: { pages: number; page: number }) {
  return (
    <span aria-hidden="true" data-page={page} className="flex shrink-0 gap-1">
      {Array.from({ length: pages }, (_, at) => (
        // The current one is longer, and not only brighter.
        <span key={at} className={cn('h-1 rounded-full', at === page ? 'w-6 bg-text-secondary' : 'w-3 bg-track')} />
      ))}
    </span>
  );
}

function Skeletons({ kind, room }: { kind: CardKind; room: CardRoom }) {
  const Card = SKELETONS[kind];
  const place = useMemo(() => ({ width: room.width }), [room.width]);
  return (
    <div aria-hidden="true" className="flex overflow-hidden" style={{ gap: room.gap }}>
      <CardPlace value={place}>
        {Array.from({ length: room.count + 1 }, (_, at) => (
          <div key={at} className="shrink-0" style={{ width: room.width }}>
            <Card />
          </div>
        ))}
      </CardPlace>
    </div>
  );
}

function Row<T>({
  id,
  items,
  keyOf,
  room,
  heading,
  menu,
  preview,
  onQuickView,
  onPage,
  children,
}: Omit<PagedRailProps<T>, 'title' | 'to' | 'empty' | 'kind' | 'items'> & {
  items: readonly T[];
  room: CardRoom;
  heading: string;
  onPage: (page: number) => void;
}) {
  const { t } = useTranslation('a11y');
  const { key: visit } = useLocation();
  const place = `${visit} ${id}`;
  const scroller = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const size = use(ListSize);
  const { count, width, gap } = room;
  const step = width + gap;
  /** The furthest card that can be the first in the view. */
  const last = Math.max(0, items.length - count);
  const inRow = (at: number) => Math.min(Math.max(at, 0), last);

  /** The card that is the row's stop for the Tab key: the one that had the focus last. */
  const [stop, setStop] = useState(() => useRailStore.getState().places[place]?.card);
  const stopAt = stop === undefined ? -1 : items.findIndex((item) => keyOf(item) === stop);

  // It hands out functions that must not be memoised, which nothing here does.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    horizontal: true,
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => width,
    gap,
    // So that the last page too begins with a whole card.
    paddingEnd: last > 0 ? room.room + gap - count * step : 0,
    overscan: OVERSCAN,
    initialOffset: () => inRow(useRailStore.getState().places[place]?.first ?? 0) * step,
    // The card with the tab stop stays, or a scroll with the pointer would drop the focus.
    rangeExtractor: (range: Range) => {
      const cards = defaultRangeExtractor(range);
      if (stopAt < 0 || stopAt >= range.count || cards.includes(stopAt)) return cards;
      return [...cards, stopAt].sort((a, b) => a - b);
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

  /** The first whole card in the view, as the row stands now. */
  const firstNow = () => inRow(Math.round((scroller.current?.scrollLeft ?? 0) / step));
  const first = inRow(Math.round((virtualizer.scrollOffset ?? 0) / step));
  const moveTo = (at: number) => scroller.current?.scrollTo({ left: inRow(at) * step });
  const page = first >= last ? Math.ceil(items.length / count) - 1 : Math.floor(first / count);
  const tell = useEffectEvent(() => onPage(page));
  useLayoutEffect(() => tell(), [page]);

  // Another width of the window keeps the card the row begins with.
  const stood = useRef(first);
  const refit = useEffectEvent(() => {
    virtualizer.measure();
    if (scroller.current) scroller.current.scrollLeft = inRow(stood.current) * step;
  });
  useLayoutEffect(() => refit(), [step]);
  useLayoutEffect(() => {
    stood.current = first;
  }, [first]);

  // Asked of the row as it goes, so that nothing has to follow the scroll.
  const leave = useEffectEvent((row: HTMLElement) => {
    const left = { first: Math.round(row.scrollLeft / step), card: stop };
    useRailStore.setState(({ places }) => ({ places: { ...places, [place]: left } }));
  });
  useLayoutEffect(() => {
    const row = scroller.current;
    return () => {
      if (row) leave(row);
    };
  }, [place]);

  const cardAt = (at: number) => list.current?.querySelector<HTMLElement>(`[aria-posinset="${at + 1}"] :is(a, button)`);

  // A key moved to a card that may not have been drawn yet.
  const asked = useRef(false);
  // Its card was taken away, such as by an entry of its menu: what stands there now takes over.
  const [held, holding] = useHeldFocus();
  const stoodAt = useRef(-1);
  const settle = useEffectEvent(() => {
    if (asked.current && stopAt >= 0) {
      asked.current = false;
      cardAt(stopAt)?.focus({ preventScroll: true });
    }
    const at = stopAt >= 0 ? stopAt : Math.min(stoodAt.current, items.length - 1);
    if (stopAt >= 0) stoodAt.current = stopAt;
    if (held.current && at >= 0 && document.activeElement === document.body) {
      cardAt(at)?.focus({ preventScroll: true });
    }
  });
  useLayoutEffect(() => settle(), [items, stopAt]);

  /** Moves the row only as far as shows the card whole. */
  function show(at: number) {
    const from = firstNow();
    if (at < from) moveTo(at);
    else if (at >= from + count) moveTo(at - count + 1);
  }

  function onKeyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    // Not from a menu of a card, which is drawn elsewhere.
    if (!event.currentTarget.contains(event.target as Node)) return;
    const end = items.length - 1;
    const to = { ArrowLeft: stopAt - 1, ArrowRight: stopAt + 1, Home: 0, End: end }[event.key];
    // At an end there is nothing to do with the key here, and the app says so.
    if (to === undefined || to < 0 || to > end) return;
    event.preventDefault();
    if (to === stopAt) return;
    asked.current = true;
    show(to);
    setStop(keyOf(items[to]!));
  }

  function onFocus(event: FocusEvent<HTMLElement>, at: number) {
    if (!event.currentTarget.contains(event.target)) return;
    setStop(keyOf(items[at]!));
    if (cameByKey(event.target)) show(at);
    bringIntoView(event);
  }

  const before = first > 0;
  const after = first < last;
  // Until one has had the focus, the Tab key comes to the first card in the view.
  const tabStop = stopAt >= 0 ? stopAt : first;
  const places = useMemo(
    () => ({ stop: { width, tabIndex: 0 as const }, others: { width, tabIndex: -1 as const } }),
    [width],
  );
  // The row rests at the edge of a card, drawn or not: those a page away, and its two ends.
  const rests = new Set([0, last]);
  for (let at = first - count; at <= first + count; at += 1) rests.add(inRow(at));

  let drawnTo = 0;
  return (
    <ListParts items={items} keyOf={keyOf} menu={menu} preview={preview} onQuickView={onQuickView}>
      <div className="group/rail relative">
        <div
          ref={scroller}
          data-nav-group="row"
          data-nav-roving=""
          // No scrollbar: the arrows are the pointer's way along, and a key moves the row by
          // moving the focus. The part of the next card fades; before the first there is only room.
          className={cn(
            RING,
            'snap-x snap-mandatory scroll-px-3 scrollbar-none overflow-x-auto',
            before && 'mask-l-from-[calc(100%-(--spacing(3)))]',
            after && 'mask-r-from-[calc(100%-(--spacing(9)))]',
          )}
        >
          <div className="relative" style={{ width: virtualizer.getTotalSize() }}>
            {[...rests].map((at) => (
              <span
                key={at}
                aria-hidden="true"
                className="pointer-events-none absolute top-0 h-px w-px snap-start"
                style={{ insetInlineStart: at * step }}
              />
            ))}
            <div
              ref={list}
              role="list"
              aria-labelledby={heading}
              className="flex items-stretch"
              onKeyDown={onKeyDown}
              {...holding}
            >
              {virtualizer.getVirtualItems().map((drawn) => {
                const space = drawn.start - drawnTo;
                drawnTo = drawn.end;
                const item = items[drawn.index]!;
                return (
                  <div
                    key={keyOf(item)}
                    role="listitem"
                    aria-setsize={items.length}
                    aria-posinset={drawn.index + 1}
                    className={cn('shrink-0', CARD_MARGIN_Y)}
                    style={{ width, marginInlineStart: space }}
                    onFocus={(event) => onFocus(event, drawn.index)}
                  >
                    <CardPlace value={drawn.index === tabStop ? places.stop : places.others}>
                      {children(item)}
                    </CardPlace>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
        {/* For the pointer only: a key moves the row by moving the focus. So a press gives them
            none, which would be lost as the arrow goes at the end of the row. */}
        {before && (
          <Arrow
            side="start"
            label={t('scroll_back')}
            middle={room.picture / 2}
            onClick={() => moveTo(firstNow() - count)}
          />
        )}
        {after && (
          <Arrow
            side="end"
            label={t('scroll_forward')}
            middle={room.picture / 2}
            onClick={() => moveTo(firstNow() + count)}
          />
        )}
      </div>
    </ListParts>
  );
}

function Arrow({
  side,
  label,
  middle,
  onClick,
}: {
  side: 'start' | 'end';
  label: string;
  /** Of the pictures, in pixels from the top of the row. */
  middle: number;
  onClick: () => void;
}) {
  return (
    <div
      className={cn('absolute z-(--z-rail) -translate-y-1/2 controller:hidden', side === 'start' ? 'start-1' : 'end-1')}
      style={{ top: middle }}
    >
      <IconButton
        label={label}
        icon={side === 'start' ? <ChevronLeft /> : <ChevronRight />}
        variant="on-video"
        tabIndex={-1}
        onMouseDown={(event) => event.preventDefault()}
        onClick={onClick}
        className="opacity-0 group-hover/rail:opacity-100"
      />
    </div>
  );
}
