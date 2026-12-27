// SPDX-License-Identifier: GPL-3.0-or-later
// The two lists of Home as whole grids (docs/02, Browse): where the titles of their rails lead.
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router';
import { PosterCardSkeleton } from '../../components/PosterCard';
import { CARD } from '../../components/card';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Tabs } from '../../components/ui/Tabs';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { ShowItem } from '../../features/home/cards';
import { useListFacts } from '../../features/home/facts';
import { useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';

export function BrowseScreen() {
  const { t } = useTranslation(['home', 'nav']);
  const [params, setParams] = useSearchParams();
  const facts = useListFacts();
  const { data, failed, asking, retrying, retry } = useListings();
  // In the address, so that Back from a show finds the list that was open. The season has none of
  // its own: a second address of one screen would make Back seem dead.
  const list = params.get('list') === 'trending' ? 'trending' : 'season';
  const shows = data?.[list].shows ?? [];

  return (
    <div className="flex flex-col gap-4">
      <ScreenHeading>{t('nav:browse')}</ScreenHeading>
      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}
      <Tabs
        label={t('list')}
        variant="segment"
        tabs={[
          { value: 'season', label: t('season') },
          { value: 'trending', label: t('trending') },
        ]}
        value={list}
        onChange={(next) => setParams(next === 'season' ? {} : { list: next }, { replace: true })}
      >
        <div className="pt-2">
          {shows.length > 0 ? (
            <VirtualRows
              // Each list is measured and scrolled for itself.
              key={list}
              label={t(list)}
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
      </Tabs>
    </div>
  );
}
