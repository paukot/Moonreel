// SPDX-License-Identifier: GPL-3.0-or-later
// What takes the room: each folder of the library, then each show, the largest first.
import type { UseQueryResult } from '@tanstack/react-query';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryRoot } from '../../api/bindings/LibraryRoot';
import type { LocalShow } from '../../api/bindings/LocalShow';
import { commands } from '../../api/commands';
import { CARD } from '../../components/card';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { StatBar } from '../../components/ui/StatBar';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { ShowMenu, ShowPoster, ShowPreview, useQuickView } from '../../features/home/showCards';
import { arrangeShelf, NO_SHELF_FILTERS, sizeOf, type NamedLocal } from '../../features/local/shelf';
import { useFirstFile } from '../../features/local/useFirstFile';
import { useNaming } from '../../features/show/named';
import { byteSize } from '../../features/units';
import { CARD_BUTTON, CardWithButtons } from './CardWithButtons';

/** A first guess: a poster, its size with a bar, and the buttons. */
const CARD_HEIGHT = CARD.height + 82;

export function DiskUse({ shows, roots }: { shows: UseQueryResult<LocalShow[]>; roots: readonly LibraryRoot[] }) {
  const { t, i18n } = useTranslation('local');
  const naming = useNaming();
  const error = useHeldError(shows);
  const { look, quickView } = useQuickView();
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
        <CardGridSkeleton />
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
      <section aria-labelledby="disk-shows" className="flex flex-col gap-4">
        <h2 id="disk-shows" className="text-heading">
          {t('disk.shows')}
        </h2>
        <VirtualRows
          label={t('disk.shows')}
          items={largest}
          keyOf={({ card }) => String(card.show.anilist_id)}
          cards="poster"
          rowHeight={CARD_HEIGHT}
          menu={({ card }) => <ShowMenu card={card} onMore={look} />}
          preview={({ card }) => <ShowPreview card={card} onMore={look} />}
          onQuickView={({ card }) => look(card)}
        >
          {(show) => <SizedShow show={show} most={most} onMore={look} />}
        </VirtualRows>
      </section>
      {quickView}
    </div>
  );
}

function SizedShow({
  show,
  most,
  onMore,
}: {
  show: NamedLocal;
  /** What a full bar stands for. */
  most: number;
  onMore: Parameters<typeof ShowPoster>[0]['onMore'];
}) {
  const { t } = useTranslation('local');
  const withFirst = useFirstFile();
  const { card, title } = show;
  return (
    <CardWithButtons
      name={title}
      card={<ShowPoster card={card} onMore={onMore} given={['disk']} />}
      button={
        <Button
          className={CARD_BUTTON}
          aria-label={t('open_folder_named', { name: title })}
          onClick={() => void withFirst({ anilist: card.show.anilist_id }, ({ id }) => commands.local_reveal_file(id))}
        >
          {t('open_folder')}
        </Button>
      }
      menu={<ShowMenu card={card} onMore={onMore} />}
    >
      <p className="text-numeric">{byteSize(sizeOf(show))}</p>
      {/* The size is said above it. */}
      <span aria-hidden="true" className="block h-2 overflow-hidden rounded-xs bg-surface-3">
        <span
          className="block h-full rounded-xs bg-text-secondary"
          style={{ width: `${(sizeOf(show) / most) * 100}%` }}
        />
      </span>
    </CardWithButtons>
  );
}
