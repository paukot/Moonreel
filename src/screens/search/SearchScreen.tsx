// SPDX-License-Identifier: GPL-3.0-or-later
// What the source has for a title (docs/02, Search).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleHelp } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate, useSearchParams } from 'react-router';
import type { MatchedResult } from '../../api/bindings/MatchedResult';
import type { Mode } from '../../api/bindings/Mode';
import type { SourceShow } from '../../api/bindings/SourceShow';
import { commands } from '../../api/commands';
import { coverUrl } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useEngineStatus, useSettings } from '../../app/queries';
import { focusSearch } from '../../app/search';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { CARD } from '../../components/card';
import { Listing } from './Listing';
import { PosterCard, PosterCardSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Banner } from '../../components/ui/Banner';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { EmptyState } from '../../components/ui/EmptyState';
import { RadioGroup } from '../../components/ui/RadioGroup';
import { showToast } from '../../components/ui/toasts';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { recentSearchesQuery } from '../../features/search/recent';
import { cardFacts, showTitle, titleLang } from '../../features/show/facts';
import { showPath, wantedShow } from '../../features/show/show';
import { exactMatches } from './exactMatches';
import { RecentSearches } from './RecentSearches';
import { useMatches } from '../../features/search/useMatches';

/** A card and its two lines of title (DESIGN.md, Layout). */

interface Choices {
  exact: boolean;
  mode: Mode;
}

export function SearchScreen() {
  const [params, setParams] = useSearchParams();
  const query = params.get('q')?.trim() ?? '';
  const { data: settings, isPending: settingsPending } = useSettings();
  // What was switched here goes before the settings. It stays in the address, so that Back
  // from a show finds the list as it was left.
  const exact = params.get('exact');
  const mode = params.get('mode');
  const choices: Choices = {
    exact: exact === null ? (settings?.['search.exact'] ?? false) : exact === 'true',
    mode: mode === 'sub' || mode === 'dub' ? mode : (settings?.['playback.mode'] ?? 'sub'),
  };
  const choose = (change: Partial<Choices>) =>
    setParams(
      (now) => {
        for (const [name, value] of Object.entries(change)) now.set(name, String(value));
        return now;
      },
      { replace: true },
    );

  const list = params.get('list');
  // What was typed goes before a list the address still names.
  if (!query) return list === 'season' || list === 'trending' ? <Listing list={list} /> : <Prompt />;
  // Whether the version is known, told by the same draw that names it.
  return <Results query={query} {...choices} settled={!settingsPending} onChange={choose} />;
}

function Prompt() {
  const { t } = useTranslation(['nav', 'search', 'common']);
  const recent = useQuery(recentSearchesQuery);
  const some = !!recent.data?.length;
  const had = useRef(false);
  useLayoutEffect(() => {
    // The list goes with its last search, and the button that had the focus with it.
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
        // Without the list, what to do is said all the same.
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
  mode,
  settled,
  onChange,
}: Choices & { query: string; settled: boolean; onChange: (change: Partial<Choices>) => void }) {
  const { t } = useTranslation(['search', 'common', 'show']);
  const client = useQueryClient();
  const { data: status, isPending: statusPending } = useEngineStatus();
  // Only such a source lists other shows for the other version (docs/02).
  const perMode = status?.mode_scope === 'all';
  const key = perMode ? mode : 'any';
  const results = useQuery({
    queryKey: ['engine_search', query, key],
    queryFn: () => commands.engine_search(query, { mode, exact: false }),
    // Both say which search this is: asked before them, the source would be asked twice.
    enabled: settled && !statusPending,
  });

  // The engine ends a search that a newer one replaces. Dropping it here keeps its end from
  // ever being seen, and asks again should it be wanted again.
  useEffect(() => {
    void client.cancelQueries({
      queryKey: ['engine_search'],
      predicate: (other) => other.queryKey[1] !== query || other.queryKey[2] !== key,
    });
  }, [client, query, key]);

  const error = useHeldError(results, JSON.stringify([query, key]));
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  const matched = useMatches(results.data);
  // In the order of the source, each with what AniList says of it once it has.
  const found = results.data
    ?.map((show, at): Found => ({ show, match: matched?.[at] }))
    .filter(({ match }) => match?.outcome !== 'hidden');
  const shows = found && (exact ? exactMatches(query, found.map(named)).map((one) => one.found) : found);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <ScreenHeading>{t('results_for', { query })}</ScreenHeading>
        <div className="flex flex-wrap items-center gap-4">
          {perMode && (
            <RadioGroup
              label={t('show:version')}
              hideLabel
              options={[
                { value: 'sub', label: t('show:sub') },
                { value: 'dub', label: t('show:dub') },
              ]}
              value={mode}
              onChange={(next) => onChange({ mode: next })}
            />
          )}
          <Checkbox label={t('exact')} checked={exact} onChange={(next) => onChange({ exact: next })} />
        </div>
      </div>
      {status?.mode === 'fallback' && <Banner level="info">{t('limited')}</Banner>}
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
          <div className="flex flex-wrap gap-4">
            {Array.from({ length: 5 }, (_, at) => (
              <PosterCardSkeleton key={at} />
            ))}
          </div>
        </Waiting>
      )}
    </div>
  );
}

interface Found {
  show: SourceShow;
  match: MatchedResult | undefined;
}

/** Exact match compares the source's own titles. */
const named = (found: Found) => ({ title: found.show.title, found });

const keyOf = ({ show }: Found) => JSON.stringify(show.source_ref);

function Grid({ shows }: { shows: Found[] }) {
  const { t } = useTranslation(['search', 'show', 'common']);
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';

  const { key: address } = useLocation();
  // Where the grid stands, nothing once it is gone: a late answer moves nobody from elsewhere.
  const standing = useRef<string>(undefined);
  useLayoutEffect(() => {
    standing.current = address;
    return () => {
      standing.current = undefined;
    };
  }, [address]);
  const opening = useRef(false);

  // A guess is confirmed by the host before its page is shown: the source or the user may
  // have said what the result is since it was made.
  async function open({ show, match }: Found, checking = false) {
    const anilist = match?.anilist_id ?? show.anilist_id;
    const local = match?.local_id ?? show.local_id;
    if (opening.current) return;
    opening.current = true;
    const from = standing.current;
    try {
      const wanted =
        anilist !== null && local !== null && match && match.confidence !== null
          ? await commands.catalog_open_result(show, {
              anilist_id: anilist,
              confidence: match.confidence,
              tentative: match.outcome === 'tentative',
            })
          : wantedShow(anilist, local);
      // The mark leads to the page with "Wrong show?" already open.
      const state = checking ? { checkMatch: true } : undefined;
      if (wanted && standing.current === from) await navigate(showPath(wanted), { state });
    } catch (error) {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    } finally {
      opening.current = false;
    }
  }

  return (
    <VirtualRows
      label={t('results')}
      items={shows}
      keyOf={keyOf}
      rowHeight={CARD.height}
      gap={CARD.gap}
      cardWidth={CARD.width}
    >
      {(found) => {
        const info = found.match?.show;
        // A card is named by its title, and a source may leave one empty.
        const title = (info && showTitle(info, language)) || found.show.title || t('show:untitled');
        return (
          <PosterCard
            title={title}
            lang={titleLang(title)}
            facts={info ? cardFacts(info) || undefined : undefined}
            image={info?.poster ? coverUrl(info.anilist_id, 'large') : undefined}
            badge={
              found.match?.outcome === 'tentative'
                ? {
                    icon: <CircleHelp />,
                    label: t('common:check_match'),
                    action: {
                      name: t('common:check_match_of', { title }),
                      onClick: () => void open(found, true),
                    },
                  }
                : undefined
            }
            onClick={() => void open(found)}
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
      <ul className="list-disc ps-5 text-text-secondary">
        <li>{t('hint.spelling')}</li>
        <li>{t('hint.japanese')}</li>
        {exact && <li>{t('hint.exact')}</li>}
      </ul>
    </div>
  );
}
