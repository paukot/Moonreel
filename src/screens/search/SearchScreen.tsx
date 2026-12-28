// SPDX-License-Identifier: GPL-3.0-or-later
// AniList metadata search with local availability badges (docs/02, Search).
import { useQuery } from '@tanstack/react-query';
import { HardDrive } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { commands } from '../../api/commands';
import { coverUrl } from '../../api/images';
import { useSettings } from '../../app/queries';
import { focusSearch } from '../../app/search';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { CARD } from '../../components/card';
import { PosterCard, PosterGridSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { EmptyState } from '../../components/ui/EmptyState';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { recentSearchesQuery } from '../../features/search/recent';
import { cardFacts, showTitle, titleLang } from '../../features/show/facts';
import { exactMatches } from './exactMatches';
import { RecentSearches } from './RecentSearches';

export function SearchScreen() {
  const [params, setParams] = useSearchParams();
  const query = params.get('q')?.trim() ?? '';
  const { data: settings, isPending: settingsPending } = useSettings();
  const exactParam = params.get('exact');
  const exact = exactParam === null ? (settings?.['search.exact'] ?? false) : exactParam === 'true';

  const setExact = (next: boolean) =>
    setParams(
      (now) => {
        now.set('exact', String(next));
        return now;
      },
      { replace: true },
    );

  if (!query) return <Prompt />;
  return <Results query={query} exact={exact} settled={!settingsPending} onExactChange={setExact} />;
}

function Prompt() {
  const { t } = useTranslation(['nav', 'search', 'common']);
  const recent = useQuery(recentSearchesQuery);
  const some = !!recent.data?.length;
  const had = useRef(false);
  useLayoutEffect(() => {
    if (had.current && !some && document.activeElement === document.body)
      document.querySelector<HTMLElement>('h1')?.focus();
    had.current = some;
  }, [some]);
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('search')}</ScreenHeading>
      {some ? (
        <RecentSearches queries={recent.data ?? []} />
      ) : (
        !recent.isPending && (
          <EmptyState
            message={t('search:empty')}
            action={
              <Button variant="primary" onClick={() => focusSearch()}>
                {t('common:search_for_show')}
              </Button>
            }
          />
        )
      )}
    </div>
  );
}

function Results({
  query,
  exact,
  settled,
  onExactChange,
}: {
  query: string;
  exact: boolean;
  settled: boolean;
  onExactChange: (next: boolean) => void;
}) {
  const { t } = useTranslation(['search', 'common']);
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const results = useQuery({
    queryKey: ['catalog_search_metadata', query],
    queryFn: () => commands.catalog_search_metadata(query),
    enabled: settled,
  });

  const error = useHeldError(results, query);
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  const found = results.data;
  const shows =
    found &&
    (exact
      ? exactMatches(
          query,
          found.map((info) => ({ title: showTitle(info, language) ?? '' })),
        )
          .map((matched) => found.find((info) => (showTitle(info, language) ?? '') === matched.title))
          .filter((info): info is ShowInfo => info !== undefined)
      : found);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <ScreenHeading>{t('results_for', { query })}</ScreenHeading>
        <Checkbox label={t('exact')} checked={exact} onChange={onExactChange} />
      </div>
      <p role="status" className="sr-only">
        {results.isPending ? t('searching') : shows ? t('count', { count: shows.length }) : ''}
      </p>
      {shows ? (
        shows.length > 0 ? (
          <Grid shows={shows} />
        ) : (
          <NoResults query={query} exact={exact} />
        )
      ) : error ? (
        <div {...holdingRetry}>
          <LoadError error={error} busy={results.isFetching} onAction={() => void results.refetch()} />
        </div>
      ) : (
        <Waiting>
          <PosterGridSkeleton />
        </Waiting>
      )}
    </div>
  );
}

const keyOf = (info: ShowInfo) => String(info.anilist_id);

function Grid({ shows }: { shows: ShowInfo[] }) {
  const { t } = useTranslation(['search', 'show', 'common', 'local']);
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const availability = useLocalAvailabilityMap();

  return (
    <VirtualRows
      label={t('results')}
      items={shows}
      keyOf={keyOf}
      rowHeight={CARD.height}
      gap={CARD.gap}
      cardWidth={CARD.width}
    >
      {(info) => {
        const title = showTitle(info, language) || t('show:untitled');
        const local = availability.get(info.anilist_id);
        return (
          <PosterCard
            title={title}
            lang={titleLang(title)}
            facts={cardFacts(info)}
            image={info.poster ? coverUrl(info.anilist_id, 'large') : undefined}
            color={info.cover_color ?? undefined}
            badge={
              local && local.availability.has_files
                ? {
                    icon: <HardDrive />,
                    label: t('local:badge.on_disk'),
                  }
                : undefined
            }
            onClick={() => void navigate(`/show/${info.anilist_id}`)}
          />
        );
      }}
    </VirtualRows>
  );
}

function NoResults({ query, exact }: { query: string; exact: boolean }) {
  const { t } = useTranslation(['search', 'common']);
  return (
    <div className="flex flex-col items-center gap-2">
      <EmptyState
        message={t('none', { query })}
        action={
          <Button variant="primary" onClick={() => focusSearch()}>
            {t('common:search_for_show')}
          </Button>
        }
      />
      <p className="max-w-prose text-center wrap-anywhere text-text-secondary">{t(exact ? 'hint_exact' : 'hint')}</p>
    </div>
  );
}
