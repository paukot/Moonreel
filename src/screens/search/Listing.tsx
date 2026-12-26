// SPDX-License-Identifier: GPL-3.0-or-later
// The whole of a list of Home as a grid: where the title of its rail leads.
import { useTranslation } from 'react-i18next';
import { PosterCardSkeleton } from '../../components/PosterCard';
import { CARD } from '../../components/card';
import { ScreenHeading } from '../../components/ScreenHeading';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { ShowItem } from '../../features/home/cards';
import { useListFacts } from '../../features/home/facts';
import { useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';

export type ListName = 'season' | 'trending';

export function Listing({ list }: { list: ListName }) {
  const { t } = useTranslation('home');
  const facts = useListFacts();
  const { data, failed, asking, retrying, retry } = useListings();
  const shows = data?.[list].shows ?? [];
  const title = t(list);

  return (
    <div className="flex flex-col gap-4">
      <ScreenHeading>{title}</ScreenHeading>
      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}
      {shows.length > 0 ? (
        <VirtualRows
          label={title}
          items={shows}
          keyOf={(info) => String(info.anilist_id)}
          rowHeight={CARD.height}
          gap={CARD.gap}
          cardWidth={CARD.width}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts[list](info)} />}
        </VirtualRows>
      ) : (
        asking &&
        !failed && (
          <Waiting on="anilist">
            <div className="flex flex-wrap gap-4">
              {Array.from({ length: 5 }, (_, at) => (
                <PosterCardSkeleton key={at} />
              ))}
            </div>
          </Waiting>
        )
      )}
    </div>
  );
}
