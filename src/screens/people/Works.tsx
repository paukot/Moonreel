// SPDX-License-Identifier: GPL-3.0-or-later
// The shows of a studio, a person or a character, and the frame that the three pages share.
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { WorksSort } from '../../api/bindings/WorksSort';
import { toIpcError } from '../../api/ipc';
import { CARD } from '../../components/card';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Segmented } from '../../components/ui/Segmented';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import type { useWorks, Work } from '../../features/catalog/people';
import { keyOfCard, ShowMenu, ShowPoster, ShowPreview, useQuickView } from '../../features/home/showCards';

type Asked = Pick<
  ReturnType<typeof useWorks>,
  | 'data'
  | 'error'
  | 'isFetching'
  | 'isFetchingNextPage'
  | 'isFetchNextPageError'
  | 'refetch'
  | 'fetchNextPage'
  | 'askOn'
>;

/** What is there of the page: its head as soon as it is known, and until then why it is not. */
export function WorksPage({ asked, of, children }: { asked: Asked; of: string; children: ReactNode }) {
  const { t } = useTranslation('people');
  const error = useHeldError({ ...asked, error: asked.isFetchNextPageError ? null : asked.error }, of);
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  if (error) {
    const missing = toIpcError(error).code === 'catalog.not_found';
    return (
      <div className="flex flex-col gap-4">
        <ScreenHeading quiet>{t('title')}</ScreenHeading>
        <div {...holdingRetry}>
          <LoadError
            error={error}
            busy={asked.isFetching}
            onAction={missing ? undefined : () => void asked.refetch()}
          />
        </div>
      </div>
    );
  }
  if (!asked.data) {
    return (
      <Waiting on="anilist">
        <ScreenHeading quiet>{t('title')}</ScreenHeading>
        <div className="flex flex-col gap-8">
          <div className="flex items-center gap-6">
            <Skeleton className="size-32 rounded-full" />
            <Skeleton className="h-10 w-64 max-w-full" />
          </div>
          <CardGridSkeleton />
        </div>
      </Waiting>
    );
  }
  return <div className="flex flex-col gap-8">{children}</div>;
}

export function SortSwitch({ sort, onSort }: { sort: WorksSort; onSort: (sort: WorksSort) => void }) {
  const { t } = useTranslation('people');
  return (
    <Segmented
      label={t('sort')}
      hideLabel
      options={[
        { value: 'popularity', label: t('popular') },
        { value: 'newest', label: t('newest') },
      ]}
      value={sort}
      onChange={onSort}
    />
  );
}

/** Beyond a number of names the first ones say enough, and the rest are counted. */
const MOST_NAMES = 2;

export function WorksGrid({ label, works, asked }: { label: string; works: Work[]; asked: Asked }) {
  const { t } = useTranslation('people');
  const { look, quickView } = useQuickView();
  const saying = ({ says }: Work) =>
    says && says.length > MOST_NAMES
      ? [...says.slice(0, MOST_NAMES), t('more', { count: says.length - MOST_NAMES })]
      : says;

  return (
    <div className="flex flex-col gap-4">
      {works.length === 0 && !asked.isFetching ? (
        <p className="text-text-secondary">{t('none')}</p>
      ) : (
        <VirtualRows
          label={label}
          items={works}
          keyOf={({ card }) => keyOfCard(card)}
          cards="poster"
          rowHeight={CARD.height}
          menu={({ card }) => <ShowMenu card={card} onMore={look} />}
          preview={({ card }) => <ShowPreview card={card} onMore={look} />}
          onQuickView={({ card }) => look(card)}
          onNearEnd={asked.askOn}
        >
          {(work) => <ShowPoster card={work.card} onMore={look} says={saying(work)} />}
        </VirtualRows>
      )}
      {asked.isFetchingNextPage && (
        <Waiting on="anilist">
          <CardGridSkeleton rows={1} />
        </Waiting>
      )}
      {asked.isFetchNextPageError && (
        <LoadError error={asked.error} busy={asked.isFetchingNextPage} onAction={() => void asked.fetchNextPage()} />
      )}
      {quickView}
    </div>
  );
}
