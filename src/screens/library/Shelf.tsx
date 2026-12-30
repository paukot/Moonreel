// SPDX-License-Identifier: GPL-3.0-or-later
// The shows of the library, as posters or as a table, with what narrows them.
import type { UseQueryResult } from '@tanstack/react-query';
import { Ellipsis, Search } from 'lucide-react';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryRoot } from '../../api/bindings/LibraryRoot';
import type { LocalShow } from '../../api/bindings/LocalShow';
import { CARD } from '../../components/card';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { ChoiceMenu, OneOf, SeveralOf } from '../../components/ChoiceMenu';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { ChipGroup } from '../../components/ui/Chip';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { ListRow } from '../../components/ui/ListRow';
import { Menu, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { Segmented } from '../../components/ui/Segmented';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { ShowMenu, ShowPoster, ShowPreview, useQuickView, usePoster } from '../../features/home/showCards';
import {
  arrangeShelf,
  episodesHere,
  episodesOut,
  formatsOf,
  NO_SHELF_FILTERS,
  resolutionsOf,
  SHELF_SORTS,
  sizeOf,
  useShelfStore,
  type NamedLocal,
  type ShelfFilters,
  type ShelfSort,
} from '../../features/local/shelf';
import { FORMATS } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { byteSize } from '../../features/units';

const SORT_NAMES = {
  recent: 'sorts.recent',
  title: 'sorts.title',
  score: 'sorts.score',
  year: 'sorts.year',
  episodes: 'sorts.episodes',
  size: 'sorts.size',
} as const satisfies Record<ShelfSort, string>;

const ROW = 44;

const change = (some: Partial<ShelfFilters>) =>
  useShelfStore.setState(({ filters }) => ({ filters: { ...filters, ...some } }));

export function Shelf({ shows, roots }: { shows: UseQueryResult<LocalShow[]>; roots: readonly LibraryRoot[] }) {
  const { t, i18n } = useTranslation('local');
  const { view, sort, filters } = useShelfStore();
  const naming = useNaming();
  const error = useHeldError(shows);
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  const { look, quickView } = useQuickView();
  const named = useMemo(
    () => shows.data?.map((show) => ({ ...show, title: naming(show.card.show.info, show.card.show.title) })),
    [shows.data, naming],
  );
  const found = useMemo(
    () => named && arrangeShelf(named, filters, sort, i18n.language),
    [named, filters, sort, i18n.language],
  );

  if (error && !shows.data) {
    return (
      <div {...holdingRetry}>
        <LoadError error={error} busy={shows.isFetching} onAction={() => void shows.refetch()} />
      </div>
    );
  }
  if (!named || !found) {
    return (
      <Waiting on="computer">
        <CardGridSkeleton />
      </Waiting>
    );
  }

  const list = {
    label: t('views.shows'),
    items: found,
    keyOf: ({ card }: NamedLocal) => String(card.show.anilist_id),
    menu: ({ card }: NamedLocal) => <ShowMenu card={card} onMore={look} />,
    onQuickView: ({ card }: NamedLocal) => look(card),
  };
  return (
    <div className="flex flex-col gap-4">
      <FilterLine shows={named} roots={roots} />
      <p role="status" className="text-text-secondary">
        {t('show_count', { count: found.length })}
      </p>
      {found.length === 0 ? (
        <EmptyState
          message={t('empty_filtered')}
          action={
            <Button onClick={() => useShelfStore.setState({ filters: NO_SHELF_FILTERS })}>{t('filters.clear')}</Button>
          }
        />
      ) : view === 'grid' ? (
        <VirtualRows
          key="grid"
          {...list}
          cards="poster"
          rowHeight={CARD.height}
          preview={({ card }) => <ShowPreview card={card} onMore={look} />}
        >
          {({ card }) => <ShowPoster card={card} onMore={look} />}
        </VirtualRows>
      ) : (
        <div className="@container flex flex-col gap-1">
          {/* Each cell says its column itself, so the header is for the eye. */}
          <div aria-hidden="true" className="flex gap-1 text-caption text-text-muted">
            <span className={`${COLUMNS} min-w-0 flex-1 px-3`}>
              <span>{t('columns.title')}</span>
              <span>{t('columns.episodes')}</span>
              <span>{t('columns.size')}</span>
              <span>{t('columns.added')}</span>
            </span>
            <span className="size-9 shrink-0 controller:size-12" />
          </div>
          <VirtualRows key="table" {...list} rowHeight={ROW}>
            {(show) => <TableRow show={show} onMore={look} />}
          </VirtualRows>
        </div>
      )}
      {quickView}
    </div>
  );
}

function FilterLine({ shows, roots }: { shows: readonly NamedLocal[]; roots: readonly LibraryRoot[] }) {
  const { t } = useTranslation(['local', 'show', 'common']);
  const { view, sort, filters } = useShelfStore();
  const formats = useMemo(() => formatsOf(shows, Object.keys(FORMATS) as (keyof typeof FORMATS)[]), [shows]);
  const resolutions = useMemo(() => resolutionsOf(shows), [shows]);
  const only = [
    { value: 'dualAudio', label: t('filters.dual_audio') },
    { value: 'incomplete', label: t('filters.incomplete') },
  ] as const;

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Input
        type="search"
        className="min-w-48 flex-1 @md:max-w-80"
        label={t('filter_placeholder')}
        hideLabel
        icon={<Search />}
        placeholder={t('filter_placeholder')}
        value={filters.text}
        onValueChange={(text) => change({ text })}
      />
      {formats.length > 1 && (
        <SeveralOf
          name={t('filters.format')}
          options={formats.map((format) => ({ value: format, label: t(FORMATS[format]) }))}
          value={filters.formats}
          onChange={(next) => change({ formats: next })}
        />
      )}
      <OneOf
        name={t('filters.watch')}
        options={[
          { value: 'unstarted', label: t('watch.unstarted') },
          { value: 'started', label: t('watch.started') },
          { value: 'finished', label: t('watch.finished') },
        ]}
        value={filters.watch}
        onChange={(next) => change({ watch: next as ShelfFilters['watch'] })}
      />
      {roots.length > 1 && (
        <OneOf
          name={t('filters.folder')}
          options={roots.map(({ id, label }) => ({ value: String(id), label }))}
          value={filters.root === null ? null : String(filters.root)}
          onChange={(next) => change({ root: next === null ? null : Number(next) })}
        />
      )}
      {resolutions.length > 1 && (
        <SeveralOf
          name={t('filters.resolution')}
          options={resolutions.map((one) => ({ value: one, label: one }))}
          value={filters.resolutions}
          onChange={(next) => change({ resolutions: next })}
        />
      )}
      <ChipGroup
        label={t('filters.only')}
        hideLabel
        multiple
        options={only}
        value={only.map(({ value }) => value).filter((value) => filters[value])}
        onChange={(on) => change({ dualAudio: on.includes('dualAudio'), incomplete: on.includes('incomplete') })}
      />
      <div className="ms-auto flex flex-wrap items-center gap-2">
        <ChoiceMenu words={t('common:choice.set', { name: t('sort'), value: t(SORT_NAMES[sort]) })}>
          <MenuRadioGroup
            aria-label={t('sort')}
            value={sort}
            onValueChange={(next) => useShelfStore.setState({ sort: next as ShelfSort })}
          >
            {SHELF_SORTS.map((one) => (
              <MenuRadioItem key={one} value={one}>
                {t(SORT_NAMES[one])}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </ChoiceMenu>
        <Segmented
          label={t('view')}
          hideLabel
          options={[
            { value: 'grid', label: t('grid') },
            { value: 'table', label: t('table') },
          ]}
          value={view}
          onChange={(next) => useShelfStore.setState({ view: next })}
        />
      </div>
    </div>
  );
}

/** Where the table is too narrow for all four, the title takes a line above the others. */
const COLUMNS =
  'grid grid-cols-3 items-center gap-x-3 *:first:col-span-3 @min-[42rem]:grid-cols-[minmax(0,1fr)_9rem_7rem_8rem] @min-[42rem]:*:first:col-span-1';

function TableRow({ show, onMore }: { show: NamedLocal; onMore: Parameters<typeof ShowPoster>[0]['onMore'] }) {
  const { t, i18n } = useTranslation('local');
  const { card, title } = show;
  const { lang, onClick } = usePoster({ card, onMore });
  const here = episodesHere(show);
  const total = episodesOut(show);
  const added = card.availability?.last_added_at;
  const cells = [
    ['cell.episodes', total === null ? String(here) : t('of_total', { here, total })],
    ['cell.size', byteSize(sizeOf(show))],
    ['cell.added', added ? new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }).format(added * 1000) : ''],
  ] as const;
  return (
    <ListRow
      show={card.show.anilist_id}
      onClick={onClick}
      actions={
        <Menu trigger={<IconButton label={t('menu_of', { title })} icon={<Ellipsis />} />}>
          <ShowMenu card={card} onMore={onMore} />
        </Menu>
      }
    >
      <span className={COLUMNS}>
        <span lang={lang} title={title} className="truncate">
          {title}
        </span>
        {cells.map(([name, value]) => (
          <span key={name} className="text-numeric wrap-anywhere text-text-secondary">
            <span aria-hidden="true">{value}</span>
            <span className="sr-only">{t(name, { value })}</span>
          </span>
        ))}
      </span>
    </ListRow>
  );
}
