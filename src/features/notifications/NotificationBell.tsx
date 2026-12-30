// SPDX-License-Identifier: GPL-3.0-or-later
// The bell of the bar and the newest of what it counts (docs/02, App shell). The rest is on a page.
import { useQuery } from '@tanstack/react-query';
import { Bell } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { useBootstrap } from '../../app/queries';
import { Beat } from '../../components/ui/Beat';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Popover } from '../../components/ui/Popover';
import { anilistNoticesQuery, useAnilistAccount } from '../trackers/anilist';
import { TRACKER_NAMES } from '../trackers/names';
import { count } from '../units';
import { AnilistNoticeRow } from './AnilistNoticeRow';
import { MarkAllRead } from './MarkAllRead';
import { NoticeList } from './NoticeList';
import { NoticeRow } from './NoticeRow';
import { NOTICES_PATH, notificationsQuery } from './queries';

/** More are only said to be more. */
const MOST_COUNTED = 9;
/** What is listed here, of both kinds together. */
const MOST_LISTED = 10;

/** How many of one kind there is room for: half, and what the other kind leaves of its half. */
const roomBeside = (others: readonly unknown[] | undefined) =>
  MOST_LISTED - Math.min(others?.length ?? MOST_LISTED, MOST_LISTED / 2);

export function NotificationBell() {
  const { t } = useTranslation('nav');
  const navigate = useNavigate();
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
      foot={
        <Button
          onClick={() => {
            setOpen(false);
            void navigate(NOTICES_PATH);
          }}
        >
          {t('notifications.show_all')}
        </Button>
      }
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
      <Newest withAnilist={account !== undefined} onLeave={() => setOpen(false)} />
    </Popover>
  );
}

function Newest({ withAnilist, onLeave }: { withAnilist: boolean; onLeave: () => void }) {
  const { t } = useTranslation(['nav', 'common']);
  const list = useId();
  const anilist = useId();
  const own = useQuery(notificationsQuery);
  const theirs = useQuery({ ...anilistNoticesQuery, enabled: withAnilist });

  return (
    <>
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-2">
        <h2 className="text-title">{t('notifications.title')}</h2>
        <MarkAllRead list={list} />
      </div>
      <NoticeList
        id={list}
        label={t('notifications.title')}
        asked={own}
        show={(all) => all.slice(0, withAnilist ? roomBeside(theirs.data) : MOST_LISTED)}
        none={<p className="text-text-secondary">{t('notifications.none')}</p>}
        row={(item) => <NoticeRow item={item} onLeave={onLeave} />}
      />
      {withAnilist && (
        <section aria-labelledby={anilist} className="mt-2 flex flex-col gap-2">
          <h3 id={anilist} className="text-heading">
            {t(TRACKER_NAMES.anilist)}
          </h3>
          <NoticeList
            label={t(TRACKER_NAMES.anilist)}
            asked={theirs}
            show={(all) => all.slice(0, roomBeside(own.data))}
            none={<p className="text-text-secondary">{t('notifications.none_there')}</p>}
            row={(notice) => <AnilistNoticeRow notice={notice} onLeave={onLeave} />}
          />
        </section>
      )}
    </>
  );
}
