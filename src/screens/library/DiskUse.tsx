// SPDX-License-Identifier: GPL-3.0-or-later
// What takes the room: each folder of the library, then each show, the largest first.
import type { UseQueryResult } from '@tanstack/react-query';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LibraryRoot } from '../../api/bindings/LibraryRoot';
import type { LocalShow } from '../../api/bindings/LocalShow';
import { LoadError } from '../../components/LoadError';
import { ListRow } from '../../components/ui/ListRow';
import { Skeleton } from '../../components/ui/Skeleton';
import { StatBar } from '../../components/ui/StatBar';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { arrangeShelf, NO_SHELF_FILTERS, sizeOf } from '../../features/local/shelf';
import { titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { byteSize } from '../../features/units';

const ROW = 56;

export function DiskUse({ shows, roots }: { shows: UseQueryResult<LocalShow[]>; roots: readonly LibraryRoot[] }) {
  const { t, i18n } = useTranslation('local');
  const navigate = useNavigate();
  const naming = useNaming();
  const error = useHeldError(shows);
  const largest = useMemo(() => {
    const named = shows.data?.map((show) => ({ ...show, title: naming(show.card.show.info, show.card.show.title) }));
    return named && arrangeShelf(named, NO_SHELF_FILTERS, 'size', i18n.language);
  }, [shows.data, naming, i18n.language]);

  if (error && !shows.data) {
    return <LoadError error={error} busy={shows.isFetching} onAction={() => void shows.refetch()} />;
  }
  if (!largest) {
    return (
      <Waiting on="computer">
        <div className="flex flex-col gap-2">
          {Array.from({ length: 6 }, (_, at) => (
            <Skeleton key={at} className="h-14 w-full rounded-sm" />
          ))}
        </div>
      </Waiting>
    );
  }
  const all = roots.reduce((sum, root) => sum + root.bytes, 0);
  if (all === 0) return <p className="text-text-secondary">{t('disk.nothing')}</p>;
  const most = largest.length > 0 ? Math.max(1, sizeOf(largest[0]!)) : 1;

  return (
    <div className="flex flex-col gap-8">
      <section aria-labelledby="disk-folders" className="flex max-w-prose flex-col gap-4">
        <h2 id="disk-folders" className="text-heading">
          {t('disk.folders')}
        </h2>
        {roots.map((root) => (
          <StatBar key={root.id} label={root.label} value={root.bytes} max={all} text={byteSize(root.bytes)} />
        ))}
      </section>
      <section aria-labelledby="disk-shows" className="flex flex-col gap-2">
        <h2 id="disk-shows" className="text-heading">
          {t('disk.shows')}
        </h2>
        <VirtualRows
          label={t('disk.shows')}
          items={largest}
          keyOf={({ card }) => String(card.show.anilist_id)}
          rowHeight={ROW}
        >
          {(show) => (
            <ListRow onClick={() => void navigate(showPath({ anilist: show.card.show.anilist_id }))}>
              <span className="flex flex-col gap-1 py-1">
                <span className="flex items-baseline justify-between gap-4">
                  <span lang={titleLang(show.title)} title={show.title} className="min-w-0 truncate">
                    {show.title}
                  </span>
                  <span className="shrink-0 text-numeric text-text-secondary">{byteSize(sizeOf(show))}</span>
                </span>
                {/* The size is said beside the title. */}
                <span aria-hidden="true" className="block h-2 overflow-hidden rounded-full bg-surface-3">
                  <span
                    className="block h-full rounded-full bg-text-secondary"
                    style={{ width: `${(sizeOf(show) / most) * 100}%` }}
                  />
                </span>
              </span>
            </ListRow>
          )}
        </VirtualRows>
      </section>
    </div>
  );
}
