// SPDX-License-Identifier: GPL-3.0-or-later
// What the source has for a title (docs/02, Search).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
import type { Mode } from '../../api/bindings/Mode';
import type { SourceShow } from '../../api/bindings/SourceShow';
import { commands } from '../../api/commands';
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
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { showPath, wantedShow } from '../../features/show/show';
import { exactMatches } from './exactMatches';

/** A card and its two lines of title (DESIGN.md, Layout). */
const CARD_WIDTH = 148;
const CARD_HEIGHT = 278;
const CARD_GAP = 16;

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
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('search')}</ScreenHeading>
      <EmptyState
        message={t('search:empty')}
        action={
          <Button variant="primary" onClick={() => focusSearch()}>
            {t('common:search_for_show')}
          </Button>
        }
      />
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

  const shows = results.data && (exact ? exactMatches(query, results.data) : results.data);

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

const keyOf = (show: SourceShow) => JSON.stringify(show.source_ref);

function Grid({ shows }: { shows: SourceShow[] }) {
  const { t } = useTranslation(['search', 'show']);
  const navigate = useNavigate();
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
        const show = wantedShow(found.anilist_id, found.local_id);
        return (
          <PosterCard
            // A card is named by its title, and a source may leave one empty.
            title={found.title || t('show:untitled')}
            onClick={show ? () => void navigate(showPath(show)) : undefined}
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
