// SPDX-License-Identifier: GPL-3.0-or-later
// The bell of the bar and the list behind it (docs/02, App shell).
import { useQuery } from '@tanstack/react-query';
import { Bell, Download, FilePlus, KeyRound, RefreshCw, Tv, type LucideIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { Notice } from '../../api/bindings/Notice';
import type { NotificationItem } from '../../api/bindings/NotificationItem';
import { commands } from '../../api/commands';
import { toastError } from '../../app/toastError';
import { useBootstrap } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Beat } from '../../components/ui/Beat';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Popover } from '../../components/ui/Popover';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { showPath } from '../show/show';
import { longDate, timeAgo } from '../time';
import { useAnilistAccount } from '../trackers/anilist';
import { TRACKER_NAMES } from '../trackers/names';
import { count } from '../units';
import { AnilistNotices } from './AnilistNotices';
import { notificationsQuery } from './queries';

/** More are only said to be more. */
const MOST_COUNTED = 9;

const ICONS: Record<Notice['kind'], LucideIcon> = {
  aired: Tv,
  new_files: FilePlus,
  sync_conflict: RefreshCw,
  sign_in_ended: KeyRound,
  sign_in_ends: KeyRound,
  app_update: Download,
};

const OF_TRACKERS: readonly Notice['kind'][] = ['sync_conflict', 'sign_in_ended', 'sign_in_ends'];

/** Where one leads: to its show, or to the page where something can be done about it. */
function placeOf({ notice, show }: NotificationItem) {
  if (OF_TRACKERS.includes(notice.kind)) return '/settings/trackers';
  if (notice.kind === 'app_update') return '/settings/updates';
  return show ? showPath({ anilist: show.anilist_id }) : '/library';
}

const markRead = (id?: number) => void commands.notifications_mark_read(id).catch(toastError);

export function NotificationBell() {
  const { t } = useTranslation('nav');
  const [open, setOpen] = useState(false);
  const here = useBootstrap().data?.unread_notifications ?? 0;
  const account = useAnilistAccount();
  const unread = here + (account?.unread ?? 0);

  return (
    <Popover
      side="bottom"
      label={t('notifications.title')}
      open={open}
      onOpenChange={setOpen}
      trigger={
        <IconButton
          label={unread > 0 ? t('notifications.unread', { count: unread }) : t('notifications.title')}
          className="group-data-over-art/bar:text-on-video group-data-over-art/bar:hover:bg-video/40"
          icon={
            <span className="relative flex">
              <Bell aria-hidden="true" />
              {unread > 0 && (
                <Beat
                  of={unread}
                  aria-hidden="true"
                  className="absolute -end-2.5 -top-2.5 flex h-4 min-w-4 items-center justify-center rounded-sm bg-accent px-1 text-caption text-on-accent tabular-nums"
                >
                  {unread > MOST_COUNTED ? t('notifications.more_than', { count: MOST_COUNTED }) : count(unread)}
                </Beat>
              )}
            </span>
          }
        />
      }
    >
      <List unread={here} onLeave={() => setOpen(false)} />
      {account && <AnilistNotices onLeave={() => setOpen(false)} />}
    </Popover>
  );
}

function List({ unread, onLeave }: { unread: number; onLeave: () => void }) {
  const { t } = useTranslation('nav');
  const navigate = useNavigate();
  const list = useQuery(notificationsQuery);
  const rows = useRef<HTMLUListElement>(null);
  const error = useHeldError(list);
  // The button goes once all are read.
  const holding = useFocusAfter(() => rows.current?.querySelector('button'));

  let shown;
  if (list.data) {
    shown = list.data.length ? (
      <ul ref={rows} aria-label={t('notifications.title')} className="-mx-3 flex flex-col">
        {list.data.map((item) => (
          <li key={item.id}>
            <Row
              item={item}
              onOpen={() => {
                if (!item.read) markRead(item.id);
                onLeave();
                void navigate(placeOf(item));
              }}
            />
          </li>
        ))}
      </ul>
    ) : (
      <p className="text-text-secondary">{t('notifications.none')}</p>
    );
  } else if (error) {
    shown = <LoadError error={error} busy={list.isFetching} onAction={() => void list.refetch()} />;
  } else {
    shown = Array.from({ length: 3 }, (_, at) => <Skeleton key={at} className="h-14 w-full rounded-sm" />);
  }

  return (
    <>
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-2">
        <h2 className="text-title">{t('notifications.title')}</h2>
        {unread > 0 && (
          <span {...holding}>
            <Button variant="ghost" onClick={() => markRead()}>
              {t('notifications.mark_all')}
            </Button>
          </span>
        )}
      </div>
      {shown}
    </>
  );
}

function Row({ item, onOpen }: { item: NotificationItem; onOpen: () => void }) {
  const { t } = useTranslation('nav');
  const naming = useNaming();
  const { notice, show, read, created_at } = item;
  const Icon = ICONS[notice.kind];
  const title = show && naming(show.info, show.title);

  return (
    <ListRow onClick={onOpen}>
      <span className="flex items-start gap-3 py-1">
        <Icon aria-hidden="true" className="mt-0.5 shrink-0 text-text-muted" />
        <span className="flex min-w-0 flex-1 flex-col">
          {title && (
            <span lang={titleLang(title)} title={title} className="truncate text-label">
              {title}
            </span>
          )}
          <span className={title ? 'text-text-secondary' : 'text-label'}>
            <What notice={notice} />
          </span>
          <span className="text-caption text-text-muted">{timeAgo(created_at)}</span>
        </span>
        {!read && (
          <span className="mt-1.5 size-2 shrink-0 rounded-full bg-accent">
            <span className="sr-only">{t('notifications.new')}</span>
          </span>
        )}
      </span>
    </ListRow>
  );
}

function What({ notice }: { notice: Notice }) {
  const { t } = useTranslation(['nav', 'common']);
  switch (notice.kind) {
    case 'aired':
      return t('notifications.aired', { episode: count(notice.episode) });
    case 'new_files':
      return t('notifications.new_files', { count: notice.count });
    case 'sync_conflict':
      return t('notifications.conflict', { tracker: t(TRACKER_NAMES[notice.tracker]) });
    case 'sign_in_ended':
      return t('notifications.sign_in_ended', { tracker: t(TRACKER_NAMES[notice.tracker]) });
    case 'sign_in_ends':
      return t('notifications.sign_in_ends', { tracker: t(TRACKER_NAMES[notice.tracker]), date: longDate(notice.at) });
    case 'app_update':
      return t('notifications.app_update', { version: notice.version });
  }
}
