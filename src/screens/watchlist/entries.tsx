// SPDX-License-Identifier: GPL-3.0-or-later
// A show on a list, as a card or as a row, and its menu (docs/02, My List).
import { useQueryClient } from '@tanstack/react-query';
import { Check, Ellipsis, Info, Pencil, Play, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { coverOf } from '../../api/images';
import { useSettings } from '../../app/queries';
import { Picture } from '../../components/Picture';
import { PosterCard } from '../../components/PosterCard';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Tooltip } from '../../components/ui/Tooltip';
import { Menu, MenuGroup, MenuItem, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import type { Named } from '../../features/library/arrange';
import { useScale, useScoreText } from '../../features/library/score';
import { play } from '../../features/player/play';
import { FORMATS, LIST_STATUSES, titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';
import { useShowActions } from '../../features/show/useShowActions';

export interface EntryProps {
  item: Named;
  onEdit: () => void;
  onRemove: () => void;
}

/** Plays the next episode, where the source was seen to have one. */
function usePlayNext({ item }: Pick<EntryProps, 'item'>) {
  const client = useQueryClient();
  const settings = useSettings();
  const show = { anilist: item.show.anilist_id };
  const mode = item.mode ?? settings.data?.['playback.mode'] ?? 'sub';
  const { next: episode, title } = item;
  return episode === null ? undefined : () => void play(client, { show, title, episode, mode }, 'resume');
}

/** Mounted while the menu is open. */
export function EntryMenu({ item, onEdit, onRemove }: EntryProps) {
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
      <MenuItem icon={<Pencil />} onClick={onEdit}>
        {t('show:watchlist.edit')}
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

export function EntryCard({ item }: Pick<EntryProps, 'item'>) {
  const navigate = useNavigate();
  const { count, news } = useProgress(item);
  const { anilist_id: id, info } = item.show;
  const total = info?.episodes_total;

  return (
    <PosterCard
      title={item.title}
      lang={titleLang(item.title)}
      facts={news ? [count, news] : [count]}
      image={info?.poster ? coverOf(id) : undefined}
      color={info?.cover_color ?? undefined}
      progress={total ? Math.min(item.entry.progress / total, 1) : undefined}
      show={id}
      onClick={() => void navigate(showPath({ anilist: id }))}
    />
  );
}

/**
 * The columns of the list view, the same for its header and its rows. Where the list is too
 * narrow for all five, the title takes a line above the other four.
 */
export const COLUMNS =
  'grid grid-cols-4 items-center gap-x-3 *:first:col-span-4 @min-[42rem]:grid-cols-[minmax(0,1fr)_4rem_10rem_7rem_7rem] @min-[42rem]:*:first:col-span-1';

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

/** The score as the account writes it, for a cell and to be read. */
function useScore({ entry: { score } }: Named) {
  const text = useScoreText(useScale());
  return score === null ? undefined : text(score);
}

export function EntryRow(props: EntryProps) {
  const { item } = props;
  const { t, i18n } = useTranslation('library');
  const navigate = useNavigate();
  const { count: progress, news } = useProgress(item);
  const { started_on, finished_on } = item.entry;
  const score = useScore(item);
  const dates = new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium', timeZone: 'UTC' });
  const date = (day: string | null) => (day === null ? undefined : dates.format(new Date(`${day}T00:00:00Z`)));

  return (
    <ListRow
      show={item.show.anilist_id}
      onClick={() => void navigate(showPath({ anilist: item.show.anilist_id }))}
      wrap={(row) => <Tooltip label={item.title}>{row}</Tooltip>}
      actions={
        <Menu trigger={<IconButton label={t('menu.open_menu', { title: item.title })} icon={<Ellipsis />} />}>
          <EntryMenu {...props} />
        </Menu>
      }
    >
      <span className={COLUMNS}>
        <span lang={titleLang(item.title)} className="truncate">
          {item.title}
        </span>
        <Cell value={score?.short} read={t('cell.score', { value: score?.full })} />
        <Cell value={progress} read={t('cell.progress', { value: progress })} more={news} />
        <Cell value={date(started_on)} read={t('cell.started', { value: date(started_on) })} />
        <Cell value={date(finished_on)} read={t('cell.finished', { value: date(finished_on) })} />
      </span>
    </ListRow>
  );
}

/** The columns of the table, as those of the list view above. */
export const TABLE =
  'grid grid-cols-[2rem_repeat(3,minmax(0,1fr))] items-center gap-x-3 *:nth-2:col-span-3 *:nth-3:col-start-2 @min-[42rem]:grid-cols-[2rem_minmax(0,1fr)_4rem_9rem_7rem] @min-[42rem]:*:nth-2:col-span-1 @min-[42rem]:*:nth-3:col-start-auto';

function Thumb({ item: { show } }: Pick<EntryProps, 'item'>) {
  return (
    <span
      className="h-12 w-8 shrink-0 overflow-hidden rounded-sm bg-surface-3"
      style={{ backgroundColor: show.info?.cover_color ?? undefined }}
    >
      {show.info?.poster && <Picture image={coverOf(show.anilist_id)} width={8} lazy className="size-full" />}
    </span>
  );
}

/** A row of the table, with a button that counts one more episode. */
export function TableRow(props: EntryProps) {
  const { item } = props;
  const { t } = useTranslation(['library', 'show']);
  const navigate = useNavigate();
  const { count: progress, news } = useProgress(item);
  const show = { anilist: item.show.anilist_id };
  const actions = useShowActions(show);
  const score = useScore(item);
  const { format: word = null, episodes_total: total = null } = item.show.info ?? {};
  const name = FORMATS[word as keyof typeof FORMATS];
  const format = name && t(name);
  const following = String(item.entry.progress + 1);

  return (
    <ListRow
      show={show.anilist}
      onClick={() => void navigate(showPath(show))}
      wrap={(row) => <Tooltip label={item.title}>{row}</Tooltip>}
      actions={
        <>
          <Button
            variant="ghost"
            className="w-14 shrink-0 px-0"
            aria-label={t('plus_one', { title: item.title, episode: following })}
            disabled={total !== null && item.entry.progress >= total}
            onClick={() => actions.mark([following], true)}
          >
            {t('plus')}
          </Button>
          <Menu trigger={<IconButton label={t('menu.open_menu', { title: item.title })} icon={<Ellipsis />} />}>
            <EntryMenu {...props} />
          </Menu>
        </>
      }
    >
      <span className={TABLE}>
        <Thumb item={item} />
        <span lang={titleLang(item.title)} className="truncate">
          {item.title}
        </span>
        <Cell value={score?.short} read={t('cell.score', { value: score?.full })} />
        <Cell value={progress} read={t('cell.progress', { value: progress })} more={news} />
        <Cell value={format} read={t('cell.format', { value: format })} />
      </span>
    </ListRow>
  );
}

/** A show to take into what is done with several at once. */
export function SelectRow({ item, selected, onToggle }: { item: Named; selected: boolean; onToggle: () => void }) {
  const { count } = useProgress(item);
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={selected}
      onClick={onToggle}
      className={cn(
        'flex min-h-14 w-full min-w-0 items-center gap-3 rounded-sm px-3 py-1 text-start text-text hover:bg-surface-3',
        selected && 'bg-selected',
      )}
    >
      <span
        aria-hidden="true"
        className={cn(
          'flex size-5 shrink-0 items-center justify-center rounded-sm border',
          selected ? 'border-accent bg-accent text-on-accent' : 'border-control-border bg-surface-1',
        )}
      >
        {selected && <Check className="size-4" />}
      </span>
      <Thumb item={item} />
      <span lang={titleLang(item.title)} className="min-w-0 flex-1 truncate">
        {item.title}
      </span>
      <span className="shrink-0 text-numeric text-text-secondary">{count}</span>
    </button>
  );
}
