// SPDX-License-Identifier: GPL-3.0-or-later
// All that the bell lists the newest of (docs/02, Notifications).
import { useQuery, type UseQueryResult } from '@tanstack/react-query';
import { ExternalLink } from 'lucide-react';
import { useId, useLayoutEffect, useRef, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router';
import { openPage } from '../../app/openPage';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { Pagination } from '../../components/ui/Pagination';
import { Tabs } from '../../components/ui/Tabs';
import { AnilistNoticeRow } from '../../features/notifications/AnilistNoticeRow';
import { MarkAllRead } from '../../features/notifications/MarkAllRead';
import { NoticeList } from '../../features/notifications/NoticeList';
import { NoticeRow } from '../../features/notifications/NoticeRow';
import { ANILIST_NOTICES, notificationsQuery } from '../../features/notifications/queries';
import { anilistNoticesQuery, useAnilistAccount } from '../../features/trackers/anilist';
import { TRACKER_NAMES } from '../../features/trackers/names';

const ON_A_PAGE = 20;

export function NotificationsScreen() {
  const { t } = useTranslation(['nav', 'common']);
  const [address, setAddress] = useSearchParams();
  const account = useAnilistAccount();
  const list = useId();
  const onAnilist = account !== undefined && address.get('tab') === 'anilist';
  const shown = onAnilist ? <Anilist /> : <Own list={list} />;

  return (
    <div className="flex max-w-192 flex-col gap-6">
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-2">
        <ScreenHeading>{t('notifications.title')}</ScreenHeading>
        {onAnilist ? (
          <Button variant="ghost" icon={<ExternalLink />} onClick={() => openPage(ANILIST_NOTICES)}>
            {t('notifications.all_there')}
          </Button>
        ) : (
          <MarkAllRead list={list} />
        )}
      </div>
      {account ? (
        <Tabs
          label={t('notifications.kinds')}
          tabs={[
            { value: 'moonreel', label: t('notifications.own') },
            { value: 'anilist', label: t(TRACKER_NAMES.anilist) },
          ]}
          value={onAnilist ? 'anilist' : 'moonreel'}
          onChange={(tab) => setAddress(tab === 'anilist' ? { tab } : {}, { replace: true })}
        >
          {shown}
        </Tabs>
      ) : (
        shown
      )}
    </div>
  );
}

function Own({ list }: { list: string }) {
  const { t } = useTranslation('nav');
  return (
    <Pages
      id={list}
      label={t('notifications.title')}
      asked={useQuery(notificationsQuery)}
      none={t('notifications.none')}
      row={(item) => <NoticeRow item={item} />}
    />
  );
}

function Anilist() {
  const { t } = useTranslation(['nav', 'common']);
  return (
    <Pages
      label={t(TRACKER_NAMES.anilist)}
      asked={useQuery(anilistNoticesQuery)}
      none={t('notifications.none_there')}
      row={(notice) => <AnilistNoticeRow notice={notice} />}
    />
  );
}

/** A list in pages. The number of the page is in the address, so that Back returns to it. */
function Pages<Item extends { id: number }>({
  id,
  label,
  asked,
  none,
  row,
}: {
  id?: string;
  label: string;
  asked: UseQueryResult<Item[]>;
  none: string;
  row: (item: Item) => ReactNode;
}) {
  const { t } = useTranslation('nav');
  const [address, setAddress] = useSearchParams();
  const pages = Math.max(1, Math.ceil((asked.data?.length ?? 0) / ON_A_PAGE));
  const wanted = Number.parseInt(address.get('page') ?? '', 10) || 1;
  const page = Math.min(Math.max(wanted, 1), pages);

  // The page starts at its top again, and what turned it is at the bottom.
  const box = useRef<HTMLDivElement>(null);
  const turned = useRef(false);
  useLayoutEffect(() => {
    if (turned.current) box.current?.querySelector<HTMLElement>('ul button')?.focus({ preventScroll: true });
    turned.current = false;
  }, [page]);

  return (
    <div ref={box} className="flex flex-col gap-4">
      <NoticeList
        id={id}
        label={label}
        asked={asked}
        show={(all) => all.slice((page - 1) * ON_A_PAGE, page * ON_A_PAGE)}
        none={<p className="text-text-secondary">{none}</p>}
        row={row}
      />
      <Pagination
        label={t('notifications.pages')}
        page={page}
        pages={pages}
        onPage={(next) => {
          turned.current = true;
          setAddress((now) => {
            const to = new URLSearchParams(now);
            to.set('page', String(next));
            return to;
          });
        }}
      />
    </div>
  );
}
