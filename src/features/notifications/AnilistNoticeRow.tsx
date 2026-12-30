// SPDX-License-Identifier: GPL-3.0-or-later
import { CalendarPlus, FilePen, Heart, Tv, UserPlus, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistNews } from '../../api/bindings/AnilistNews';
import type { AnilistNotice } from '../../api/bindings/AnilistNotice';
import { openPage } from '../../app/openPage';
import { useSettings } from '../../app/queries';
import { ListRow } from '../../components/ui/ListRow';
import { showTitle, titleLang } from '../show/facts';
import { showPath } from '../show/show';
import { timeAgo } from '../time';
import { count } from '../units';
import { ANILIST_NOTICES } from './queries';

const ICONS: Record<AnilistNews['kind'], LucideIcon> = {
  aired: Tv,
  related: CalendarPlus,
  changed: FilePen,
  followed: UserPlus,
  liked: Heart,
};

/** A notification that is kept by AniList, which takes it for read once it is asked for. */
export function AnilistNoticeRow({
  notice: { what, created_at },
  onLeave,
}: {
  notice: AnilistNotice;
  onLeave?: () => void;
}) {
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const { t } = useTranslation(['nav', 'show']);
  const Icon = ICONS[what.kind];
  const title = 'show' in what ? (showTitle(what.show, language) ?? t('show:untitled')) : what.user;
  const open = () => {
    onLeave?.();
    if ('show' in what) void navigate(showPath({ anilist: what.show.anilist_id }));
    else openPage(what.page ?? ANILIST_NOTICES);
  };
  return (
    <ListRow onClick={open}>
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
