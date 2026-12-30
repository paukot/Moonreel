// SPDX-License-Identifier: GPL-3.0-or-later
// How wide the cards of a row or a grid are, by the room there is (DESIGN.md, Cards in rows and
// grids). In pixels, since a list that draws only what is near the view has to know.
import { createContext, use, useLayoutEffect, useRef, useState } from 'react';
import { ListSize } from './listSize';

export type CardKind = 'poster' | 'landscape' | 'rank';

/** Where each kind has its numbers, and how high its picture is by the width of the card. */
const KINDS = {
  poster: { cards: '--cards', least: '--poster-min', most: '--poster-max', picture: () => 3 / 2 },
  landscape: { cards: '--cards-wide', least: '--landscape-min', most: '--landscape-max', picture: () => 9 / 16 },
  // As wide as its poster would have to be, so that the poster in it is one of the usual size.
  rank: {
    cards: '--cards-wide',
    least: '--poster-min',
    most: '--poster-max',
    picture: (part: number) => (part * 3) / 2,
  },
} as const;

/** What a row goes by, in pixels. */
export interface CardRules {
  /** As many cards as the layout class asks for. */
  cards: number;
  least: number;
  most: number;
  gap: number;
  /** The part that is seen of the card after the last whole one. */
  peek: number;
}

export interface Fit {
  /** Whole cards in the view. */
  count: number;
  width: number;
}

/** Shares `room` among whole cards, and a part of the next one where `cut`. */
export function fitCards(room: number, { cards, least, most, gap, peek }: CardRules, cut: boolean): Fit {
  const widthOf = (count: number) => (cut ? (room - gap * count) / (count + peek) : (room - gap * (count - 1)) / count);
  let count = Math.max(1, cards);
  while (widthOf(count) > most) count += 1;
  while (count > 1 && widthOf(count) < least) count -= 1;
  return { count, width: Math.max(0, widthOf(count)) };
}

const remOf = () => parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

/** The rules of `kind` where `element` stands, whose layout class is the one of its screen. */
function rulesAt(element: Element, kind: CardKind): CardRules & { picture: number } {
  const style = getComputedStyle(element);
  const rem = remOf();
  const number = (name: string) => parseFloat(style.getPropertyValue(name));
  const { cards, least, most, picture } = KINDS[kind];
  const part = kind === 'rank' ? number('--rank-poster') : 1;
  return {
    cards: number(cards),
    least: (number(least) * rem) / part,
    most: (number(most) * rem) / part,
    gap: number('--card-gap') * rem,
    peek: number('--peek'),
    picture: picture(part),
  };
}

/** For a page without styles, which is what a test has. */
const UNSTYLED = { cards: 3, least: 0, most: Infinity, gap: 16, peek: 0.35, picture: 3 / 2 };

export interface CardRoom extends Fit {
  /** Of the row, or of the grid. */
  room: number;
  gap: number;
  /** The height of the picture of a card. */
  picture: number;
}

export function roomFor(element: Element, kind: CardKind, cut: boolean, named?: { width: number }): CardRoom {
  const room = named?.width ?? element.clientWidth;
  const rules = named ? UNSTYLED : rulesAt(element, kind);
  const fit = fitCards(room, rules, cut);
  return { ...fit, room, gap: rules.gap, picture: fit.width * rules.picture };
}

/**
 * The room of the element the ref is on, followed as it changes. Nothing before it is laid out. A
 * row cuts its last card, and a grid does not.
 */
export function useCardRoom<E extends HTMLElement>(kind: CardKind, cut = true) {
  const ref = useRef<E>(null);
  const named = use(ListSize);
  const [room, setRoom] = useState<CardRoom>();
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const look = () => {
      const next = roomFor(element, kind, cut, named);
      setRoom((before) =>
        before?.room === next.room && before.width === next.width && before.gap === next.gap ? before : next,
      );
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(element);
    return () => observer.disconnect();
  }, [kind, cut, named]);
  return [ref, room] as const;
}

/** What a row or a grid tells the card in it. */
export interface CardPlaceValue {
  /** In pixels. The card fills its place. */
  width: number;
  /** A row is one stop for the Tab key: all its cards but one are none. */
  tabIndex?: 0 | -1;
}

/** Nothing for a card that stands by itself, or in a list that leaves the width to it. */
export const CardPlace = createContext<CardPlaceValue | undefined>(undefined);
