// SPDX-License-Identifier: GPL-3.0-or-later
// The five lists (docs/02, My List).
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { ChevronDown, HardDrive, ListChecks } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { ShowCard } from '../../api/bindings/ShowCard';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { commands } from '../../api/commands';
import { openSearch } from '../../app/search';
import { keyIsTaken, layerIsOpen } from '../../app/useShortcuts';
import { CARD } from '../../components/card';
import { LoadError } from '../../components/LoadError';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { ShowPreview, useQuickView } from '../../features/home/showCards';
import { RemoveDialog } from '../../components/RemoveDialog';
import { ScoreDatesDialog } from '../../components/ScoreDatesDialog';
import { ScreenHeading } from '../../components/ScreenHeading';
import { useHeldError } from '../../components/useHeldError';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Input } from '../../components/ui/Input';
import { Menu, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { Segmented } from '../../components/ui/Segmented';
import { Skeleton } from '../../components/ui/Skeleton';
import { Tabs } from '../../components/ui/Tabs';
import { useHeldFocus } from '../../components/useHeldFocus';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { arrange, SORTS, type Named, type Sort } from '../../features/library/arrange';
import { useLibraryStore } from '../../features/library/store';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { LIST_STATUSES } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { catalogQuery } from '../../features/show/show';
import { useShowActions } from '../../features/show/useShowActions';
import { COLUMNS, EntryCard, EntryMenu, EntryRow, SelectRow, TABLE, TableRow } from './entries';
import { SelectBar } from './SelectBar';

const STATUSES = Object.keys(LIST_STATUSES) as LibraryStatus[];

// Named in full, so that the check of the translation files finds them.
const ORDERS = {
  watched: 'sorts.watched',
  title: 'sorts.title',
  score: 'sorts.score',
  progress: 'sorts.progress',
  added: 'sorts.added',
} as const satisfies Record<Sort, string>;

interface Asked {
  kind: 'score' | 'remove';
  item: Named;
  /** Where the show stood in the list. */
  at: number;
  open: boolean;
  /** Each opening is a form of its own. */
  openings: number;
}

/** The dialog that is open for a show of the list, which may have moved or gone since. */
function EntryDialog({
  asked: { kind, item, open },
  onOpenChange,
  returnFocus,
}: {
  asked: Asked;
  onOpenChange: (open: boolean) => void;
  returnFocus: () => HTMLElement | null;
}) {
  const show = { anilist: item.show.anilist_id };
  const actions = useShowActions(show);
  // The entry as it is now, also once it is on another list.
  const current = useQuery({ ...catalogQuery(show), enabled: kind === 'score' });
  const gone = current.data && !current.isFetching && !current.data.library;

  if (kind === 'remove') {
    return (
      <RemoveDialog
        title={item.title}
        open={open}
        onOpenChange={onOpenChange}
        onRemove={actions.remove}
        returnFocus={returnFocus}
      />
    );
  }
  return (
    <ScoreDatesDialog
      title={item.title}
      entry={current.data?.library ?? item.entry}
      open={open && !gone}
      onOpenChange={onOpenChange}
      onSave={actions.change}
      returnFocus={returnFocus}
    />
  );
}

export function WatchlistScreen() {
  const { t, i18n } = useTranslation(['library', 'nav', 'common', 'local']);
  const localMap = useLocalAvailabilityMap();
  const { tab, sort, view, filter, onDiskOnly } = useLibraryStore();
  // Which shows are chosen, while several are looked for.
  const [chosen, setChosen] = useState<ReadonlySet<AnilistId>>();
  const [choosingOn, setChoosingOn] = useState(tab);
  if (choosingOn !== tab) {
    setChoosingOn(tab);
    setChosen(undefined);
  }
  const list = useQuery({
    queryKey: ['library_list', tab],
    queryFn: () => commands.library_list({ status: tab }),
    // So that the tabs keep their counts while another list is read.
    placeholderData: keepPreviousData,
  });
  const naming = useNaming();
  const counts = list.data?.counts;
  const all = list.data && !list.isPlaceholderData ? list.data.entries : undefined;
  const error = useHeldError({ error: list.error, data: all, isFetching: list.isFetching }, tab);
  const entries =
    all &&
    arrange(
      all
        .filter((item) => !onDiskOnly || localMap.get(item.show.anilist_id)?.availability.has_files === true)
        .map((item) => ({ ...item, title: naming(item.show.info, item.show.title) })),
      sort,
      filter,
      i18n.language,
    );

  const { look, quickView } = useQuickView();
  const root = useRef<HTMLDivElement>(null);
  const filterField = useRef<HTMLInputElement>(null);
  const [asked, setAsked] = useState<Asked>();
  const ask = (kind: Asked['kind'], item: Named) => () =>
    setAsked((before) => ({
      kind,
      item,
      at: entries?.findIndex((one) => one.show.anilist_id === item.show.anilist_id) ?? 0,
      open: true,
      openings: (before?.openings ?? 0) + 1,
    }));

  /** The show the dialog was about, else what stands where it stood. */
  const returnFocus = () => {
    const found = (selector: string) => root.current?.querySelector<HTMLElement>(selector);
    return (
      (asked &&
        (found(`[data-show="${asked.item.show.anilist_id}"] button`) ??
          found(`[aria-posinset="${asked.at + 1}"] button`) ??
          found(`[aria-posinset="${asked.at}"] button`))) ??
      found('h1') ??
      null
    );
  };

  // A card or the whole list can go while it has the focus, such as after a change of status.
  // The list gives it to a neighbour itself. With the list gone, the heading has it.
  const [held, holding] = useHeldFocus();
  useLayoutEffect(() => {
    if (held.current && document.activeElement === document.body) {
      root.current?.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  });

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (keyIsTaken(event) || layerIsOpen()) return;
      if (event.key !== 'Tab' || !event.ctrlKey || event.altKey || event.metaKey) return;
      event.preventDefault();
      const step = event.shiftKey ? -1 : 1;
      const at = (STATUSES.indexOf(useLibraryStore.getState().tab) + step + STATUSES.length) % STATUSES.length;
      root.current?.querySelectorAll<HTMLElement>('[role="tab"]')[at]?.focus();
      useLibraryStore.setState({ tab: STATUSES[at] });
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // What the filter left of the list, for a screen reader, which is not looking at it.
  const found =
    !(filter.trim() || onDiskOnly) || !all?.length
      ? ''
      : entries?.length
        ? t('count', { count: entries.length })
        : t('no_match');

  const tabs = STATUSES.map((status) => ({
    value: status,
    label: (
      <>
        {t(LIST_STATUSES[status])}
        {counts && (
          <>
            {' '}
            <span className="ms-2 text-numeric">{new Intl.NumberFormat(i18n.language).format(counts[status])}</span>
          </>
        )}
      </>
    ),
  }));

  const entryProps = (item: Named) => ({ item, onScore: ask('score', item), onRemove: ask('remove', item) });
  const menu = (item: Named) => <EntryMenu {...entryProps(item)} />;
  /** What the cards of the other screens are made of. */
  const cardOfItem = (item: Named): ShowCard => ({
    show: item.show,
    availability: localMap.get(item.show.anilist_id)?.availability ?? null,
    status: item.entry.status,
    next:
      item.next === null
        ? null
        : {
            episode: item.next,
            file_id: item.file_id,
            position: item.started ? 1 : 0,
            duration: null,
            mode: item.mode,
            new: item.new,
          },
    airing: null,
  });
  const keyOf = (item: Named) => String(item.show.anilist_id);

  let shown;
  if (error && !all) {
    shown = <LoadError error={error} busy={list.isFetching} onAction={() => void list.refetch()} />;
  } else if (!all || !entries) {
    shown = (
      <Waiting on="computer">
        {view === 'grid' ? (
          <CardGridSkeleton />
        ) : (
          <div className="flex flex-col gap-2">
            {Array.from({ length: 8 }, (_, at) => (
              <Skeleton key={at} className="h-11 w-full rounded-sm" />
            ))}
          </div>
        )}
      </Waiting>
    );
  } else if (!all.length) {
    shown = (
      <EmptyState
        message={t('empty_tab')}
        action={
          <Button variant="primary" onClick={() => openSearch()}>
            {t('nav:search')}
          </Button>
        }
      />
    );
  } else if (!entries.length) {
    shown = (
      <EmptyState
        size="sm"
        message={t('no_match')}
        action={
          <Button
            onClick={() => {
              useLibraryStore.setState({ filter: '', onDiskOnly: false });
              filterField.current?.focus();
            }}
          >
            {t('clear_filter')}
          </Button>
        }
      />
    );
  } else if (chosen) {
    const ids = entries.map(({ show }) => show.anilist_id);
    // One that has left the list since, or that the filter hides, is not acted on.
    const acted = ids.filter((id) => chosen.has(id));
    shown = (
      <div className="flex flex-col gap-4">
        <VirtualRows key={`select-${tab}`} label={t(LIST_STATUSES[tab])} items={entries} keyOf={keyOf} rowHeight={60}>
          {(item) => {
            const id = item.show.anilist_id;
            return (
              <SelectRow
                item={item}
                selected={chosen.has(id)}
                onToggle={() =>
                  setChosen((before) => {
                    const next = new Set(before);
                    if (!next.delete(id)) next.add(id);
                    return next;
                  })
                }
              />
            );
          }}
        </VirtualRows>
        <SelectBar
          chosen={acted}
          from={tab}
          all={acted.length === ids.length}
          onAll={() => setChosen(new Set(ids))}
          onNone={() => setChosen(new Set())}
          onDone={() => setChosen(undefined)}
        />
      </div>
    );
  } else if (view === 'table') {
    shown = (
      <div className="@container flex flex-col gap-1">
        <div aria-hidden="true" className="flex gap-1 text-caption text-text-muted">
          <span className={`${TABLE} min-w-0 flex-1 px-3`}>
            <span />
            <span>{t('columns.title')}</span>
            <span>{t('columns.score')}</span>
            <span>{t('columns.progress')}</span>
            <span>{t('columns.format')}</span>
          </span>
          <span className="w-24 shrink-0 controller:w-27" />
        </div>
        <VirtualRows
          key={`table-${tab}`}
          label={t(LIST_STATUSES[tab])}
          items={entries}
          keyOf={keyOf}
          menu={menu}
          rowHeight={60}
        >
          {(item) => (
            <div data-show={item.show.anilist_id}>
              <TableRow {...entryProps(item)} />
            </div>
          )}
        </VirtualRows>
      </div>
    );
  } else if (view === 'grid') {
    shown = (
      <VirtualRows
        key={`grid-${tab}`}
        label={t(LIST_STATUSES[tab])}
        items={entries}
        keyOf={keyOf}
        menu={menu}
        cards="poster"
        rowHeight={CARD.height}
        preview={(item) => <ShowPreview card={cardOfItem(item)} onMore={look} />}
        onQuickView={(item) => look(cardOfItem(item))}
      >
        {(item) => (
          <div data-show={item.show.anilist_id}>
            <EntryCard item={item} />
          </div>
        )}
      </VirtualRows>
    );
  } else {
    shown = (
      <div className="@container flex flex-col gap-1">
        {/* Each cell says its column itself, so the header is for the eye. */}
        <div aria-hidden="true" className="flex gap-1 text-caption text-text-muted">
          <span className={`${COLUMNS} min-w-0 flex-1 px-3`}>
            <span>{t('columns.title')}</span>
            <span>{t('columns.score')}</span>
            <span>{t('columns.progress')}</span>
            <span>{t('columns.started')}</span>
            <span>{t('columns.finished')}</span>
          </span>
          <span className="size-9 shrink-0 controller:size-12" />
        </div>
        <VirtualRows
          key={`list-${tab}`}
          label={t(LIST_STATUSES[tab])}
          items={entries}
          keyOf={keyOf}
          menu={menu}
          rowHeight={44}
        >
          {(item) => (
            <div data-show={item.show.anilist_id}>
              <EntryRow {...entryProps(item)} />
            </div>
          )}
        </VirtualRows>
      </div>
    );
  }

  return (
    <div ref={root} className="flex flex-col gap-6" {...holding}>
      <ScreenHeading>{t('nav:watchlist')}</ScreenHeading>
      <Tabs
        label={t('tabs')}
        variant="segment"
        tabs={tabs}
        value={tab}
        onChange={(next) => useLibraryStore.setState({ tab: next as LibraryStatus })}
      >
        <div className="flex flex-col gap-4 pt-2">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <Menu
              trigger={
                <Button>
                  {t('sort_current', { order: t(ORDERS[sort]) })}
                  <ChevronDown />
                </Button>
              }
            >
              <MenuRadioGroup
                aria-label={t('sort')}
                value={sort}
                onValueChange={(next) => useLibraryStore.setState({ sort: next as Sort })}
              >
                {SORTS.map((one) => (
                  <MenuRadioItem key={one} value={one}>
                    {t(ORDERS[one])}
                  </MenuRadioItem>
                ))}
              </MenuRadioGroup>
            </Menu>
            <Segmented
              label={t('view')}
              hideLabel
              options={[
                { value: 'grid', label: t('grid') },
                { value: 'list', label: t('list') },
                { value: 'table', label: t('table') },
              ]}
              value={view}
              onChange={(next) => useLibraryStore.setState({ view: next })}
            />
            {localMap.size > 0 && (
              <Button
                variant={onDiskOnly ? 'secondary' : 'ghost'}
                icon={<HardDrive />}
                aria-pressed={onDiskOnly}
                onClick={() => useLibraryStore.setState({ onDiskOnly: !onDiskOnly })}
              >
                {t('on_disk')}
              </Button>
            )}
            <Input
              ref={filterField}
              className="ms-auto max-w-64 min-w-40 flex-1"
              label={t('filter')}
              hideLabel
              placeholder={t('filter')}
              value={filter}
              onChange={(event) => useLibraryStore.setState({ filter: event.target.value })}
            />
            {!chosen && !!entries?.length && (
              <Button icon={<ListChecks />} onClick={() => setChosen(new Set())}>
                {t('select.start')}
              </Button>
            )}
          </div>
          {/* Always there: a region that arrives with its text is not read out. */}
          <p role="status" className="sr-only">
            {found}
          </p>
          {shown}
        </div>
      </Tabs>
      {quickView}
      {asked && (
        <EntryDialog
          key={asked.openings}
          asked={asked}
          onOpenChange={(open) => setAsked((before) => before && { ...before, open })}
          returnFocus={returnFocus}
        />
      )}
    </div>
  );
}
