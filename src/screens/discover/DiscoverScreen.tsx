// SPDX-License-Identifier: GPL-3.0-or-later
// Miruro-inspired Discover subsite (docs/02-screens-and-flows.md): filtered AniList catalog
// with instant On Disk local availability badges.
import { useQuery } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import { CARD } from '../../components/card';
import { LoadError } from '../../components/LoadError';
import { PosterGridSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Input } from '../../components/ui/Input';
import { Select } from '../../components/ui/Select';
import { Switch } from '../../components/ui/Switch';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { ShowItem } from '../../features/home/cards';
import { discoverQuery, useLocalAvailabilityMap } from '../../features/local/queries';
import { cardFacts } from '../../features/show/facts';

const GENRES = [
  'Action',
  'Adventure',
  'Comedy',
  'Drama',
  'Fantasy',
  'Horror',
  'Mecha',
  'Music',
  'Mystery',
  'Psychological',
  'Romance',
  'Sci-Fi',
  'Slice of Life',
  'Sports',
  'Supernatural',
  'Thriller',
];

export function DiscoverScreen() {
  const { t } = useTranslation(['local', 'nav', 'show']);
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [genre, setGenre] = useState('');
  const [format, setFormat] = useState('');
  const [sort, setSort] = useState('trending');
  const [page, setPage] = useState(1);
  const [localOnly, setLocalOnly] = useState(false);

  // Debounce search typing so we do not burn AniList's rate limit on every keystroke.
  useEffect(() => {
    const trimmed = search.trim();
    const timer = setTimeout(() => setDebouncedSearch(trimmed), trimmed ? 300 : 0);
    return () => clearTimeout(timer);
  }, [search]);

  const filter: DiscoverQuery = useMemo(
    () => ({
      search: debouncedSearch || null,
      genre: genre || null,
      season: null,
      year: null,
      format: format || null,
      status: null,
      sort,
      page,
    }),
    [debouncedSearch, format, genre, page, sort],
  );

  const result = useQuery(discoverQuery(filter));
  const localMap = useLocalAvailabilityMap();

  const shows = useMemo(() => {
    const raw = result.data?.shows ?? [];
    if (!localOnly) return raw;
    return raw.filter((show) => localMap.has(show.anilist_id));
  }, [localMap, localOnly, result.data?.shows]);

  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('nav:discover')}</ScreenHeading>

      <div className="flex flex-wrap items-center gap-3">
        <div className="w-72 max-w-full">
          <Input
            label={t('discover.search_placeholder')}
            hideLabel
            placeholder={t('discover.search_placeholder')}
            value={search}
            onValueChange={(next) => {
              setSearch(next);
              setPage(1);
            }}
          />
        </div>
        <div className="w-44">
          <span id="discover-genre-label" className="sr-only">
            {t('discover.all_genres')}
          </span>
          <Select
            aria-labelledby="discover-genre-label"
            value={genre}
            onChange={(next) => {
              setGenre(next);
              setPage(1);
            }}
            options={[{ value: '', label: t('discover.all_genres') }, ...GENRES.map((g) => ({ value: g, label: g }))]}
          />
        </div>
        <div className="w-40">
          <span id="discover-format-label" className="sr-only">
            {t('discover.all_formats')}
          </span>
          <Select
            aria-labelledby="discover-format-label"
            value={format}
            onChange={(next) => {
              setFormat(next);
              setPage(1);
            }}
            options={[
              { value: '', label: t('discover.all_formats') },
              { value: 'TV', label: t('show:format.tv') },
              { value: 'MOVIE', label: t('show:format.movie') },
              { value: 'OVA', label: t('show:format.ova') },
              { value: 'ONA', label: t('show:format.ona') },
              { value: 'SPECIAL', label: t('show:format.special') },
            ]}
          />
        </div>
        <div className="w-44">
          <span id="discover-sort-label" className="sr-only">
            {t('sort.label')}
          </span>
          <Select
            aria-labelledby="discover-sort-label"
            value={sort}
            onChange={(next) => {
              setSort(next);
              setPage(1);
            }}
            options={[
              { value: 'trending', label: t('discover.sort_trending') },
              { value: 'popularity', label: t('discover.sort_popularity') },
              { value: 'score', label: t('discover.sort_score') },
              { value: 'newest', label: t('discover.sort_newest') },
            ]}
          />
        </div>
        <div className="flex items-center gap-2">
          <Switch aria-labelledby="discover-local-only-label" checked={localOnly} onChange={setLocalOnly} />
          <span id="discover-local-only-label" className="text-label text-text-secondary">
            {t('discover.in_library_only')}
          </span>
        </div>
      </div>

      {result.error ? (
        <LoadError error={result.error} busy={result.isFetching} onAction={() => void result.refetch()} />
      ) : result.isPending ? (
        <Waiting on="anilist">
          <PosterGridSkeleton />
        </Waiting>
      ) : shows.length > 0 ? (
        <>
          <VirtualRows
            key={`${search}-${genre}-${format}-${sort}-${page}-${String(localOnly)}`}
            label={t('nav:discover')}
            items={shows}
            keyOf={(info) => String(info.anilist_id)}
            rowHeight={CARD.height}
            gap={CARD.gap}
            cardWidth={CARD.width}
          >
            {(info) => <ShowItem id={info.anilist_id} info={info} facts={cardFacts(info).join(' · ') || undefined} />}
          </VirtualRows>

          <div className="flex items-center justify-center gap-3 pt-2">
            <Button icon={<ChevronLeft />} disabled={page <= 1} onClick={() => setPage((p) => Math.max(1, p - 1))}>
              {t('discover.prev_page')}
            </Button>
            <span className="text-caption text-text-secondary">{t('discover.page', { page })}</span>
            <Button
              icon={<ChevronRight />}
              disabled={!result.data?.has_next_page}
              onClick={() => setPage((p) => p + 1)}
            >
              {t('discover.next_page')}
            </Button>
          </div>
        </>
      ) : (
        <EmptyState
          message={t('discover.empty')}
          action={
            <Button
              onClick={() => {
                setSearch('');
                setGenre('');
                setFormat('');
                setLocalOnly(false);
                setPage(1);
              }}
            >
              {t('discover.all_formats')}
            </Button>
          }
        />
      )}
    </div>
  );
}
