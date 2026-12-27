// SPDX-License-Identifier: GPL-3.0-or-later
// Home (docs/02): one featured show, and four rails, each of which is there only when it has
// something.
import { Fragment, useLayoutEffect, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { focusSearch } from '../../app/search';
import { LoadError } from '../../components/LoadError';
import { WIDE_CARD } from '../../components/card';
import { PosterCardSkeleton } from '../../components/PosterCard';
import { Rail } from '../../components/Rail';
import { ScreenHeading } from '../../components/ScreenHeading';
import { useHeldError } from '../../components/useHeldError';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Tabs } from '../../components/ui/Tabs';
import { useHeldFocus } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { WideCardSkeleton } from '../../components/WideCard';
import { ContinueItem, ShowItem } from '../../features/home/cards';
import { FeaturedContinuing, FeaturedShow, FeaturedSkeleton } from '../../features/home/Featured';
import { useListFacts } from '../../features/home/facts';
import { useContinuing, useHomeStore, useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';

/** Monday first, as `Date.getDay` numbers them. */
const DAYS = [1, 2, 3, 4, 5, 6, 0];

/** The 1st of January 2024 was a Monday. */
const weekday = (day: number, width: 'short' | 'long', language: string) =>
  new Intl.DateTimeFormat(language, { weekday: width }).format(new Date(2024, 0, day === 0 ? 7 : day));

const airsOn = (info: ShowInfo) =>
  info.next_airing_at === null ? undefined : String(new Date(info.next_airing_at * 1000).getDay());

const byId = (info: ShowInfo) => String(info.anilist_id);

function Loading({ title, on }: { title: string; on: 'anilist' | 'computer' }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-title">{title}</h2>
      <Waiting on={on}>
        <div className="flex gap-4 overflow-hidden">
          {Array.from({ length: 6 }, (_, at) => (
            <Fragment key={at}>{on === 'computer' ? <WideCardSkeleton /> : <PosterCardSkeleton />}</Fragment>
          ))}
        </div>
      </Waiting>
    </section>
  );
}

export function HomeScreen() {
  const { t, i18n } = useTranslation(['home', 'nav']);
  const facts = useListFacts();
  const local = useContinuing();
  const localError = useHeldError(local);
  const { data: listings, failed, asking, retrying, retry } = useListings();
  const season = listings?.season.shows ?? [];
  const trending = listings?.trending.shows ?? [];
  const continuing = local.data?.continue_watching ?? [];
  const planned = local.data?.planned ?? [];
  // One that only waits for its next episode is nothing to go on with.
  const next = continuing.find((card) => card.episode !== null);
  const others = continuing.filter((card) => card !== next);
  // One that waits has its card below, and is not said twice.
  const fresh = season.find((info) => !continuing.some((card) => card.show.anilist_id === info.anilist_id));
  const empty = local.data && !asking && !continuing.length && !planned.length && !season.length && !trending.length;

  const day = useHomeStore((state) => state.day);
  const onDay = day === 'all' ? season : season.filter((info) => airsOn(info) === day);
  const tabs = [
    { value: 'all', label: t('all_days') },
    ...DAYS.map((one) => ({ value: String(one), label: weekday(one, 'short', i18n.language) })),
  ];

  // A card or a whole rail can go while it has the focus, such as after "Remove". A rail gives
  // it to a neighbour itself. With the rail gone, the heading has it.
  const [held, holding] = useHeldFocus();
  useLayoutEffect(() => {
    if (held.current && document.activeElement === document.body) {
      // The heading is unseen at the top, and the page stays where it was read.
      document.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  });

  const listing = (title: string, id: 'season' | 'trending', list: readonly ShowInfo[], rail: ReactNode) =>
    list.length ? rail : asking && !failed ? <Loading key={id} title={title} on="anilist" /> : null;

  return (
    <div className="flex flex-col gap-8" {...holding}>
      <ScreenHeading quiet>{t('title')}</ScreenHeading>

      {localError && !local.data ? (
        <LoadError error={localError} busy={local.isFetching} onAction={() => void local.refetch()} />
      ) : local.isPending ? (
        <>
          <FeaturedSkeleton on="computer" />
          <Loading title={t('continue')} on="computer" />
        </>
      ) : (
        <>
          {next ? (
            <FeaturedContinuing card={next} />
          ) : fresh ? (
            <FeaturedShow info={fresh} />
          ) : (
            asking && !failed && !season.length && <FeaturedSkeleton on="anilist" />
          )}
          {others.length > 0 && (
            <Rail
              id="continue"
              title={t('continue')}
              items={others}
              keyOf={(card) => String(card.show.anilist_id)}
              card={WIDE_CARD}
            >
              {(card) => <ContinueItem card={card} />}
            </Rail>
          )}
        </>
      )}

      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}

      {listing(
        t('season'),
        'season',
        season,
        <Rail
          id="season"
          title={t('season')}
          to="/browse"
          items={onDay}
          keyOf={byId}
          empty={day === 'all' ? undefined : t('nothing_airs', { day: weekday(Number(day), 'long', i18n.language) })}
          frame={(row) => (
            <Tabs
              label={t('day')}
              variant="segment"
              tabs={tabs}
              value={day}
              onChange={(next) => useHomeStore.setState({ day: next })}
            >
              <div className="pt-2">{row}</div>
            </Tabs>
          )}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.season(info)} />}
        </Rail>,
      )}

      {listing(
        t('trending'),
        'trending',
        trending,
        <Rail id="trending" title={t('trending')} to="/browse?list=trending" items={trending} keyOf={byId}>
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.trending(info)} />}
        </Rail>,
      )}

      {planned.length > 0 && (
        <Rail id="watchlist" title={t('watchlist')} items={planned} keyOf={(show) => String(show.anilist_id)}>
          {(show) => <ShowItem id={show.anilist_id} info={show.info} stored={show.title} />}
        </Rail>
      )}

      {empty && (
        <EmptyState
          message={t('empty')}
          action={
            <Button variant="primary" onClick={() => focusSearch()}>
              {t('nav:search')}
            </Button>
          }
        />
      )}
    </div>
  );
}
