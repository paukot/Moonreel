// SPDX-License-Identifier: GPL-3.0-or-later
// The user's accounts: the numbers of AniList beside those of this computer, its favourites, and the
// numbers of MyAnimeList (docs/02, Profile).
import { useQuery } from '@tanstack/react-query';
import { ExternalLink } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
import type { AnilistProfile } from '../../api/bindings/AnilistProfile';
import type { Favourite } from '../../api/bindings/Favourite';
import type { FavouriteKind } from '../../api/bindings/FavouriteKind';
import type { MalProfile } from '../../api/bindings/MalProfile';
import type { ProfilePart } from '../../api/bindings/ProfilePart';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import type { WatchStats } from '../../api/bindings/WatchStats';
import { commands } from '../../api/commands';
import { anilistPicture } from '../../api/images';
import { UNTIL_TOLD } from '../../app/lifetimes';
import { openPage } from '../../app/openPage';
import { LoadError } from '../../components/LoadError';
import { PagedRail } from '../../components/PagedRail';
import { PersonLine } from '../../components/PersonLine';
import { Picture } from '../../components/Picture';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Avatar } from '../../components/ui/Avatar';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Skeleton } from '../../components/ui/Skeleton';
import { StatBar } from '../../components/ui/StatBar';
import { Tabs } from '../../components/ui/Tabs';
import { useHeldError } from '../../components/useHeldError';
import { Waiting } from '../../components/Waiting';
import { characterPath, staffPath, studioPath } from '../../features/catalog/people';
import { keyOfCard, ShowMenu, ShowPoster, ShowPreview, useQuickView } from '../../features/home/showCards';
import { ANILIST_LISTS, FORMATS, genreName, LIST_STATUSES } from '../../features/show/facts';
import { Part, Total } from '../../features/stats/parts';
import { longDate, shortDuration } from '../../features/time';
import { favouritesQuery, profileQuery, useAnilistAccount } from '../../features/trackers/anilist';
import { malProfileQuery, useMalAccount } from '../../features/trackers/mal';
import { TRACKER_NAMES } from '../../features/trackers/names';
import { count } from '../../features/units';
import { Activity, Following } from './Social';

const DAY_S = 24 * 60 * 60;

export function ProfileScreen() {
  const { t } = useTranslation('profile');
  const navigate = useNavigate();
  const account = useAnilistAccount();
  const mal = useMalAccount();
  const onMal = mal && <OnMal account={mal} alone={!account} />;
  if (account) return <Profile account={account} below={onMal} />;
  if (onMal) return <div className="flex flex-col gap-10">{onMal}</div>;
  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('title')}</ScreenHeading>
      <EmptyState
        message={t('no_account')}
        action={
          <Button variant="primary" onClick={() => void navigate('/settings/trackers')}>
            {t('to_accounts')}
          </Button>
        }
      />
    </div>
  );
}

/** `below` is what the overview ends with. */
function Profile({ account, below }: { account: TrackerAccount; below: ReactNode }) {
  const { t } = useTranslation('profile');
  const [address, setAddress] = useSearchParams();
  const profile = useQuery(profileQuery);
  const error = useHeldError(profile);
  const { data } = profile;
  const overview = (
    <div className="flex flex-col gap-10">
      {error && !data ? (
        <LoadError error={error} busy={profile.isFetching} onAction={() => void profile.refetch()} />
      ) : data ? (
        <Numbers profile={data} />
      ) : (
        <Waiting on="anilist">
          <div className="flex flex-col gap-8">
            <Skeleton className="h-24 w-full rounded-lg" />
            <Skeleton className="h-64 w-full rounded-lg" />
          </div>
        </Waiting>
      )}
      <Favourites />
      {below}
    </div>
  );

  const parts = [
    { value: 'overview', label: t('overview'), body: overview },
    { value: 'activity', label: t('activity.title'), body: <Activity /> },
    { value: 'following', label: t('following.title'), body: <Following /> },
  ];
  const open = parts.find(({ value }) => value === address.get('tab')) ?? parts[0]!;
  return (
    <div className="flex flex-col gap-6">
      <Head account={account} profile={data} />
      <Tabs
        label={t('parts')}
        tabs={parts}
        value={open.value}
        // Each choice takes the place of the one before, or Back would go through all of them.
        onChange={(tab) => setAddress(tab === 'overview' ? {} : { tab }, { replace: true })}
      >
        <div className="pt-4">{open.body}</div>
      </Tabs>
    </div>
  );
}

function Head({ account, profile }: { account: TrackerAccount; profile: AnilistProfile | undefined }) {
  const { t } = useTranslation('profile');
  const name = profile?.name ?? account.username;
  const banner = anilistPicture(profile?.banner_url);
  const page = profile?.page;
  return (
    <header className="flex flex-col gap-6">
      {banner && (
        <div aria-hidden="true" className="h-40 overflow-hidden rounded-lg bg-surface-2">
          <Picture image={banner} width={{ base: 480 }} className="size-full" />
        </div>
      )}
      <div className="flex flex-col items-start gap-6 @sm:flex-row @sm:items-center">
        <Avatar name={name} image={anilistPicture(profile?.avatar_url ?? account.avatar_url)?.src} size="lg" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <ScreenHeading display>{name}</ScreenHeading>
          {profile?.since && <p className="text-text-secondary">{t('since', { date: longDate(profile.since) })}</p>}
        </div>
        {page && (
          <Button icon={<ExternalLink />} onClick={() => openPage(page)}>
            {t('open')}
          </Button>
        )}
      </div>
    </header>
  );
}

/** The account on MyAnimeList. It is the head of the page where there is no other. */
function OnMal({ account, alone }: { account: TrackerAccount; alone: boolean }) {
  const { t } = useTranslation(['profile', 'nav']);
  const profile = useQuery(malProfileQuery);
  const error = useHeldError(profile);
  const name = profile.data?.name ?? account.username;
  const open = (
    <Button
      icon={<ExternalLink />}
      onClick={() => openPage(`https://myanimelist.net/profile/${encodeURIComponent(name)}`)}
    >
      {t('open_mal')}
    </Button>
  );
  const numbers =
    error && !profile.data ? (
      <LoadError error={error} busy={profile.isFetching} onAction={() => void profile.refetch()} />
    ) : profile.data ? (
      <MalNumbers profile={profile.data} />
    ) : (
      <Waiting on="mal">
        <Skeleton className="h-24 w-full rounded-lg" />
      </Waiting>
    );
  return (
    <>
      {alone && (
        <header className="flex flex-col items-start gap-6 @sm:flex-row @sm:items-center">
          <Avatar name={name} size="lg" />
          <div className="min-w-0 flex-1">
            <ScreenHeading display>{name}</ScreenHeading>
          </div>
          {open}
        </header>
      )}
      <Part title={t(TRACKER_NAMES.mal)}>
        {numbers}
        {!alone && <div>{open}</div>}
      </Part>
    </>
  );
}

function MalNumbers({ profile }: { profile: MalProfile }) {
  const { t } = useTranslation(['profile', 'common']);
  const lists = [
    { name: t(LIST_STATUSES.watching), shows: profile.watching },
    { name: t(LIST_STATUSES.planning), shows: profile.planned },
    { name: t(LIST_STATUSES.completed), shows: profile.completed },
    { name: t(LIST_STATUSES.paused), shows: profile.on_hold },
    { name: t(LIST_STATUSES.dropped), shows: profile.dropped },
  ].filter(({ shows }) => shows > 0);
  return (
    <div className="flex flex-col gap-8">
      <dl className="grid grid-cols-2 gap-4 @sm:grid-cols-4">
        <Total name={t('shows')} value={count(profile.shows)} />
        <Total name={t('episodes')} value={count(profile.episodes)} />
        <Total name={t('time')} value={profile.days > 0 ? shortDuration(profile.days * DAY_S) : count(0)} />
        <Total name={t('mean')} value={profile.mean_score > 0 ? count(profile.mean_score) : t('no_mean')} />
      </dl>
      <div className="grid gap-x-12 gap-y-10 @sm:grid-cols-2 @lg:grid-cols-3">
        <Bars title={t('mal_lists')} level={3} of={lists} />
      </div>
    </div>
  );
}

/** Of the scores given here, out of 100. */
function meanOf(scores: WatchStats['scores']): number {
  const shows = scores.reduce((sum, one) => sum + one.shows, 0);
  return shows > 0 ? scores.reduce((sum, one) => sum + one.score * one.shows, 0) / shows : 0;
}

function Numbers({ profile }: { profile: AnilistProfile }) {
  const { t } = useTranslation(['profile', 'show', 'common']);
  const here = useQuery({
    queryKey: ['stats_overview', 'all'],
    queryFn: () => commands.stats_overview('all'),
    staleTime: UNTIL_TOLD,
  }).data?.watched;
  const beside = (value: string | undefined) => value && t('here', { value });
  const mean = (score: number) => (score > 0 ? count(Math.round(score * 10) / 10) : t('no_mean'));
  /** AniList's own words for a few things, in ours. */
  const named = (names: Record<string, string>, parts: readonly ProfilePart[]) =>
    parts.map((part) => {
      const known = names[part.name];
      return known ? { ...part, name: known } : part;
    });
  const words = <K extends string>(keys: Record<string, K>, say: (key: K) => string) =>
    Object.fromEntries(Object.entries(keys).map(([name, key]) => [name, say(key)]));

  return (
    <>
      <dl className="grid grid-cols-2 gap-4 @sm:grid-cols-4">
        <Total name={t('shows')} value={count(profile.shows)} note={beside(here && count(here.shows))} />
        <Total name={t('episodes')} value={count(profile.episodes)} note={beside(here && count(here.episodes))} />
        <Total
          name={t('time')}
          value={profile.minutes > 0 ? shortDuration(profile.minutes * 60) : count(0)}
          note={beside(here && (here.seconds > 0 ? shortDuration(here.seconds) : count(0)))}
        />
        <Total name={t('mean')} value={mean(profile.mean_score)} note={beside(here && mean(meanOf(here.scores)))} />
      </dl>
      <div className="grid gap-x-12 gap-y-10 @sm:grid-cols-2 @lg:grid-cols-3">
        <Bars
          title={t('by.format')}
          of={named(
            words(FORMATS, (key) => t(key)),
            profile.formats,
          )}
        />
        <Bars
          title={t('by.status')}
          of={named(
            words(ANILIST_LISTS, (key) => t(key)),
            profile.statuses,
          )}
        />
        <Bars title={t('by.score')} of={profile.scores} />
        <Bars title={t('by.length')} of={profile.lengths} />
        <Bars title={t('by.year')} of={profile.years} />
        <Bars title={t('by.genre')} of={profile.genres.map((one) => ({ ...one, name: genreName(one.name) }))} />
        <Bars title={t('by.tag')} of={profile.tags} />
        <People title={t('by.studio')} of={profile.studios} to={studioPath} />
        <People title={t('by.voice')} of={profile.voices} to={staffPath} />
        <People title={t('by.staff')} of={profile.staff} to={staffPath} />
      </div>
    </>
  );
}

type Shows = Pick<ProfilePart, 'name' | 'shows'>;

function Bars({ title, level, of }: { title: string; level?: 3; of: readonly Shows[] }) {
  const { t } = useTranslation('profile');
  if (of.length === 0) return null;
  const most = Math.max(...of.map(({ shows }) => shows));
  return (
    <Part title={title} level={level}>
      {of.map(({ name, shows }) => (
        <StatBar key={name} label={name} value={shows} max={most} text={t('of_shows', { count: shows })} />
      ))}
    </Part>
  );
}

/** Those with a page of their own. */
function People({ title, of, to }: { title: string; of: readonly ProfilePart[]; to: (id: number) => string }) {
  const { t } = useTranslation('profile');
  if (of.length === 0) return null;
  return (
    <Part title={title}>
      <Lines>
        {of.map(({ name, id, shows }) => (
          <li key={id ?? name}>
            <PersonLine
              name={name}
              image={null}
              note={t('of_shows', { count: shows })}
              to={id === null ? undefined : to(id)}
            />
          </li>
        ))}
      </Lines>
    </Part>
  );
}

const Lines = ({ children }: { children: ReactNode }) => <ul className="-mx-3 flex flex-col">{children}</ul>;

function Favourites() {
  const { t } = useTranslation('profile');
  const { look, quickView } = useQuickView();
  const favourites = useQuery(favouritesQuery).data ?? [];
  const has = (kind: FavouriteKind) => favourites.filter((one) => one.kind === kind);
  const rows = useQuery({
    queryKey: ['catalog_rows', ['favourites']],
    queryFn: () => commands.catalog_rows(['favourites']),
    enabled: has('show').length > 0,
  });
  if (favourites.length === 0) return null;
  return (
    <>
      {has('show').length > 0 && (
        <PagedRail
          id="favourites"
          title={t('favourites.shows')}
          items={rows.data?.[0]?.shows ?? (rows.isError ? [] : undefined)}
          keyOf={keyOfCard}
          menu={(card) => <ShowMenu card={card} onMore={look} />}
          preview={(card) => <ShowPreview card={card} onMore={look} />}
          onQuickView={look}
        >
          {(card) => <ShowPoster card={card} onMore={look} />}
        </PagedRail>
      )}
      <div className="grid gap-x-12 gap-y-10 @sm:grid-cols-2 @lg:grid-cols-3">
        <Loved title={t('favourites.characters')} of={has('character')} to={characterPath} />
        <Loved title={t('favourites.staff')} of={has('staff')} to={staffPath} />
        <Loved title={t('favourites.studios')} of={has('studio')} to={studioPath} />
      </div>
      {quickView}
    </>
  );
}

function Loved({ title, of, to }: { title: string; of: readonly Favourite[]; to: (id: number) => string }) {
  if (of.length === 0) return null;
  return (
    <Part title={title}>
      <Lines>
        {of.map(({ id, name, image_url }) => (
          <li key={id}>
            <PersonLine name={name} image={image_url} to={to(id)} />
          </li>
        ))}
      </Lines>
    </Part>
  );
}
