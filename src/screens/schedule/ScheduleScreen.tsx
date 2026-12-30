// SPDX-License-Identifier: GPL-3.0-or-later
// What airs in a week, by day (docs/02, Schedule).
import { useQuery } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight, HardDrive } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { commands } from '../../api/commands';
import { coverOf } from '../../api/images';
import { KEPT_PAGES } from '../../app/lifetimes';
import { LoadError } from '../../components/LoadError';
import { Picture } from '../../components/Picture';
import { ScreenHeading } from '../../components/ScreenHeading';
import { STATUS_ICONS } from '../../components/statusIcons';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { IconButton } from '../../components/ui/IconButton';
import { Skeleton } from '../../components/ui/Skeleton';
import { Switch } from '../../components/ui/Switch';
import { Tabs } from '../../components/ui/Tabs';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { useRoom } from '../../components/useRoom';
import { Waiting } from '../../components/Waiting';
import { daysAfter, dayOf, mondayOf, useToday } from '../../features/days';
import { LIST_STATUSES, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { useTimeUntil } from '../../features/time';

/** In rem: from the layout class `lg` on there is room for seven columns (DESIGN.md, Layout). */
const WEEK_FITS = 100;

const isMine = ({ status, availability }: ShowCard) => status !== null || !!availability?.has_files;

export function ScheduleScreen() {
  const { t, i18n } = useTranslation(['schedule', 'nav']);
  const today = useToday();
  const [weeks, setWeeks] = useState(0);
  const [mine, setMine] = useState(false);
  const monday = daysAfter(mondayOf(today), weeks * 7);
  const days = Array.from({ length: 7 }, (_, at) => daysAfter(monday, at));
  const [picked, setPicked] = useState(() => (today.getDay() + 6) % 7);
  const [ref, room] = useRoom<HTMLDivElement>();
  const from = monday.getTime() / 1000;
  const to = daysAfter(monday, 7).getTime() / 1000;
  const week = useQuery({
    queryKey: ['catalog_schedule', from],
    queryFn: () => commands.catalog_schedule(from, to),
    staleTime: KEPT_PAGES,
  });
  const error = useHeldError(week, String(from));
  const holdingRetry = useFocusAfter(() => document.querySelector('h1'));
  const airing = week.data?.shows.filter((card) => !mine || isMine(card));

  const on = (day: Date) =>
    airing?.filter(({ airing: one }) => one !== null && dayOf(new Date(one.at * 1000)) === dayOf(day));
  const column = (day: Date, alone: boolean) => (
    <Day key={day.getTime()} day={day} today={dayOf(day) === dayOf(today)} shows={on(day)} mine={mine} alone={alone} />
  );
  const name = new Intl.DateTimeFormat(i18n.language, { weekday: 'short' });

  return (
    <div ref={ref} className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <ScreenHeading>{t('nav:schedule')}</ScreenHeading>
        <div className="flex items-center gap-2">
          <Switch aria-labelledby="schedule-mine" checked={mine} onChange={setMine} />
          <span id="schedule-mine" className="text-label text-text-secondary">
            {t('mine')}
          </span>
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <IconButton label={t('previous')} icon={<ChevronLeft />} onClick={() => setWeeks(weeks - 1)} />
        <IconButton label={t('next')} icon={<ChevronRight />} onClick={() => setWeeks(weeks + 1)} />
        <p role="status" className="me-auto text-heading">
          {new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long' }).formatRange(monday, days[6]!)}
        </p>
        {weeks !== 0 && <Button onClick={() => setWeeks(0)}>{t('this_week')}</Button>}
      </div>
      {error && !week.data ? (
        <div {...holdingRetry}>
          <LoadError error={error} busy={week.isFetching} onAction={() => void week.refetch()} />
        </div>
      ) : room >= WEEK_FITS ? (
        <Loading until={!!week.data}>
          <div className="grid grid-cols-7 items-start gap-2">{days.map((day) => column(day, false))}</div>
        </Loading>
      ) : (
        <Tabs
          label={t('week')}
          variant="segment"
          tabs={days.map((day, at) => ({ value: String(at), label: name.format(day) }))}
          value={String(picked)}
          onChange={(next) => setPicked(Number(next))}
        >
          <Loading until={!!week.data}>{column(days[picked]!, true)}</Loading>
        </Tabs>
      )}
    </div>
  );
}

/** The days are there from the start, and empty until the answer comes. After a while it says why. */
function Loading({ until, children }: { until: boolean; children: ReactNode }) {
  return until ? children : <Waiting on="anilist">{children}</Waiting>;
}

function Day({
  day,
  today,
  shows,
  mine,
  alone,
}: {
  day: Date;
  today: boolean;
  /** Nothing until it is known. */
  shows: readonly ShowCard[] | undefined;
  mine: boolean;
  /** Not one of seven: there is room for pictures. */
  alone: boolean;
}) {
  const { t, i18n } = useTranslation('schedule');
  const id = `day-${day.getTime()}`;
  return (
    <section
      aria-labelledby={id}
      className={cn('flex min-w-0 flex-col gap-2 rounded-lg p-3', today ? 'bg-accent-subtle' : 'bg-surface-2')}
    >
      <h2 id={id} className="flex flex-wrap items-baseline gap-x-2 text-label">
        <span>
          {new Intl.DateTimeFormat(i18n.language, {
            weekday: alone ? 'long' : 'short',
            day: 'numeric',
            month: alone ? 'long' : 'short',
          }).format(day)}
        </span>
        {today && <span className="text-accent">{t('today')}</span>}
      </h2>
      {!shows ? (
        Array.from({ length: 3 }, (_, at) => <Skeleton key={at} className="h-14 w-full rounded-sm" />)
      ) : shows.length === 0 ? (
        <p className="text-text-secondary">{t(mine ? 'nothing_mine' : 'nothing')}</p>
      ) : (
        <ul className="flex flex-col gap-1">
          {shows.map((card) => (
            <li key={`${card.show.anilist_id}-${card.airing!.episode}`}>
              <Entry card={card} at={card.airing!.at} episode={card.airing!.episode} counts={today} alone={alone} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Entry({
  card: { show, status, availability },
  at,
  episode,
  counts,
  alone,
}: {
  card: ShowCard;
  at: number;
  episode: number;
  /** Whether it says how long it still takes. */
  counts: boolean;
  alone: boolean;
}) {
  const { t, i18n } = useTranslation(['schedule', 'common']);
  const navigate = useNavigate();
  const title = useNaming()(show.info, show.title);
  const left = useTimeUntil(counts ? at : null);
  const past = at * 1000 <= Date.now();
  const StatusIcon = status && STATUS_ICONS[status];
  return (
    <button
      type="button"
      onClick={() => void navigate(showPath({ anilist: show.anilist_id }))}
      className={cn(
        'flex min-h-11 w-full min-w-0 items-center gap-3 rounded-sm px-2 py-1 text-start hover:bg-surface-3 controller:min-h-14',
        past ? 'text-text-secondary' : 'text-text',
      )}
    >
      {alone && (
        <span
          className="h-15 w-10 shrink-0 overflow-hidden rounded-sm bg-surface-3"
          style={{ backgroundColor: show.info?.cover_color ?? undefined }}
        >
          {show.info?.poster && <Picture image={coverOf(show.anilist_id)} width={10} lazy className="size-full" />}
        </span>
      )}
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="flex flex-wrap items-center gap-x-2 text-caption text-text-secondary">
          <span className="text-numeric">
            {new Intl.DateTimeFormat(i18n.language, { timeStyle: 'short' }).format(at * 1000)}
          </span>
          {left && <span className="text-accent">{left}</span>}
          {StatusIcon && (
            <span title={t('in_list', { status: t(LIST_STATUSES[status]) })} className="flex">
              <StatusIcon aria-hidden="true" className="size-4" />
              <span className="sr-only">{t('in_list', { status: t(LIST_STATUSES[status]) })}</span>
            </span>
          )}
          {availability?.has_files && (
            <span title={t('on_disk')} className="flex">
              <HardDrive aria-hidden="true" className="size-4" />
              <span className="sr-only">{t('on_disk')}</span>
            </span>
          )}
        </span>
        <span lang={titleLang(title)} title={title} className="line-clamp-2 text-label wrap-anywhere">
          {title}
        </span>
        <span className="text-caption text-text-secondary">{t('episode', { episode })}</span>
      </span>
    </button>
  );
}
