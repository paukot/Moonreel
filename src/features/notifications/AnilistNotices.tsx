// SPDX-License-Identifier: GPL-3.0-or-later
// AniList's own notifications, below those of this computer. They are only read here.
import { useQuery } from '@tanstack/react-query';
import { CalendarPlus, ExternalLink, FilePen, Heart, Tv, UserPlus, type LucideIcon } from 'lucide-react';
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistNews } from '../../api/bindings/AnilistNews';
import type { AnilistNotice } from '../../api/bindings/AnilistNotice';
import { openPage } from '../../app/openPage';
import { useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Button } from '../../components/ui/Button';
import { ListRow } from '../../components/ui/ListRow';
import { Skeleton } from '../../components/ui/Skeleton';
import { showTitle, titleLang } from '../show/facts';
import { showPath } from '../show/show';
import { timeAgo } from '../time';
import { anilistNoticesQuery } from '../trackers/anilist';
import { TRACKER_NAMES } from '../trackers/names';
import { count } from '../units';

const ALL_OF_THEM = 'https://anilist.co/notifications';

const ICONS: Record<AnilistNews['kind'], LucideIcon> = {
  aired: Tv,
  related: CalendarPlus,
  changed: FilePen,
  followed: UserPlus,
  liked: Heart,
};

export function AnilistNotices({ onLeave }: { onLeave: () => void }) {
  const { t } = useTranslation(['nav', 'common']);
  const heading = useId();
  const navigate = useNavigate();
  const asked = useQuery(anilistNoticesQuery);
  const error = useHeldError(asked);

  let shown;
  if (asked.data) {
    shown = asked.data.length ? (
      <ul aria-labelledby={heading} className="-mx-3 flex flex-col">
        {asked.data.map((notice) => (
          <li key={notice.id}>
            <Row
              notice={notice}
              onOpen={() => {
                onLeave();
                if ('show' in notice.what) void navigate(showPath({ anilist: notice.what.show.anilist_id }));
                else openPage(notice.what.page ?? ALL_OF_THEM);
              }}
            />
          </li>
        ))}
      </ul>
    ) : (
      <p className="text-text-secondary">{t('notifications.none_there')}</p>
    );
  } else if (error) {
    shown = <LoadError error={error} busy={asked.isFetching} onAction={() => void asked.refetch()} />;
  } else {
    shown = Array.from({ length: 2 }, (_, at) => <Skeleton key={at} className="h-14 w-full rounded-sm" />);
  }

  return (
    <section aria-labelledby={heading} className="mt-2 flex flex-col gap-2 border-t border-border pt-4">
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-2">
        <h3 id={heading} className="text-heading">
          {t(TRACKER_NAMES.anilist)}
        </h3>
        <Button variant="ghost" icon={<ExternalLink />} onClick={() => openPage(ALL_OF_THEM)}>
          {t('notifications.all_there')}
        </Button>
      </div>
      {shown}
    </section>
  );
}

function Row({ notice: { what, created_at }, onOpen }: { notice: AnilistNotice; onOpen: () => void }) {
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const { t } = useTranslation(['nav', 'show']);
  const Icon = ICONS[what.kind];
  const title = 'show' in what ? (showTitle(what.show, language) ?? t('show:untitled')) : what.user;
  return (
    <ListRow onClick={onOpen}>
      <span className="flex items-start gap-3 py-1">
        <Icon aria-hidden="true" className="mt-0.5 shrink-0 text-text-muted" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span lang={titleLang(title)} title={title} className="truncate text-label">
            {title}
          </span>
          <span className="text-text-secondary">
            <What what={what} />
          </span>
          <span className="text-caption text-text-muted">{timeAgo(created_at)}</span>
        </span>
      </span>
    </ListRow>
  );
}

function What({ what }: { what: AnilistNews }) {
  const { t } = useTranslation('nav');
  switch (what.kind) {
    case 'aired':
      return t('notifications.aired', { episode: count(what.episode) });
    case 'related':
      return t('notifications.related');
    case 'changed':
      return (
        <>
          {t('notifications.changed')}
          {/* AniList's people write it in English. */}
          {what.reason && (
            <span lang="en" className="line-clamp-2 text-caption wrap-anywhere">
              {what.reason}
            </span>
          )}
        </>
      );
    case 'followed':
      return t('notifications.followed');
    case 'liked':
      return t('notifications.liked');
  }
}
