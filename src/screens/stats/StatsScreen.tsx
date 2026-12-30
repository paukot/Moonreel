// SPDX-License-Identifier: GPL-3.0-or-later
// Sums over what was watched here (docs/02, Statistics).
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router';
import type { StatsOverview } from '../../api/bindings/StatsOverview';
import type { StatsRange } from '../../api/bindings/StatsRange';
import type { TimeShare } from '../../api/bindings/TimeShare';
import type { WatchedShow } from '../../api/bindings/WatchedShow';
import type { WatchStats } from '../../api/bindings/WatchStats';
import { commands } from '../../api/commands';
import { UNTIL_TOLD } from '../../app/lifetimes';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { ListRow } from '../../components/ui/ListRow';
import { Segmented } from '../../components/ui/Segmented';
import { Skeleton } from '../../components/ui/Skeleton';
import { StatBar } from '../../components/ui/StatBar';
import { useHeldError } from '../../components/useHeldError';
import { Waiting } from '../../components/Waiting';
import { FORMATS, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { Part, Total } from '../../features/stats/parts';
import { shortDuration } from '../../features/time';
import { count } from '../../features/units';
import { YearOfDays } from './YearOfDays';

const RANGES = {
  month: 'ranges.month',
  year: 'ranges.year',
  all: 'ranges.all',
} as const satisfies Record<StatsRange, string>;

const rangeOf = (asked: string | null): StatsRange =>
  asked !== null && Object.hasOwn(RANGES, asked) ? (asked as StatsRange) : 'year';

export function StatsScreen() {
  const { t } = useTranslation('stats');
  const navigate = useNavigate();
  const [address, setAddress] = useSearchParams();
  const range = rangeOf(address.get('range'));
  const stats = useQuery({
    queryKey: ['stats_overview', range],
    queryFn: () => commands.stats_overview(range),
    staleTime: UNTIL_TOLD,
    // The page stays as it is while the sums of another range are made.
    placeholderData: keepPreviousData,
  });
  const own = stats.isPlaceholderData ? undefined : stats.data;
  const error = useHeldError({ error: stats.error, data: own, isFetching: stats.isFetching }, range);
  // The sums of another range say nothing under one that cannot be read.
  const data = error ? own : stats.data;

  let shown;
  if (!data && !error) {
    shown = (
      <Waiting on="computer">
        <div className="flex flex-col gap-8">
          <Skeleton className="h-24 w-full rounded-lg" />
          <Skeleton className="h-40 w-full rounded-lg" />
          <Skeleton className="h-64 w-full rounded-lg" />
        </div>
      </Waiting>
    );
  } else if (data?.watched.longest_streak === 0 && data.watched.scores.length === 0) {
    shown = (
      <EmptyState
        message={t('empty')}
        action={
          <Button variant="primary" onClick={() => void navigate('/library')}>
            {t('to_library')}
          </Button>
        }
      />
    );
  } else {
    shown = (
      <div className="flex flex-col gap-10">
        <div className="flex flex-col gap-4">
          <Segmented
            label={t('range')}
            hideLabel
            options={(Object.keys(RANGES) as StatsRange[]).map((value) => ({ value, label: t(RANGES[value]) }))}
            value={range}
            onChange={(next) => setAddress(next === 'year' ? {} : { range: next }, { replace: true })}
          />
          {data ? (
            <>
              <Totals watched={data.watched} />
              {data.watched.seconds === 0 && <p className="text-text-secondary">{t('nothing_in_range')}</p>}
            </>
          ) : (
            <LoadError error={error} busy={stats.isFetching} onAction={() => void stats.refetch()} />
          )}
        </div>
        {data && <Sums of={data} />}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-6">
      <ScreenHeading>{t('title')}</ScreenHeading>
      {shown}
    </div>
  );
}

function Sums({ of: { watched, most_watched } }: { of: StatsOverview }) {
  const { t } = useTranslation('stats');
  return (
    <>
      <YearOfDays days={watched.days} />
      <div className="grid gap-x-12 gap-y-10 @sm:grid-cols-2 @lg:grid-cols-3">
        <MostWatched shows={most_watched} />
        <Shares title={t('genres')} of={watched.genres} />
        <Shares title={t('studios')} of={watched.studios} />
        <Formats of={watched.formats} />
        <Shares title={t('years')} of={watched.years} />
        <Scores of={watched.scores} />
      </div>
    </>
  );
}

function Totals({ watched }: { watched: WatchStats }) {
  const { t } = useTranslation('stats');
  const { seconds, episodes, shows, finished, streak, longest_streak } = watched;
  return (
    <dl className="grid grid-cols-2 gap-4 @sm:grid-cols-4">
      <Total name={t('time')} value={seconds > 0 ? shortDuration(seconds) : count(0)} />
      <Total name={t('episodes')} value={count(episodes)} note={shows > 0 && t('of_shows', { count: shows })} />
      <Total name={t('finished')} value={count(finished)} />
      <Total name={t('streak')} value={count(streak)} note={t('longest', { count: longest_streak })} />
    </dl>
  );
}

/** Nothing of a kind that nothing is known of. */
function Shares({ title, of }: { title: string; of: readonly TimeShare[] }) {
  if (of.length === 0) return null;
  return (
    <Part title={title}>
      {of.map(({ name, seconds }) => (
        <StatBar key={name} label={name} value={seconds} max={of[0]!.seconds} text={shortDuration(seconds)} />
      ))}
    </Part>
  );
}

function Formats({ of }: { of: readonly TimeShare[] }) {
  const { t } = useTranslation(['stats', 'show']);
  const named = of.map(({ name, seconds }) => {
    const known = FORMATS[name as keyof typeof FORMATS] as (typeof FORMATS)[keyof typeof FORMATS] | undefined;
    return { name: known ? t(known) : name, seconds };
  });
  return <Shares title={t('formats')} of={named} />;
}

function Scores({ of }: { of: WatchStats['scores'] }) {
  const { t } = useTranslation('stats');
  if (of.length === 0) return null;
  const most = Math.max(...of.map(({ shows }) => shows));
  return (
    <Part title={t('scores')} note={t('scores_note')}>
      {[...of].reverse().map(({ score, shows }) => (
        <StatBar key={score} label={count(score / 10)} value={shows} max={most} text={t('shows', { count: shows })} />
      ))}
    </Part>
  );
}

function MostWatched({ shows }: { shows: readonly WatchedShow[] }) {
  const { t } = useTranslation('stats');
  const navigate = useNavigate();
  const naming = useNaming();
  if (shows.length === 0) return null;
  return (
    <Part title={t('most_watched')}>
      <ol className="-mx-3 flex flex-col">
        {shows.map(({ show, seconds, episodes }) => {
          const title = naming(show.info, show.title);
          return (
            <li key={show.anilist_id}>
              <ListRow
                onClick={() => void navigate(showPath({ anilist: show.anilist_id }))}
                second={<Facts facts={[shortDuration(seconds), t('episode_count', { count: episodes })]} />}
              >
                <span lang={titleLang(title)} title={title} className="truncate text-label">
                  {title}
                </span>
              </ListRow>
            </li>
          );
        })}
      </ol>
    </Part>
  );
}
