// SPDX-License-Identifier: GPL-3.0-or-later
// Miruro-inspired Discover subsite (docs/02-screens-and-flows.md): filtered AniList catalog
// with instant On Disk local availability badges.
import { useQuery } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router';
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import { CARD } from '../../components/card';
import { LoadError } from '../../components/LoadError';
import { PosterGridSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Input } from '../../components/ui/Input';
import { Select } from '../../components/ui/Select';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { CardMenu } from '../../features/home/CardMenu';
import { ShowItem } from '../../features/home/cards';
import { discoverQuery } from '../../features/local/queries';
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

const SORTS = ['trending', 'popularity', 'score', 'newest'];

/** What it begins with can be named in the address, which a row of Home does (docs/02, Discover). */
export function DiscoverScreen() {
  const [asked] = useSearchParams();
  return <Discover key={asked.toString()} asked={asked} />;
}

function Discover({ asked }: { asked: URLSearchParams }) {
  const { t } = useTranslation(['local', 'nav', 'show']);
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const askedGenre = asked.get('genre') ?? '';
  const askedSort = asked.get('sort') ?? '';
  const [genre, setGenre] = useState(askedGenre);
  // AniList may have one that is not among them.
  const genres = !askedGenre || GENRES.includes(askedGenre) ? GENRES : [...GENRES, askedGenre];
  const [format, setFormat] = useState('');
  const [sort, setSort] = useState(SORTS.includes(askedSort) ? askedSort : 'trending');
  const [page, setPage] = useState(1);

  // Debounce search typing so we do not burn AniList's rate limit on every keystroke.
  // Reset page inside the debounce callback to avoid firing an extra request for page 1 of
  // the previous search term.
  useEffect(() => {
    const trimmed = search.trim();
    const timer = setTimeout(
      () => {
        setDebouncedSearch(trimmed);
        setPage(1);
      },
      trimmed ? 300 : 0,
    );
    return () => clearTimeout(timer);
  }, [search]);

  const filter: DiscoverQuery = useMemo(
    () => ({
      search: debouncedSearch || null,
      genres: genre ? [genre] : [],
      formats: format ? [format] : [],
      sort,
      page,
    }),
    [debouncedSearch, format, genre, page, sort],
  );

  const result = useQuery(discoverQuery(filter));
  const shows = result.data?.shows ?? [];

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
            onValueChange={setSearch}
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
            options={[{ value: '', label: t('discover.all_genres') }, ...genres.map((g) => ({ value: g, label: g }))]}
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
            key={`${debouncedSearch}-${genre}-${format}-${sort}-${page}`}
            label={t('nav:discover')}
            items={shows}
            keyOf={(info) => String(info.anilist_id)}
            rowHeight={CARD.height}
            gap={CARD.gap}
            cardWidth={CARD.width}
            menu={(info) => <CardMenu show={info.anilist_id} />}
          >
            {(info) => (
              <ShowItem
                id={info.anilist_id}
                info={info}
                facts={cardFacts(info).join(' · ') || undefined}
                emphasizeOnDisk
              />
            )}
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
                setPage(1);
              }}
            >
              {t('discover.reset_filters')}
            </Button>
          }
        />
      )}
    </div>
  );
}
