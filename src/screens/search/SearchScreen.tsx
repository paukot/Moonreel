// SPDX-License-Identifier: GPL-3.0-or-later
// What the source has for a title (docs/02, Search).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleHelp } from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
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

/** A card and its two lines of title (DESIGN.md, Layout). */
const CARD_WIDTH = 148;
const CARD_HEIGHT = 278;
const CARD_GAP = 16;
/** `catalog_match_results` asks AniList for this many titles a call. */
const TITLES_A_CALL = 20;
/** Between two calls of it, while it is not complete. */
const MATCH_AGAIN_MS = 1000;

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

  // Whether the version is known, told by the same draw that names it.
  return query ? <Results query={query} {...choices} settled={!settingsPending} onChange={choose} /> : <Prompt />;
}

function Prompt() {
  const { t } = useTranslation(['nav', 'search', 'common']);
  const recent = useQuery(recentSearchesQuery);
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('search')}</ScreenHeading>
      {recent.data?.length ? (
        <RecentSearches queries={recent.data} />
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
      ) : results.isError ? (
        <LoadError error={results.error} onAction={() => void results.refetch()} />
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
  match?: MatchedResult;
}

/** Exact match compares the source's own titles. */
const named = (found: Found) => ({ title: found.show.title, found });

const keyOf = ({ show }: Found) => JSON.stringify(show.source_ref);

/**
 * What AniList has for each result, in the order of `results`. It is asked for after the
 * results are on screen, and again while it has not got through all of them.
 */
function useMatches(results: SourceShow[] | undefined): MatchedResult[] | undefined {
  const calls = Math.ceil((results?.length ?? 0) / TITLES_A_CALL) + 1;
  return useQuery({
    queryKey: ['catalog_match_results', results?.map((show) => JSON.stringify(show.source_ref))],
    queryFn: () => commands.catalog_match_results(results!),
    enabled: !!results?.length,
    refetchInterval: ({ state }) =>
      // No more than the list takes: AniList may be out of reach, and then it stays so.
      state.data?.complete === false && state.dataUpdateCount < calls ? MATCH_AGAIN_MS : false,
  }).data?.results;
}

function Grid({ shows }: { shows: Found[] }) {
  const { t } = useTranslation(['search', 'show', 'common']);
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';

  // A guess is confirmed by the host before its page is shown: the source or the user may
  // have said what the result is since it was made.
  async function open({ show, match }: Found) {
    const anilist = match?.anilist_id ?? show.anilist_id;
    const local = match?.local_id ?? show.local_id;
    try {
      const wanted =
        anilist !== null && local !== null && match && match.confidence !== null
          ? await commands.catalog_open_result(show, {
              anilist_id: anilist,
              confidence: match.confidence,
              tentative: match.outcome === 'tentative',
            })
          : wantedShow(anilist, local);
      if (wanted) await navigate(showPath(wanted));
    } catch (error) {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    }
  }

  return (
    <VirtualRows
      label={t('results')}
      items={shows}
      keyOf={keyOf}
      rowHeight={CARD_HEIGHT}
      gap={CARD_GAP}
      cardWidth={CARD_WIDTH}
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
                ? { icon: <CircleHelp />, label: t('common:check_match') }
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
