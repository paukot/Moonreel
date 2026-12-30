// SPDX-License-Identifier: GPL-3.0-or-later
// My Library (docs/02-screens-and-flows.md): local read-only collection + unmatched review.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleHelp, FolderOpen, FolderPlus, HardDrive, Play, RefreshCw, Search, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LocalGroup } from '../../api/bindings/LocalGroup';
import type { LocalShowSummary } from '../../api/bindings/LocalShowSummary';
import { commands } from '../../api/commands';
import { ASKED_ANEW, UNTIL_TOLD } from '../../app/lifetimes';
import { CARD } from '../../components/card';
import { PosterGridSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Input } from '../../components/ui/Input';
import { Select } from '../../components/ui/Select';
import { Tabs } from '../../components/ui/Tabs';
import { showToast } from '../../components/ui/toasts';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { CardMenu } from '../../features/home/CardMenu';
import { ShowItem } from '../../features/home/cards';
import { play } from '../../features/player/play';
import { cardFacts } from '../../features/show/facts';
import { byteSize } from '../../features/units';
import {
  localAvailabilityQuery,
  localRootsQuery,
  localUnmatchedQuery,
  useAddLibraryRoot,
  useMatchLocalGroup,
  usePurgeMissingFiles,
  useRemoveLibraryRoot,
  useScanLocalLibrary,
} from '../../features/local/queries';
import { useScanStore } from '../../features/local/scanStore';

type LibraryTab = 'all' | 'tv' | 'movies' | 'ova' | 'unmatched';
type SortBy = 'recent' | 'title' | 'score' | 'year' | 'episodes';

export function LocalLibraryScreen() {
  const { t } = useTranslation(['local', 'nav']);
  const [tab, setTab] = useState<LibraryTab>('all');
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState<SortBy>('title');

  const roots = useQuery(localRootsQuery);
  const availability = useQuery(localAvailabilityQuery);
  const unmatched = useQuery(localUnmatchedQuery);

  const scan = useScanLocalLibrary();
  const scanProgress = useScanStore((state) => state.progress);
  const addRoot = useAddLibraryRoot();
  const removeRoot = useRemoveLibraryRoot();
  const purgeMissing = usePurgeMissingFiles();

  const stats = useMemo(() => {
    const all = availability.data ?? [];
    let episodes = 0;
    let totalBytes = 0;
    let missingCount = 0;
    for (const entry of all) {
      episodes += entry.availability.episode_count + entry.availability.movie_count;
      totalBytes += entry.availability.total_bytes;
      missingCount += entry.availability.missing_count;
    }
    return { shows: all.length, episodes, totalBytes, missingCount };
  }, [availability.data]);

  const handleScan = () => {
    scan.mutate(undefined, {
      onSuccess: (summary) => {
        showToast({
          level: 'success',
          message: t('scan_done', {
            files: summary.files_found,
            groups: summary.groups_total,
            matched: summary.groups_matched,
          }),
        });
      },
    });
  };

  const handleAddFolder = () => {
    addRoot.mutate(undefined, {
      onSuccess: (added) => {
        if (added) handleScan();
      },
    });
  };

  const items = useMemo(() => {
    const all = availability.data ?? [];
    const needle = query.trim().toLowerCase();
    const filtered = all.filter((entry) => {
      if (tab === 'tv') {
        const fmt = entry.info?.format;
        if (fmt && fmt !== 'TV' && fmt !== 'TV_SHORT' && fmt !== 'ONA') return false;
        if (!fmt && entry.availability.movie_count > 0 && entry.availability.episode_count === 0) return false;
      } else if (tab === 'movies') {
        if (entry.info?.format !== 'MOVIE' && entry.availability.movie_count === 0) return false;
      } else if (tab === 'ova') {
        const fmt = entry.info?.format;
        if (fmt !== 'OVA' && fmt !== 'SPECIAL') return false;
      }
      if (!needle) return true;
      const hay = [entry.info?.title_english, entry.info?.title_romaji, entry.info?.title_native]
        .filter(Boolean)
        .join(' ')
        .toLowerCase();
      return hay.includes(needle);
    });

    return [...filtered].sort((a, b) => compareLocalShows(a, b, sort));
  }, [availability.data, query, sort, tab]);

  const unmatchedList = unmatched.data ?? [];
  const rootList = roots.data ?? [];
  const hasRoots = rootList.length > 0;

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <ScreenHeading>{t('title')}</ScreenHeading>
        <div className="flex flex-wrap items-center gap-2">
          <Button icon={<FolderPlus />} loading={addRoot.isPending} onClick={handleAddFolder}>
            {t('add_folder')}
          </Button>
          {hasRoots && (
            <Button variant="primary" icon={<RefreshCw />} loading={scan.isPending} onClick={handleScan}>
              {scan.isPending ? t('scanning') : t('scan')}
            </Button>
          )}
        </div>
      </div>

      {scanProgress && scanProgress.phase !== 'done' && (
        <div
          role="status"
          aria-live="polite"
          className="flex flex-wrap items-center gap-3 rounded-lg border border-accent/30 bg-accent-subtle px-4 py-2.5 text-caption text-text"
        >
          <RefreshCw className="size-4 shrink-0 animate-spin text-accent" aria-hidden="true" />
          <span className="font-medium">{scanProgress.root_label}</span>
          <span className="text-text-secondary">
            {scanProgress.phase === 'matching'
              ? t('scan_progress.matching', {
                  files: scanProgress.files_seen,
                  total: scanProgress.groups_total,
                })
              : t('scan_progress.walking')}
          </span>
        </div>
      )}

      {hasRoots && (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            {rootList.map((root) => (
              <div
                key={root.id}
                className="flex items-center gap-2 rounded-full border border-border bg-surface-2 px-3 py-1.5 text-caption text-text-secondary"
              >
                <HardDrive className="size-3.5 text-accent" aria-hidden="true" />
                <span className="max-w-80 truncate" title={root.path}>
                  {root.label}
                </span>
                <button
                  type="button"
                  aria-label={`${t('roots.remove')} ${root.label}`}
                  onClick={() => removeRoot.mutate(root.id)}
                  className="rounded-full p-0.5 text-text-muted hover:text-danger"
                >
                  <Trash2 className="size-3.5" aria-hidden="true" />
                </button>
              </div>
            ))}
          </div>
          {stats.shows > 0 && (
            <div className="flex flex-wrap items-center gap-3 text-caption text-text-muted">
              <span>
                {t('stats_summary', {
                  shows: stats.shows,
                  episodes: stats.episodes,
                  size: byteSize(stats.totalBytes),
                })}
              </span>
              {stats.missingCount > 0 && (
                <Button
                  variant="ghost"
                  loading={purgeMissing.isPending}
                  onClick={() =>
                    purgeMissing.mutate(undefined, {
                      onSuccess: (removed) =>
                        showToast({ level: 'success', message: t('missing_cleaned', { count: removed }) }),
                    })
                  }
                >
                  {t('clean_missing', { count: stats.missingCount })}
                </Button>
              )}
            </div>
          )}
        </div>
      )}

      {!roots.isPending && !hasRoots ? (
        <EmptyState
          message={t('no_folders')}
          action={
            <Button variant="primary" icon={<FolderPlus />} onClick={handleAddFolder}>
              {t('add_folder')}
            </Button>
          }
        />
      ) : (
        <Tabs
          label={t('title')}
          value={tab}
          onChange={(next) => setTab(next as LibraryTab)}
          tabs={[
            { value: 'all', label: t('tabs.all') },
            { value: 'tv', label: t('tabs.tv') },
            { value: 'movies', label: t('tabs.movies') },
            { value: 'ova', label: t('tabs.ova') },
            { value: 'unmatched', label: t('tabs.unmatched', { count: unmatchedList.length }) },
          ]}
        >
          <div className="flex flex-col gap-5 pt-3">
            {tab === 'unmatched' ? (
              <UnmatchedSection groups={unmatchedList} />
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-3">
                  <div className="w-72 max-w-full">
                    <Input
                      label={t('filter_placeholder')}
                      hideLabel
                      placeholder={t('filter_placeholder')}
                      value={query}
                      onValueChange={setQuery}
                    />
                  </div>
                  <div className="w-44">
                    <span id="library-sort-label" className="sr-only">
                      {t('sort.label')}
                    </span>
                    <Select
                      aria-labelledby="library-sort-label"
                      value={sort}
                      onChange={(next) => setSort(next as SortBy)}
                      options={[
                        { value: 'recent', label: t('sort.recent') },
                        { value: 'title', label: t('sort.title') },
                        { value: 'score', label: t('sort.score') },
                        { value: 'year', label: t('sort.year') },
                        { value: 'episodes', label: t('sort.episodes') },
                      ]}
                    />
                  </div>
                </div>

                {availability.isPending ? (
                  <Waiting on="computer">
                    <PosterGridSkeleton />
                  </Waiting>
                ) : items.length > 0 ? (
                  <VirtualRows
                    key={`${tab}-${sort}`}
                    label={t('title')}
                    items={items}
                    keyOf={(entry) => String(entry.anilist_id)}
                    rowHeight={CARD.height}
                    gap={CARD.gap}
                    cardWidth={CARD.width}
                    menu={(entry) => <CardMenu show={entry.anilist_id} />}
                  >
                    {(entry) => (
                      <ShowItem
                        id={entry.anilist_id}
                        info={entry.info}
                        facts={entry.info ? cardFacts(entry.info).join(' · ') || undefined : undefined}
                      />
                    )}
                  </VirtualRows>
                ) : (
                  <EmptyState
                    message={t('empty_filtered')}
                    action={
                      <Button
                        onClick={() => {
                          setQuery('');
                          setTab('all');
                        }}
                      >
                        {t('tabs.all')}
                      </Button>
                    }
                  />
                )}
              </>
            )}
          </div>
        </Tabs>
      )}
    </div>
  );
}

function UnmatchedSection({ groups }: { groups: LocalGroup[] }) {
  const { t } = useTranslation('local');
  if (groups.length === 0) {
    return <p className="text-body text-text-secondary">{t('unmatched.empty')}</p>;
  }
  return (
    <ul className="flex flex-col gap-3">
      {groups.map((group) => (
        <UnmatchedRow key={group.id} group={group} />
      ))}
    </ul>
  );
}

function UnmatchedRow({ group }: { group: LocalGroup }) {
  const { t } = useTranslation('local');
  const client = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [searchText, setSearchText] = useState(group.parsed_title);
  const [debouncedSearch, setDebouncedSearch] = useState(group.parsed_title);
  const match = useMatchLocalGroup();

  useEffect(() => {
    if (!editing) return;
    const trimmed = searchText.trim();
    const timer = setTimeout(() => setDebouncedSearch(trimmed), trimmed ? 300 : 0);
    return () => clearTimeout(timer);
  }, [editing, searchText]);

  const files = useQuery({
    queryKey: ['local_group_files', group.id],
    queryFn: () => commands.local_group_files(group.id),
    staleTime: UNTIL_TOLD,
    enabled: editing,
  });
  const candidates = useQuery({
    queryKey: ['unmatched_search', group.id, debouncedSearch],
    queryFn: () => commands.catalog_search_metadata(debouncedSearch),
    staleTime: ASKED_ANEW,
    enabled: editing && debouncedSearch.length > 0,
  });

  const handlePlayDirectly = async () => {
    const list = files.data ?? (await commands.local_group_files(group.id));
    const firstFile = list[0];
    if (!firstFile) return;
    void play(
      client,
      {
        show: { local: group.id },
        title: group.parsed_title,
        episode: firstFile.episode ?? '1',
        mode: 'sub',
        file_id: firstFile.id,
      },
      'beginning',
    );
  };

  const handleRevealDirectly = async () => {
    const list = files.data ?? (await commands.local_group_files(group.id));
    const firstFile = list[0];
    if (firstFile) {
      void commands.local_reveal_file(firstFile.id);
    }
  };

  return (
    <li className="flex flex-col gap-3 rounded-lg border border-border bg-surface-2 p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <p className="truncate text-heading text-text">{group.parsed_title}</p>
            <Badge icon={<CircleHelp />}>
              {group.match_status === 'needs_review' ? t('unmatched.needs_review') : t('unmatched.unmatched')}
            </Badge>
            {files.data && files.data.length > 0 && (
              <Badge icon={<HardDrive />}>{t('unmatched.files_count', { count: files.data.length })}</Badge>
            )}
          </div>
          <p className="truncate text-caption text-text-muted">{group.rel_path}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary" icon={<Play />} onClick={() => void handlePlayDirectly()}>
            {t('unmatched.play_directly')}
          </Button>
          <Button variant="ghost" icon={<FolderOpen />} onClick={() => void handleRevealDirectly()}>
            {t('show.reveal_folder')}
          </Button>
          <Button icon={<Search />} onClick={() => setEditing((open) => !open)}>
            {editing ? t('unmatched.cancel') : t('unmatched.match_action')}
          </Button>
        </div>
      </div>

      {editing && (
        <div className="flex flex-col gap-3 border-t border-border pt-3">
          <Input
            label={t('unmatched.search_placeholder')}
            hideLabel
            placeholder={t('unmatched.search_placeholder')}
            value={searchText}
            onValueChange={setSearchText}
          />
          {candidates.data && candidates.data.length > 0 && (
            <ul className="flex flex-col gap-2">
              {candidates.data.slice(0, 5).map((show) => (
                <li
                  key={show.anilist_id}
                  className="flex items-center justify-between gap-3 rounded-md bg-surface-3 px-3 py-2"
                >
                  <div className="min-w-0">
                    <p className="truncate text-label text-text">
                      {show.title_english ?? show.title_romaji ?? String(show.anilist_id)}
                    </p>
                    <p className="text-caption text-text-muted">
                      {[show.format, show.season_year].filter(Boolean).join(' ')}
                    </p>
                  </div>
                  <Button
                    variant="primary"
                    loading={match.isPending}
                    onClick={() => {
                      match.mutate(
                        { groupId: group.id, anilistId: show.anilist_id },
                        { onSuccess: () => setEditing(false) },
                      );
                    }}
                  >
                    {t('unmatched.pick')}
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </li>
  );
}

function compareLocalShows(a: LocalShowSummary, b: LocalShowSummary, sort: SortBy): number {
  if (sort === 'recent') return b.availability.last_added_at - a.availability.last_added_at;
  if (sort === 'score') return (b.info?.score ?? 0) - (a.info?.score ?? 0);
  if (sort === 'year') return (b.info?.season_year ?? 0) - (a.info?.season_year ?? 0);
  if (sort === 'episodes') return b.availability.episode_count - a.availability.episode_count;
  const titleA = a.info?.title_english ?? a.info?.title_romaji ?? String(a.anilist_id);
  const titleB = b.info?.title_english ?? b.info?.title_romaji ?? String(b.anilist_id);
  return titleA.localeCompare(titleB);
}
