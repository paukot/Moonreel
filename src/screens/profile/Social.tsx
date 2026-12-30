// SPDX-License-Identifier: GPL-3.0-or-later
// What the people an AniList user follows do there, and who they are (docs/02, Profile). It is asked
// for when its tab opens, and never by itself.
import { ExternalLink, Heart } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { ActivityKind } from '../../api/bindings/ActivityKind';
import type { AnilistActivity } from '../../api/bindings/AnilistActivity';
import type { AnilistPerson } from '../../api/bindings/AnilistPerson';
import { anilistPicture } from '../../api/images';
import { openPage } from '../../app/openPage';
import { useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Avatar } from '../../components/ui/Avatar';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Skeleton } from '../../components/ui/Skeleton';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { showTitle, titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';
import { timeAgo } from '../../features/time';
import { useActivity, useFollowing, useLike, type Pages } from '../../features/trackers/social';
import { count } from '../../features/units';

/** First guesses, until the rows are drawn. */
const ACTIVITY_HEIGHT = 80;
const PERSON_HEIGHT = 56;

const pageOf = ({ name, page }: AnilistPerson) => page ?? `https://anilist.co/user/${encodeURIComponent(name)}`;

export function Activity() {
  const { t } = useTranslation('profile');
  return (
    <Endless
      asked={useActivity()}
      label={t('activity.title')}
      none={t('activity.none')}
      rowHeight={ACTIVITY_HEIGHT}
      keyOf={({ id }) => String(id)}
    >
      {(activity) => <Done activity={activity} />}
    </Endless>
  );
}

export function Following() {
  const { t } = useTranslation('profile');
  return (
    <Endless
      asked={useFollowing()}
      label={t('following.title')}
      none={t('following.none')}
      rowHeight={PERSON_HEIGHT}
      keyOf={({ name }) => name}
    >
      {(person) => (
        <ListRow onClick={() => openPage(pageOf(person))}>
          <span className="flex items-center gap-3 py-1">
            <Avatar name={person.name} image={anilistPicture(person.avatar_url)?.src} />
            <span className="truncate text-label">{person.name}</span>
          </span>
        </ListRow>
      )}
    </Endless>
  );
}

/** A list that goes on as its end comes near. */
function Endless<T>({
  asked,
  label,
  none,
  rowHeight,
  keyOf,
  children,
}: {
  asked: Pages<T>;
  label: string;
  none: string;
  rowHeight: number;
  keyOf: (item: T) => string;
  children: (item: T) => ReactNode;
}) {
  const { items, isFetching, isFetchingNextPage, askOn, again } = asked;
  const error = useHeldError({ error: asked.error, data: items, isFetching });
  const waits = (rows: number) => (
    <Waiting on="anilist">
      <div className="flex flex-col gap-2">
        {Array.from({ length: rows }, (_, at) => (
          <Skeleton key={at} className="h-14 w-full rounded-sm" />
        ))}
      </div>
    </Waiting>
  );
  const failed = error && <LoadError error={error} busy={isFetching} onAction={again} />;
  if (!items) return failed ?? waits(6);
  if (items.length === 0 && !asked.goesOn) return <p className="text-text-secondary">{none}</p>;
  return (
    <div className="-mx-3 flex flex-col gap-4">
      <VirtualRows label={label} items={items} keyOf={keyOf} rowHeight={rowHeight} onNearEnd={askOn}>
        {children}
      </VirtualRows>
      {isFetchingNextPage && waits(2)}
      {failed}
    </div>
  );
}

function Done({ activity }: { activity: AnilistActivity }) {
  const { t } = useTranslation(['profile', 'show']);
  const navigate = useNavigate();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const like = useLike();
  const { by, did, show, at, page, likes, replies } = activity;
  const title = showTitle(show, language) ?? t('show:untitled');
  return (
    <ListRow
      onClick={() => void navigate(showPath({ anilist: show.anilist_id }))}
      actions={
        <>
          <Button
            variant="ghost"
            icon={<Heart className={cn(likes.own && 'fill-current text-accent')} />}
            aria-pressed={likes.own}
            aria-label={t('activity.like', { count: likes.count })}
            onClick={() => like(activity)}
          >
            {count(likes.count)}
          </Button>
          <IconButton
            label={replies > 0 ? t('activity.open_replies', { count: replies }) : t('open')}
            icon={<ExternalLink />}
            onClick={() => openPage(page ?? pageOf(by))}
          />
        </>
      }
    >
      <span className="flex items-start gap-3 py-1">
        <Avatar name={by.name} image={anilistPicture(by.avatar_url)?.src} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span lang={titleLang(title)} title={title} className="truncate text-label">
            {title}
          </span>
          <span className="flex flex-wrap wrap-anywhere text-text-secondary">
            <span className="me-2">{by.name}</span>
            <What did={did} />
          </span>
          <span className="text-caption text-text-muted">{timeAgo(at)}</span>
        </span>
      </span>
    </ListRow>
  );
}

const PLAIN = {
  completed: 'activity.completed',
  completed_again: 'activity.completed_again',
  planned: 'activity.planned',
  paused: 'activity.paused',
  dropped: 'activity.dropped',
} as const;

function What({ did }: { did: ActivityKind }) {
  const { t } = useTranslation('profile');
  if (did.kind === 'other') return <span lang="en">{did.words}</span>;
  if (did.kind === 'watched') return t('activity.watched', { episodes: did.episodes });
  if (did.kind === 'rewatched') return t('activity.rewatched', { episodes: did.episodes });
  return t(PLAIN[did.kind]);
}
