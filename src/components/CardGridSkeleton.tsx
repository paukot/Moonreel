// SPDX-License-Identifier: GPL-3.0-or-later
import { useMemo } from 'react';
import { CardPlace, useCardRoom } from './cardRoom';
import { PosterCardSkeleton } from './PosterCard';

/** Some posters, each where a card of a grid of them will stand (VirtualRows with `cards`). */
export function CardGridSkeleton({ rows = 2 }: { rows?: number }) {
  const [ref, room] = useCardRoom<HTMLDivElement>('poster', false);
  const width = room?.width;
  const place = useMemo(() => (width === undefined ? undefined : { width }), [width]);
  return (
    <div
      ref={ref}
      aria-hidden="true"
      className="grid"
      style={room && { gap: room.gap, gridTemplateColumns: `repeat(${room.count}, minmax(0, 1fr))` }}
    >
      {room && (
        <CardPlace value={place}>
          {Array.from({ length: room.count * rows }, (_, at) => (
            <PosterCardSkeleton key={at} />
          ))}
        </CardPlace>
      )}
    </div>
  );
}
