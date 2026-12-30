// SPDX-License-Identifier: GPL-3.0-or-later
// The last 53 weeks, a cell for each day and a column for each week.
import { useTranslation } from 'react-i18next';
import type { DayWatched } from '../../api/bindings/DayWatched';
import { cn } from '../../components/ui/cn';
import { daysAfter, mondayOf, useToday } from '../../features/days';
import { shortDuration } from '../../features/time';

const WEEKS = 53;
const HOUR_S = 60 * 60;

/** From nothing to more than two hours. */
const SHADES = ['bg-surface-3', 'bg-accent/30', 'bg-accent/50', 'bg-accent/75', 'bg-accent'] as const;
const shadeOf = (seconds: number) =>
  SHADES[seconds <= 0 ? 0 : seconds < HOUR_S / 2 ? 1 : seconds < HOUR_S ? 2 : seconds < 2 * HOUR_S ? 3 : 4];

const two = (value: number) => String(value).padStart(2, '0');
/** As the host writes a day. */
const written = (day: Date) => `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`;

export function YearOfDays({ days }: { days: readonly DayWatched[] }) {
  const { t, i18n } = useTranslation('stats');
  const today = useToday();
  const first = daysAfter(mondayOf(today), -7 * (WEEKS - 1));
  const watched = new Map(days.map(({ day, seconds }) => [day, seconds]));
  const month = new Intl.DateTimeFormat(i18n.language, { month: 'short' });
  const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' });

  const cells = Array.from({ length: WEEKS * 7 }, (_, at) => daysAfter(first, at)).filter((day) => day <= today);
  const seen = cells.flatMap((day) => {
    const seconds = watched.get(written(day));
    return seconds ? [{ day, seconds }] : [];
  });
  const most = seen.reduce<(typeof seen)[number] | undefined>(
    (best, one) => (best && best.seconds >= one.seconds ? best : one),
    undefined,
  );
  const summary = t('year_summary', { count: seen.length });
  const busiest = most && t('most_on', { day: date.format(most.day), time: shortDuration(most.seconds) });

  return (
    <section aria-labelledby="stats-year" className="flex max-w-256 flex-col gap-4">
      <div>
        <h2 id="stats-year" className="text-heading">
          {t('year')}
        </h2>
        <p className="text-text-secondary">
          {summary} {busiest}
        </p>
      </div>
      {/* The text above says what a screen reader can use of it. */}
      <div aria-hidden="true" className="flex flex-col gap-1">
        <div className="grid grid-cols-[repeat(53,minmax(0,1fr))] text-caption whitespace-nowrap text-text-muted">
          {Array.from({ length: WEEKS }, (_, week) => {
            const monday = daysAfter(first, 7 * week);
            // Over the first whole week of a month. The last weeks have no room for a name.
            const named = monday.getDate() <= 7 && week < WEEKS - 2;
            return (
              <span key={week} className="w-0">
                {named && month.format(monday)}
              </span>
            );
          })}
        </div>
        <div className="grid grid-flow-col grid-cols-[repeat(53,minmax(0,1fr))] grid-rows-7 gap-0.5 @sm:gap-1">
          {cells.map((day) => {
            const seconds = watched.get(written(day)) ?? 0;
            return (
              <span
                key={written(day)}
                title={
                  seconds > 0 ? t('day', { day: date.format(day), time: shortDuration(seconds) }) : date.format(day)
                }
                className={cn('aspect-square rounded-[calc(var(--spacing)*0.5)]', shadeOf(seconds))}
              />
            );
          })}
        </div>
        <div className="flex items-center justify-end gap-1 pt-1 text-caption text-text-muted">
          <span className="me-1">{t('less')}</span>
          {SHADES.map((shade) => (
            <span key={shade} className={cn('size-3 rounded-[calc(var(--spacing)*0.5)]', shade)} />
          ))}
          <span className="ms-1">{t('more')}</span>
        </div>
      </div>
    </section>
  );
}
