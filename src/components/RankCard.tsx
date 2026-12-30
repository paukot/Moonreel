// SPDX-License-Identifier: GPL-3.0-or-later
import { use, useMemo, type ReactNode } from 'react';
import { CardPlace } from './cardRoom';
import { PosterCard, PosterCardSkeleton, type PosterCardProps } from './PosterCard';

/** What its picture is chosen by where nothing says how wide it is. */
const WIDTH = 240;

/** Its poster, which has a part of its width (`--rank-poster`). */
function Poster({ children }: { children: ReactNode }) {
  const place = use(CardPlace);
  // For the size of the picture alone, which may be a little too large.
  const inner = useMemo(() => ({ width: place?.width ?? WIDTH, tabIndex: place?.tabIndex }), [place]);
  return (
    <div className="relative ms-auto w-[calc(100%*var(--rank-poster))]">
      <CardPlace value={inner}>{children}</CardPlace>
    </div>
  );
}

/** A poster with its place in a list of the best before it. It is as wide as its place. */
export function RankCard({ rank, ...card }: Omit<PosterCardProps, 'size'> & { rank: number }) {
  return (
    <div className="relative w-full">
      {/* Said in the name of the card. A press on it is one on the card. */}
      <span
        aria-hidden="true"
        onClick={card.onClick}
        className="absolute start-0 top-0 flex aspect-2/3 w-[calc(100%*var(--rank-poster))] cursor-default items-end text-rank text-text-secondary select-none"
      >
        {rank}
      </span>
      <Poster>
        <PosterCard {...card} rank={rank} />
      </Poster>
    </div>
  );
}

export function RankCardSkeleton() {
  return (
    <div className="w-full">
      <Poster>
        <PosterCardSkeleton />
      </Poster>
    </div>
  );
}
