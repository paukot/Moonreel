// SPDX-License-Identifier: GPL-3.0-or-later
import { Download, FilePlus, KeyRound, RefreshCw, Tv, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { Notice } from '../../api/bindings/Notice';
import type { NotificationItem } from '../../api/bindings/NotificationItem';
import { ListRow } from '../../components/ui/ListRow';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { showPath } from '../show/show';
import { longDate, timeAgo } from '../time';
import { TRACKER_NAMES } from '../trackers/names';
import { count } from '../units';
import { markRead } from './queries';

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

/** A notification of this computer. `onLeave` is for what it stands in, once it leads elsewhere. */
export function NoticeRow({ item, onLeave }: { item: NotificationItem; onLeave?: () => void }) {
  const { t } = useTranslation('nav');
  const navigate = useNavigate();
  const naming = useNaming();
  const { notice, show, read, created_at } = item;
  const Icon = ICONS[notice.kind];
  const title = show && naming(show.info, show.title);
  const open = () => {
    if (!read) markRead(item.id);
    onLeave?.();
    void navigate(placeOf(item));
  };

  return (
    <ListRow onClick={open}>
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
