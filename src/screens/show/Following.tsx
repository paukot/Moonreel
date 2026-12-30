// SPDX-License-Identifier: GPL-3.0-or-later
// What those say of a show whom the user follows on AniList. Nothing without an account there.
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { FollowedEntry } from '../../api/bindings/FollowedEntry';
import { anilistPicture } from '../../api/images';
import { openPage } from '../../app/openPage';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Avatar } from '../../components/ui/Avatar';
import { ListRow } from '../../components/ui/ListRow';
import { useScale, useScoreText } from '../../features/library/score';
import { LIST_STATUSES } from '../../features/show/facts';
import { useShowOnAnilist } from '../../features/trackers/anilist';
import { Part } from './Part';

export function Following({ show }: { show: AnilistId }) {
  const { t } = useTranslation('show');
  const asked = useShowOnAnilist(show);
  const error = useHeldError(asked, String(show));
  const entries = asked.data?.following;
  if (!error && !entries?.length) return null;
  return (
    <Part title={t('following')}>
      {entries ? (
        <ul className="-mx-3 grid grid-cols-1 @sm:grid-cols-2">
          {entries.map((entry) => (
            <li key={entry.name}>
              <Entry entry={entry} />
            </li>
          ))}
        </ul>
      ) : (
        <LoadError error={error} busy={asked.isFetching} onAction={() => void asked.refetch()} />
      )}
    </Part>
  );
}

function Entry({ entry }: { entry: FollowedEntry }) {
  const { t } = useTranslation(['show', 'common']);
  const inWords = useScoreText(useScale());
  const { name, page, avatar_url, status, progress, score } = entry;
  const facts = [
    t(LIST_STATUSES[status]),
    ...(progress > 0 && status !== 'completed' ? [t('episode_count_short', { count: progress })] : []),
    ...(score === null ? [] : [inWords(score).full]),
  ];
  return (
    <ListRow onClick={() => openPage(page ?? `https://anilist.co/user/${encodeURIComponent(name)}`)}>
      <span className="flex items-center gap-3 py-1">
        <Avatar name={name} image={anilistPicture(avatar_url)?.src} />
        <span className="flex min-w-0 flex-col">
          <span className="truncate text-label">{name}</span>
          <span className="flex flex-wrap text-caption text-text-secondary">
            <Facts facts={facts} />
          </span>
        </span>
      </span>
    </ListRow>
  );
}
