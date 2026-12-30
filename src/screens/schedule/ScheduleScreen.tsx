// SPDX-License-Identifier: GPL-3.0-or-later
// Weekly airing calendar subsite (docs/02-screens-and-flows.md).
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CARD } from '../../components/card';
import { PosterGridSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Switch } from '../../components/ui/Switch';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { CardMenu } from '../../features/home/CardMenu';
import { ShowItem } from '../../features/home/cards';
import { DayFilter } from '../../features/home/DayFilter';
import { airingOn, ALL_DAYS, weekday } from '../../features/home/days';
import { useListFacts } from '../../features/home/facts';
import { useListings } from '../../features/home/home';
import { ListingsFailed } from '../../features/home/ListingsFailed';
import { useLocalAvailabilityMap } from '../../features/local/queries';

export function ScheduleScreen() {
  const { t, i18n } = useTranslation(['local', 'home', 'nav']);
  const [day, setDay] = useState(ALL_DAYS);
  const [localOnly, setLocalOnly] = useState(false);
  const facts = useListFacts();
  const { data, failed, asking, retrying, retry } = useListings();
  const localMap = useLocalAvailabilityMap();

  const season = data?.season.shows ?? [];
  const byDay = airingOn(season, day);
  const shows = localOnly ? byDay.filter((info) => localMap.has(info.anilist_id)) : byDay;

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <ScreenHeading>{t('nav:schedule')}</ScreenHeading>
        <div className="flex items-center gap-2">
          <Switch aria-labelledby="schedule-local-only" checked={localOnly} onChange={setLocalOnly} />
          <span id="schedule-local-only" className="text-label text-text-secondary">
            {t('discover.in_library_only')}
          </span>
        </div>
      </div>

      {failed && <ListingsFailed error={failed} busy={retrying} onRetry={retry} />}

      <DayFilter day={day} onChange={setDay}>
        {shows.length > 0 ? (
          <VirtualRows
            key={`${day}-${String(localOnly)}`}
            label={t('nav:schedule')}
            items={shows}
            keyOf={(info) => String(info.anilist_id)}
            rowHeight={CARD.height}
            gap={CARD.gap}
            cardWidth={CARD.width}
            menu={(info) => <CardMenu show={info.anilist_id} />}
          >
            {(info) => <ShowItem id={info.anilist_id} info={info} facts={facts.season(info)} />}
          </VirtualRows>
        ) : asking && !failed ? (
          <Waiting on="anilist">
            <PosterGridSkeleton />
          </Waiting>
        ) : (
          <p className="text-body text-text-secondary">
            {day === ALL_DAYS
              ? t('discover.empty')
              : t('home:nothing_airs', { day: weekday(day, 'long', i18n.language) })}
          </p>
        )}
      </DayFilter>
    </div>
  );
}
