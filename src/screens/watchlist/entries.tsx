// SPDX-License-Identifier: GPL-3.0-or-later
// A show on a list, as a card or as a row, and its menu (docs/02, Watchlist).
import { useQueryClient } from '@tanstack/react-query';
import { Ellipsis, Info, Play, Star, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { coverUrl } from '../../api/images';
import { useSettings } from '../../app/queries';
import { PosterCard } from '../../components/PosterCard';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Tooltip } from '../../components/ui/Tooltip';
import { Menu, MenuGroup, MenuItem, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import type { Named } from '../../features/library/arrange';
import { play } from '../../features/player/play';
import { LIST_STATUSES, titleLang } from '../../features/show/facts';
import { showKey, showPath } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { useShowActions } from '../../features/show/useShowActions';

export interface EntryProps {
  item: Named;
  onScore: () => void;
  onRemove: () => void;
}

/** Plays the next episode, where the source was seen to have one. */
function usePlayNext({ item }: Pick<EntryProps, 'item'>) {
  const client = useQueryClient();
  const settings = useSettings();
  const show = { anilist: item.show.anilist_id };
  const chosen = useShowStore((state) => state.modes[showKey(show)]);
  // A started episode is gone on with as it was started. The page's switch is for the others.
  const picked = item.started ? (item.mode ?? chosen) : (chosen ?? item.mode);
  const mode = picked ?? settings.data?.['playback.mode'] ?? 'sub';
  const { next: episode, title } = item;
  return episode === null ? undefined : () => void play(client, { show, title, episode, mode }, 'resume');
}

/** Mounted while the menu is open. */
function EntryMenu({ item, onScore, onRemove }: EntryProps) {
  const { t } = useTranslation(['library', 'show', 'common']);
  const navigate = useNavigate();
  const show = { anilist: item.show.anilist_id };
  const actions = useShowActions(show);
  const start = usePlayNext({ item });

  return (
    <>
      {start && (
        <MenuItem icon={<Play />} onClick={start}>
          {t('menu.play_next')}
        </MenuItem>
      )}
      <MenuItem icon={<Info />} onClick={() => void navigate(showPath(show))}>
        {t('menu.open')}
      </MenuItem>
      <MenuItem icon={<Star />} onClick={onScore}>
        {t('menu.score')}
      </MenuItem>
      <MenuItem icon={<Trash2 />} onClick={onRemove}>
        {t('show:watchlist.remove')}
      </MenuItem>
      <MenuGroup label={t('menu.status')}>
        <MenuRadioGroup value={item.entry.status} onValueChange={(next) => actions.setStatus(next as LibraryStatus)}>
          {(Object.keys(LIST_STATUSES) as LibraryStatus[]).map((status) => (
            <MenuRadioItem key={status} value={status}>
              {t(LIST_STATUSES[status])}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </MenuGroup>
    </>
  );
}

/** "7 / 28", and "New episode" where one came out since. */
function useProgress({ entry, show: { info }, new: fresh }: Named) {
  const { t } = useTranslation('library');
  const total = info?.episodes_total;
  const count = total
    ? t('progress', { watched: entry.progress, total })
    : t('progress_unknown', { watched: entry.progress });
  return { count, news: fresh ? t('new_episode') : undefined };
}

export function EntryCard(props: EntryProps) {
  const { item } = props;
  const navigate = useNavigate();
  const { count, news } = useProgress(item);
  const { anilist_id: id, info } = item.show;
  const total = info?.episodes_total;

  return (
    <ContextMenu menu={<EntryMenu {...props} />}>
      <PosterCard
        title={item.title}
        lang={titleLang(item.title)}
        facts={news ? [count, news] : [count]}
        image={info?.poster ? coverUrl(id, 'large') : undefined}
        color={info?.cover_color ?? undefined}
        progress={total ? Math.min(item.entry.progress / total, 1) : undefined}
        onClick={() => void navigate(showPath({ anilist: id }))}
      />
    </ContextMenu>
  );
}

/**
 * The columns of the list view, the same for its header and its rows. Where the list is too
 * narrow for all five, the title takes a line above the other four.
 */
export const COLUMNS =
  'grid grid-cols-4 items-center gap-x-3 *:first:col-span-4 @2xl:grid-cols-[minmax(0,1fr)_4rem_10rem_7rem_7rem] @2xl:*:first:col-span-1';

/**
 * The value is read with the name of its column, and a missing one is not read at all. `more` is a
 * second fact beside it, which says itself.
 */
function Cell({ value, read, more }: { value: string | undefined; read: string; more?: string }) {
  const { t } = useTranslation('library');
  return (
    <span className="text-numeric wrap-anywhere">
      <span aria-hidden="true">{value ?? t('none')}</span>
      {value !== undefined && <span className="sr-only">{read}</span>}
      {more && (
        <>
          {' '}
          <span className="ms-1">{more}</span>
        </>
      )}
    </span>
  );
}

export function EntryRow(props: EntryProps) {
  const { item } = props;
  const { t, i18n } = useTranslation('library');
  const navigate = useNavigate();
  const { count: progress, news } = useProgress(item);
  const { score, started_on, finished_on } = item.entry;
  const points =
    score === null ? undefined : new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(score / 10);
  const dates = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium', timeZone: 'UTC' });
  const date = (day: string | null) => (day === null ? undefined : dates.format(new Date(`${day}T00:00:00Z`)));
  const menu = <EntryMenu {...props} />;

  return (
    <ListRow
      onClick={() => void navigate(showPath({ anilist: item.show.anilist_id }))}
      wrap={(row) => (
        <ContextMenu menu={menu}>
          <Tooltip label={item.title}>{row}</Tooltip>
        </ContextMenu>
      )}
      actions={
        <Menu trigger={<IconButton label={t('menu.open_menu', { title: item.title })} icon={<Ellipsis />} />}>
          {menu}
        </Menu>
      }
    >
      <span className={COLUMNS}>
        <span lang={titleLang(item.title)} className="truncate">
          {item.title}
        </span>
        <Cell value={points} read={t('cell.score', { value: points })} />
        <Cell value={progress} read={t('cell.progress', { value: progress })} more={news} />
        <Cell value={date(started_on)} read={t('cell.started', { value: date(started_on) })} />
        <Cell value={date(finished_on)} read={t('cell.finished', { value: date(finished_on) })} />
      </span>
    </ListRow>
  );
}
