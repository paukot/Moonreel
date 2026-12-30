// SPDX-License-Identifier: GPL-3.0-or-later
// The two lists of Home as whole grids (docs/02, Browse): where the titles of their rails lead.
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router';
import { focusSearch } from '../../app/search';
import { PosterGridSkeleton } from '../../components/PosterCard';
import { CARD } from '../../components/card';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Tabs } from '../../components/ui/Tabs';
import { useFocusAfter } from '../../components/useHeldFocus';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { CardMenu } from '../../features/home/CardMenu';
import { ShowItem } from '../../features/home/cards';
import { DayFilter } from '../../features/home/DayFilter';
import { airingOn, ALL_DAYS, DAYS, weekday } from '../../features/home/days';
import { useListFacts } from '../../features/home/facts';
import { useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';

export function BrowseScreen() {
  const { t, i18n } = useTranslation(['home', 'nav']);
  const [params, setParams] = useSearchParams();
  const facts = useListFacts();
  const { data, failed, asking, retrying, retry } = useListings();
  // In the address, so that Back from a show finds the list that was open. What is shown without
  // a choice has none of its own: a second address of one screen would make Back seem dead.
  const list = params.get('list') === 'trending' ? 'trending' : 'season';
  const asked = params.get('day') ?? ALL_DAYS;
  const day = list === 'season' && DAYS.includes(asked) ? asked : ALL_DAYS;
  const all = data?.[list].shows ?? [];
  const shows = airingOn(all, day);
  const choose = (choice: Record<string, string>) => setParams(choice, { replace: true });
  // Retry, the days and the last card of a day may go with the focus in them.
  const holding = useFocusAfter(() => document.querySelector<HTMLElement>('h1'));

  const grid =
    shows.length > 0 ? (
      <VirtualRows
        // Each list is measured and scrolled for itself.
        key={`${list} ${day}`}
        label={t(list)}
        items={shows}
        keyOf={(info) => String(info.anilist_id)}
        rowHeight={CARD.height}
        gap={CARD.gap}
        cardWidth={CARD.width}
        menu={(info) => <CardMenu show={info.anilist_id} />}
      >
        {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts[list](info)} />}
      </VirtualRows>
    ) : all.length > 0 ? (
      <p className="text-text-secondary">{t('nothing_airs', { day: weekday(day, 'long', i18n.language) })}</p>
    ) : failed ? null : asking ? (
      <Waiting on="anilist">
        <PosterGridSkeleton />
      </Waiting>
    ) : (
      <EmptyState
        message={t('empty')}
        action={
          <Button variant="primary" onClick={() => focusSearch()}>
            {t('nav:search')}
          </Button>
        }
      />
    );

  return (
    <div className="flex flex-col gap-4" {...holding}>
      <ScreenHeading>{t('nav:browse')}</ScreenHeading>
      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}
      <Tabs
        label={t('list')}
        tabs={[
          { value: 'season', label: t('season') },
          { value: 'trending', label: t('trending') },
        ]}
        value={list}
        onChange={(next) => choose(next === 'season' ? {} : { list: next })}
      >
        <div className="flex flex-col gap-6 pt-2">
          {list === 'season' && (all.length > 0 || (asking && !failed)) ? (
            <DayFilter day={day} onChange={(next) => choose(next === ALL_DAYS ? {} : { day: next })}>
              {grid}
            </DayFilter>
          ) : (
            grid
          )}
          {all.length > 0 && <p className="text-text-secondary">{t('not_all')}</p>}
        </div>
      </Tabs>
    </div>
  );
}
