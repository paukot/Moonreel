// SPDX-License-Identifier: GPL-3.0-or-later
// The catalog of AniList with every filter there is (docs/02, Browse). What is chosen is in the
// address and nowhere else, so that Back from a show finds the same list.
import { Building2 } from 'lucide-react';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { useSettings } from '../../app/queries';
import { CARD } from '../../components/card';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { RemovableChip } from '../../components/ui/Chip';
import { cn } from '../../components/ui/cn';
import { EmptyState } from '../../components/ui/EmptyState';
import { Segmented } from '../../components/ui/Segmented';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { exactMatches } from '../../features/browse/exactMatches';
import { NO_FILTERS, readFilters, writeFilters, type BrowseFilters } from '../../features/browse/filters';
import { useGenresAndTags, useResults } from '../../features/browse/results';
import { studioPath } from '../../features/catalog/people';
import { useFilterWords, type ActiveFilter } from '../../features/browse/words';
import { keyOfCard, ShowMenu, ShowPoster, ShowPreview, useQuickView } from '../../features/home/showCards';
import { GENRE_NAMES } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { FilterBar } from './FilterBar';
import { ResultRow, ROW_HEIGHT } from './ResultRow';

type View = 'grid' | 'list';

export function BrowseScreen() {
  const { t } = useTranslation(['browse', 'nav']);
  const [address, setAddress] = useSearchParams();
  const filters = useMemo(() => readFilters(address), [address]);
  const view: View = address.get('view') === 'list' ? 'list' : 'grid';
  const known = useGenresAndTags();
  const { active } = useFilterWords();
  const chips = active(filters);

  // Each choice takes the place of the one before, or Back would go through all of them.
  const go = (next: BrowseFilters, as: View) => {
    const written = writeFilters(next);
    if (as === 'list') written.set('view', as);
    setAddress(written, { replace: true });
  };
  const change = (some: Partial<BrowseFilters>) => go({ ...filters, ...some }, view);
  /** The words and the order have controls of their own, and stay. */
  const clear = () => change({ ...NO_FILTERS, text: filters.text, exact: filters.exact, sort: filters.sort });

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <ScreenHeading>{t('nav:browse')}</ScreenHeading>
        <Segmented
          label={t('view')}
          hideLabel
          options={[
            { value: 'grid', label: t('grid') },
            { value: 'list', label: t('list') },
          ]}
          value={view}
          onChange={(next) => go(filters, next)}
        />
      </div>
      <FilterBar
        filters={filters}
        onChange={change}
        genres={known.data?.genres ?? GENRE_NAMES}
        set={chips.length}
        onClear={clear}
      />
      <ActiveFilters chips={chips} studio={filters.studio} onChange={change} onClear={clear} />
      <Results
        filters={filters}
        view={view}
        onChange={change}
        // Where only the words are set, it is they that nothing fits.
        onClear={chips.length > 0 ? clear : () => change(NO_FILTERS)}
      />
    </div>
  );
}

function ActiveFilters({
  chips,
  studio,
  onChange,
  onClear,
}: {
  chips: readonly ActiveFilter[];
  studio: BrowseFilters['studio'];
  onChange: (change: Partial<BrowseFilters>) => void;
  onClear: () => void;
}) {
  const { t } = useTranslation('browse');
  const navigate = useNavigate();
  // A chip that is pressed goes with the focus in it.
  const holding = useFocusAfter(
    () => document.querySelector<HTMLElement>('#active-filters button') ?? document.querySelector('h1'),
  );
  return (
    <div {...holding} className="empty:hidden">
      {chips.length > 0 && (
        <ul id="active-filters" aria-label={t('active')} className="flex flex-wrap items-center gap-2">
          {chips.map(({ key, words, without }) => (
            <li key={key} className="flex max-w-full">
              <RemovableChip removeLabel={t('remove', { filter: words })} onRemove={() => onChange(without)}>
                {words}
              </RemovableChip>
            </li>
          ))}
          <li>
            <Button variant="ghost" onClick={onClear}>
              {t('clear')}
            </Button>
          </li>
          {studio && (
            <li className="flex max-w-full">
              <Button variant="ghost" icon={<Building2 />} onClick={() => void navigate(studioPath(studio.id))}>
                {t('about_studio', { name: studio.name })}
              </Button>
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

function Results({
  filters,
  view,
  onChange,
  onClear,
}: {
  filters: BrowseFilters;
  view: View;
  onChange: (change: Partial<BrowseFilters>) => void;
  onClear: () => void;
}) {
  const { t } = useTranslation('browse');
  const settings = useSettings();
  const naming = useNaming();
  const { text } = filters;
  const exact = text !== '' && (filters.exact ?? settings.data?.['search.exact'] ?? false);
  // What fits the words best is on the first page: the very same words are not on a later one.
  const results = useResults(filters, { firstPageOnly: exact });
  const { shows: found, more, askOn, isPlaceholderData: outdated } = results;
  const shows = useMemo(
    () => (exact ? found && exactMatches(text, found, ({ show }) => naming(show.info, show.title)) : found),
    [exact, found, naming, text],
  );
  const { look, quickView } = useQuickView();
  const error = useHeldError(
    { error: results.isFetchNextPageError ? null : results.error, data: found, isFetching: results.isFetching },
    writeFilters(filters).toString(),
  );
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  const looking = !found || outdated || (found.length === 0 && more);

  const status = error
    ? ''
    : looking || !shows
      ? t('searching')
      : more
        ? t('more_than', { number: shows.length })
        : t('count', { count: shows.length });

  const list = {
    label: t('shows'),
    items: shows ?? [],
    keyOf: keyOfCard,
    menu: (card: ShowCard) => <ShowMenu card={card} onMore={look} />,
    onQuickView: look,
    onNearEnd: askOn,
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-x-4 controller:min-h-12">
        <p role="status" className="text-text-secondary">
          {status}
        </p>
        {text && <Checkbox label={t('exact')} checked={exact} onChange={(next) => onChange({ exact: next })} />}
      </div>
      {error ? (
        <div {...holdingRetry}>
          <LoadError error={error} busy={results.isFetching} onAction={() => void results.refetch()} />
        </div>
      ) : !shows || (shows.length === 0 && looking) ? (
        <Waiting on="anilist">
          <CardGridSkeleton />
        </Waiting>
      ) : shows.length === 0 ? (
        <div className="flex flex-col items-center gap-2">
          <EmptyState
            message={text ? t('none_for', { query: text }) : t('none')}
            action={
              <Button variant="primary" onClick={onClear}>
                {t('clear')}
              </Button>
            }
          />
          {text && <p className="max-w-prose text-center text-text-secondary">{t(exact ? 'hint_exact' : 'hint')}</p>}
        </div>
      ) : (
        <div
          // What is there is of the filters before, until the answer comes.
          className={cn('transition-opacity duration-(--duration-base) ease-standard', outdated && 'opacity-60')}
        >
          {view === 'list' ? (
            <VirtualRows key="list" {...list} rowHeight={ROW_HEIGHT}>
              {(card) => <ResultRow card={card} onMore={look} />}
            </VirtualRows>
          ) : (
            <VirtualRows
              key="grid"
              {...list}
              cards="poster"
              rowHeight={CARD.height}
              preview={(card) => <ShowPreview card={card} onMore={look} />}
            >
              {(card) => <ShowPoster card={card} onMore={look} />}
            </VirtualRows>
          )}
        </div>
      )}
      {results.isFetchingNextPage && !!shows?.length && (
        <Waiting on="anilist">
          <CardGridSkeleton rows={1} />
        </Waiting>
      )}
      {results.isFetchNextPageError && (
        <LoadError
          error={results.error}
          busy={results.isFetchingNextPage}
          onAction={() => void results.fetchNextPage()}
        />
      )}
      {quickView}
    </div>
  );
}
