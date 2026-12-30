// SPDX-License-Identifier: GPL-3.0-or-later
// The shows of the lists that have no entry on a tracker (docs/08, What a sync compares).
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { SettingGroup } from '../../components/SettingGroup';
import { titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { trackerMissingQuery } from '../../features/trackers/queries';

export function NotOnTracker({ tracker, service }: { tracker: TrackerKind; service: string }) {
  const { t } = useTranslation('settings');
  const naming = useNaming();
  const missing = useQuery(trackerMissingQuery(tracker)).data ?? [];
  if (!missing.length) return null;
  return (
    <SettingGroup
      title={t('trackers.missing.title', { service })}
      note={t('trackers.missing.note', { service })}
      className="max-h-80 fade-edges overflow-y-auto"
    >
      {missing.map((show) => {
        const title = naming(show.info, show.title);
        return (
          <li key={show.anilist_id} className="px-5 py-2">
            <Link
              to={showPath({ anilist: show.anilist_id })}
              lang={titleLang(title)}
              className="wrap-anywhere hover:text-accent"
            >
              {title}
            </Link>
          </li>
        );
      })}
    </SettingGroup>
  );
}
