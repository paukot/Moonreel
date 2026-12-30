// SPDX-License-Identifier: GPL-3.0-or-later
// Home (docs/02): one featured show, and four rails, each of which is there only when it has
// something.
import { useQuery } from '@tanstack/react-query';
import { Fragment, useLayoutEffect, useState, type ReactNode } from 'react';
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
import { useHeldFocus } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { WideCardSkeleton } from '../../components/WideCard';
import { CardMenu } from '../../features/home/CardMenu';
import { ContinueItem, ContinueMenu, ShowItem } from '../../features/home/cards';
import { DayFilter } from '../../features/home/DayFilter';
import { airingOn, ALL_DAYS, weekday } from '../../features/home/days';
import { FeaturedContinuing, FeaturedShow, FeaturedSkeleton, SpotlightSwitcher } from '../../features/home/Featured';
import { useListFacts } from '../../features/home/facts';
import { useContinuing, useHomeStore, useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';
import { discoverQuery, localAvailabilityQuery } from '../../features/local/queries';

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
  const { t, i18n } = useTranslation(['home', 'nav', 'local']);
  const facts = useListFacts();
  const local = useContinuing();
  const localLibrary = useQuery(localAvailabilityQuery);
  const localError = useHeldError(local);
  const { data: listings, failed, asking, retrying, retry } = useListings();
  const season = listings?.season.shows ?? [];
  const trending = listings?.trending.shows ?? [];
  const hasListings = !failed && (season.length > 0 || trending.length > 0);
  const popular = useQuery({
    ...discoverQuery({
      search: null,
      genre: null,
      year: null,
      season: null,
      format: null,
      status: null,
      sort: 'popularity',
      page: 1,
    }),
    enabled: hasListings,
  });
  const upcoming = useQuery({
    ...discoverQuery({
      search: null,
      genre: null,
      year: null,
      season: null,
      format: null,
      status: 'NOT_YET_RELEASED',
      sort: 'popularity',
      page: 1,
    }),
    enabled: hasListings,
  });
  const continuing = local.data?.continue_watching ?? [];
  const planned = local.data?.planned ?? [];
  // One that only waits for its next episode is nothing to go on with.
  const next = continuing.find((card) => card.episode !== null);
  const others = continuing.filter((card) => card !== next);
  // One that waits has its card below, and is not said twice.
  const spotlightSource = season.length > 0 ? season : trending;
  const spotlightPool = spotlightSource
    .filter((info, idx, arr) => arr.findIndex((other) => other.anilist_id === info.anilist_id) === idx)
    .filter((info) => !continuing.some((card) => card.show.anilist_id === info.anilist_id))
    .slice(0, 6);
  const [spotlightIndex, setSpotlightIndex] = useState(0);
  const safeSpotlightIndex = spotlightPool.length > 0 ? spotlightIndex % spotlightPool.length : 0;
  const fresh = spotlightPool[safeSpotlightIndex];
  const empty =
    local.data &&
    !asking &&
    !continuing.length &&
    !planned.length &&
    !localLibrary.data?.length &&
    !season.length &&
    !trending.length;

  const day = useHomeStore((state) => state.day);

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
            <FeaturedShow
              info={fresh}
              controls={
                <SpotlightSwitcher
                  index={safeSpotlightIndex}
                  total={spotlightPool.length}
                  onPrev={() =>
                    setSpotlightIndex((i) => (i - 1 + spotlightPool.length) % Math.max(1, spotlightPool.length))
                  }
                  onNext={() => setSpotlightIndex((i) => (i + 1) % Math.max(1, spotlightPool.length))}
                />
              }
            />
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
              menu={(card) => <ContinueMenu card={card} />}
            >
              {(card) => <ContinueItem card={card} />}
            </Rail>
          )}
        </>
      )}

      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}

      {(localLibrary.data?.length ?? 0) > 0 && (
        <Rail
          id="local-library"
          title={t('local:title')}
          to="/library"
          items={localLibrary.data ?? []}
          keyOf={(entry) => String(entry.anilist_id)}
          menu={(entry) => <CardMenu show={entry.anilist_id} />}
        >
          {(entry) => <ShowItem id={entry.anilist_id} info={entry.info} />}
        </Rail>
      )}

      {listing(
        t('season'),
        'season',
        season,
        <Rail
          id="season"
          title={t('season')}
          to="/browse"
          items={airingOn(season, day)}
          keyOf={byId}
          empty={day === ALL_DAYS ? undefined : t('nothing_airs', { day: weekday(day, 'long', i18n.language) })}
          frame={(row) => (
            <DayFilter day={day} onChange={(next) => useHomeStore.setState({ day: next })}>
              {row}
            </DayFilter>
          )}
          menu={(info) => <CardMenu show={info.anilist_id} />}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.season(info)} />}
        </Rail>,
      )}

      {listing(
        t('trending'),
        'trending',
        trending,
        <Rail
          id="trending"
          title={t('trending')}
          to="/browse?list=trending"
          items={trending}
          keyOf={byId}
          menu={(info) => <CardMenu show={info.anilist_id} />}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.trending(info)} />}
        </Rail>,
      )}

      {(popular.data?.shows.length ?? 0) > 0 && (
        <Rail
          id="popular"
          title={t('popular')}
          to="/discover"
          items={popular.data?.shows ?? []}
          keyOf={byId}
          menu={(info) => <CardMenu show={info.anilist_id} />}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.trending(info)} />}
        </Rail>
      )}

      {(upcoming.data?.shows.length ?? 0) > 0 && (
        <Rail
          id="upcoming"
          title={t('upcoming')}
          to="/discover"
          items={upcoming.data?.shows ?? []}
          keyOf={byId}
          menu={(info) => <CardMenu show={info.anilist_id} />}
        >
          {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.trending(info)} />}
        </Rail>
      )}

      {planned.length > 0 && (
        <Rail
          id="watchlist"
          title={t('watchlist')}
          items={planned}
          keyOf={(show) => String(show.anilist_id)}
          menu={(show) => <CardMenu show={show.anilist_id} />}
        >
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
