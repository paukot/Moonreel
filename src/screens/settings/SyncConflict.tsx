// SPDX-License-Identifier: GPL-3.0-or-later
// A show that was changed here and on a tracker, with what is on either side (docs/08, What a
// sync compares).
import { useQuery } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { ConflictChoice } from '../../api/bindings/ConflictChoice';
import type { LibraryState } from '../../api/bindings/LibraryState';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { Settings } from '../../api/bindings/Settings';
import type { SyncConflictRow } from '../../api/bindings/SyncConflictRow';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { useSettings } from '../../app/queries';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { useScale, useScoreText } from '../../features/library/score';
import { LIST_STATUSES, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { catalogQuery, showPath } from '../../features/show/show';
import { TRACKER_NAMES } from '../../features/trackers/names';

/** An entry as either side keeps it. A tracker leaves out what it knows nothing of. */
type Kept = { [Field in keyof LibraryState]?: LibraryState[Field] | null };

// Named in full, so that the check of the translation files finds them.
const FIELDS = {
  status: 'settings:trackers.conflict.status',
  progress: 'settings:trackers.conflict.progress',
  score: 'settings:trackers.conflict.score',
  started_on: 'settings:trackers.conflict.started_on',
  finished_on: 'settings:trackers.conflict.finished_on',
  rewatches: 'settings:trackers.conflict.rewatches',
  notes: 'settings:trackers.conflict.notes',
  private: 'settings:trackers.conflict.private',
  hidden_from_status_lists: 'settings:trackers.conflict.hidden_from_status_lists',
  priority: 'settings:trackers.conflict.priority',
  tags: 'settings:trackers.conflict.tags',
  collections: 'settings:trackers.conflict.collections',
} as const satisfies Record<keyof LibraryState, string>;

type Field = keyof typeof FIELDS;

/** What a tracker has no place for. */
const LACKS: Record<TrackerKind, readonly Field[]> = {
  anilist: ['tags'],
  mal: ['private', 'hidden_from_status_lists', 'collections'],
};

const PRIORITIES = [
  'library:editor.priority_low',
  'library:editor.priority_medium',
  'library:editor.priority_high',
] as const;

function read(json: string | null): Kept | undefined {
  try {
    return (JSON.parse(json ?? 'null') as Kept | null) ?? undefined;
  } catch {
    return undefined;
  }
}

/** Nothing is written in several ways: null, no text, no name, not once. */
const plain = (value: Kept[Field]) =>
  !value || (Array.isArray(value) && !value.length) ? null : JSON.stringify(value);

/** Where the two differ, of what is synced with the tracker. */
function differing(mine: Kept, theirs: Kept, tracker: TrackerKind, settings: Settings | undefined) {
  // MyAnimeList counts scores in whole points.
  const score = (kept: Kept) => (tracker === 'mal' && kept.score ? Math.round(kept.score / 10) : kept.score);
  return (Object.keys(FIELDS) as Field[]).filter((field) => {
    if (LACKS[tracker].includes(field)) return false;
    if (field === 'notes' && !settings?.['trackers.sync_notes']) return false;
    if (field === 'score') return settings?.['trackers.sync_scores'] !== false && score(mine) !== score(theirs);
    return plain(mine[field]) !== plain(theirs[field]);
  });
}

export function SyncConflict({
  conflict,
  busy,
  onResolve,
}: {
  conflict: SyncConflictRow;
  busy: boolean;
  onResolve: (choice: ConflictChoice) => void;
}) {
  const { t, i18n } = useTranslation(['settings', 'library', 'common', 'nav']);
  const scoreText = useScoreText(useScale());
  const naming = useNaming();
  const settings = useSettings().data;
  const show = useQuery(catalogQuery({ anilist: conflict.anilist_id })).data;
  const service = t(TRACKER_NAMES[conflict.tracker]);
  const title = show
    ? naming(show.info, show.title)
    : t('trackers.conflict_show', { id: conflict.anilist_id, service });
  const mine = read(conflict.local_json);
  const theirs = read(conflict.remote_json);
  const fields = mine && theirs ? differing(mine, theirs, conflict.tracker, settings) : [];

  function words(field: Field, kept: Kept): string {
    const value = kept[field];
    if (value === null || value === undefined || value === '') return t('trackers.conflict.none');
    if (field === 'status') return t(LIST_STATUSES[value as LibraryStatus]);
    if (field === 'score') return scoreText(value as number).full;
    if (field === 'priority') return t(PRIORITIES[value as 0 | 1 | 2] ?? PRIORITIES[0]);
    if (field === 'started_on' || field === 'finished_on') {
      return new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium', timeZone: 'UTC' }).format(
        new Date(`${String(value)}T00:00:00Z`),
      );
    }
    if (typeof value === 'boolean') return t(value ? 'trackers.conflict.yes' : 'trackers.conflict.no');
    if (typeof value === 'number') return new Intl.NumberFormat(i18n.language).format(value);
    if (Array.isArray(value)) {
      return value.length ? new Intl.ListFormat(i18n.language).format(value) : t('trackers.conflict.none');
    }
    return String(value);
  }

  return (
    <li className="flex flex-col gap-3 p-4">
      <div className="flex flex-wrap items-center gap-2">
        <Link
          to={showPath({ anilist: conflict.anilist_id })}
          lang={titleLang(title)}
          className="text-body-lg font-medium wrap-anywhere text-text hover:text-accent"
        >
          {title}
        </Link>
        <Badge icon={<CircleAlert />}>{service}</Badge>
      </div>
      {mine && theirs ? (
        <table className="w-full table-fixed text-start text-body">
          <thead className="text-caption text-text-secondary">
            <tr>
              {[t('trackers.conflict.field'), t('trackers.conflict.mine'), service].map((name) => (
                <th key={name} scope="col" className="pe-3 pb-1 text-start font-medium wrap-anywhere">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {fields.map((field) => (
              <tr key={field} className="border-t border-border/70 align-top">
                <th scope="row" className="py-1.5 pe-3 text-start font-normal wrap-anywhere text-text-secondary">
                  {t(FIELDS[field])}
                </th>
                {[mine, theirs].map((side, at) => (
                  <td key={at} className="py-1.5 pe-3 wrap-anywhere">
                    <span className="line-clamp-4">{words(field, side)}</span>
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p className="text-text-secondary">{t('trackers.conflict_remote_deleted', { service })}</p>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button loading={busy} onClick={() => onResolve('local')}>
          {t('trackers.keep_local')}
        </Button>
        <Button loading={busy} onClick={() => onResolve('remote')}>
          {t('trackers.keep_remote', { service })}
        </Button>
      </div>
    </li>
  );
}
