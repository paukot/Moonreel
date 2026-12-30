// SPDX-License-Identifier: GPL-3.0-or-later
// What was watched, by day, the newest first (docs/02, History).
import { useInfiniteQuery, useQueryClient } from '@tanstack/react-query';
import { ChartColumn, Ellipsis, Info, Play, RotateCcw, Trash2 } from 'lucide-react';
import { memo, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { HistoryCursor } from '../../api/bindings/HistoryCursor';
import type { HistoryItem } from '../../api/bindings/HistoryItem';
import { commands } from '../../api/commands';
import { UNTIL_TOLD } from '../../app/lifetimes';
import { frameOf } from '../../api/images';
import { useSettings } from '../../app/queries';
import { openSearch } from '../../app/search';
import { toastError } from '../../app/toastError';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { Picture } from '../../components/Picture';
import { ScreenHeading } from '../../components/ScreenHeading';
import { sendOff } from '../../components/sendOff';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { ProgressBar } from '../../components/ui/ProgressBar';
import { Skeleton } from '../../components/ui/Skeleton';
import { Tooltip } from '../../components/ui/Tooltip';
import { useHeldError } from '../../components/useHeldError';
import { useHeldFocus } from '../../components/useHeldFocus';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { play } from '../../features/player/play';
import { titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { ClearDialog } from './ClearDialog';
import { dayBefore, dayOf, useToday } from '../../features/days';
import { useUsablePictures } from '../../components/useUsablePictures';

const PAGE = 100;
/** A row, and one that carries the heading of its day. */
const ROW = 88;
const FIRST_ROW = 128;

function remove(id: number, row: HTMLElement | null) {
  sendOff(row, () => commands.history_remove(id)).catch(toastError);
}

/** The picture of the episode, or its number where there is none. */
function Frame({ item: { file_id, episode, position, duration } }: { item: HistoryItem }) {
  const { t } = useTranslation('a11y');
  const [usable, fail] = useUsablePictures();
  const frame = usable(file_id === null ? undefined : frameOf(file_id));
  return (
    <span className="relative flex aspect-video w-24 shrink-0 items-center justify-center overflow-hidden rounded-sm bg-surface-3 @sm:w-32">
      {frame ? (
        <Picture image={frame} width={{ base: 32 }} lazy className="size-full" onFail={() => fail(frame)} />
      ) : (
        <span aria-hidden="true" className="truncate p-2 text-title text-text-secondary">
          {episode}
        </span>
      )}
      {position > 0 && !!duration && (
        <ProgressBar
          value={position / duration}
          label={t('watch_progress')}
          onPicture
          className="absolute inset-x-1 bottom-1 w-auto"
        />
      )}
    </span>
  );
}

/** Memoised: the list is drawn anew as it scrolls, and a row has its menus to build. */
const Sitting = memo(function Sitting({ item, title }: { item: HistoryItem; title: string }) {
  const { t, i18n } = useTranslation(['history', 'common', 'local']);
  const client = useQueryClient();
  const box = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const settings = useSettings();
  const show = { anilist: item.show.anilist_id };
  const { episode, position, duration } = item;
  const time = new Intl.DateTimeFormat(i18n.language, { timeStyle: 'short' }).format(item.started_at * 1000);
  const mode = item.mode ?? settings.data?.['playback.mode'] ?? 'sub';
  const here = item.file_id !== null;
  const left = position > 0 && duration ? Math.max(1, Math.ceil((duration - position) / 60)) : undefined;
  const goesOn = position > 0;
  const open = () => void navigate(showPath(show));
  const start = () => void play(client, { show, title, episode, mode }, 'resume');
  const does = t(goesOn ? 'resume' : 'replay');
  const icon = goesOn ? <Play aria-hidden="true" /> : <RotateCcw aria-hidden="true" />;
  const menu = (
    <>
      {here && (
        <MenuItem icon={icon} onClick={start}>
          {does}
        </MenuItem>
      )}
      <MenuItem icon={<Info />} onClick={open}>
        {t('row.open')}
      </MenuItem>
      <MenuItem icon={<Trash2 />} onClick={() => remove(item.id, box.current)}>
        {t('row.remove')}
      </MenuItem>
    </>
  );

  return (
    <div ref={box}>
      <ListRow
        onClick={here ? start : open}
        wrap={(row) => (
          <ContextMenu menu={menu}>
            <Tooltip label={title}>{row}</Tooltip>
          </ContextMenu>
        )}
        actions={
          <Menu trigger={<IconButton label={t('row.open_menu', { title, episode })} icon={<Ellipsis />} />}>
            {menu}
          </Menu>
        }
      >
        <span className="flex items-center gap-4 py-1">
          <Frame item={item} />
          <span className="flex min-w-0 flex-1 flex-col">
            <span lang={titleLang(title)} className="truncate text-label">
              {title}
            </span>
            <span className="text-text-secondary">
              <Facts
                facts={[
                  t('episode', { episode }),
                  ...(left ? [t('left', { count: left })] : item.watched ? [t('watched')] : []),
                ]}
              />
            </span>
            <span className="text-caption text-text-secondary">
              <Facts facts={[time, t('minutes', { minutes: Math.max(1, Math.round(item.seconds_watched / 60)) })]} />
            </span>
          </span>
          <span className="hidden shrink-0 items-center gap-2 text-label text-text-secondary @sm:flex">
            {here ? (
              <>
                {icon}
                {does}
              </>
            ) : (
              t('local:show.not_here')
            )}
          </span>
        </span>
      </ListRow>
    </div>
  );
});

export function HistoryScreen() {
  const { t, i18n } = useTranslation(['history', 'nav', 'common']);
  const pages = useInfiniteQuery({
    queryKey: ['history_list'],
    queryFn: ({ pageParam }) => commands.history_list({ before: pageParam ?? undefined, limit: PAGE }),
    initialPageParam: null as HistoryCursor | null,
    staleTime: UNTIL_TOLD,
    getNextPageParam: (last) => last.next ?? undefined,
  });
  const naming = useNaming();
  const navigate = useNavigate();
  const now = useToday();
  const items = pages.data?.pages.flatMap((page) => page.items);
  const error = useHeldError(pages);

  const named = new Map([
    [dayOf(now), t('today')],
    [dayOf(dayBefore(now)), t('yesterday')],
  ]);
  const heading = (moment: Date) =>
    named.get(dayOf(moment)) ??
    new Intl.DateTimeFormat(i18n.language, {
      weekday: 'long',
      day: 'numeric',
      month: 'long',
      year: moment.getFullYear() === now.getFullYear() ? undefined : 'numeric',
    }).format(moment);
  // The first sitting of a day carries its heading, so that the list stays one list.
  const dayAt = (item: HistoryItem) => dayOf(new Date(item.started_at * 1000));
  const rows = items?.map((item, at) => {
    const first = at === 0 || dayAt(item) !== dayAt(items[at - 1]);
    return { item, day: first ? heading(new Date(item.started_at * 1000)) : undefined };
  });

  // A row or the whole list can go while it has the focus. The list gives it to a neighbour
  // itself. With the list gone, the heading has it.
  const root = useRef<HTMLDivElement>(null);
  const [held, holding] = useHeldFocus();
  // The box under the list goes once its page is read, with the button that has the focus.
  // That then goes on to the first row of what was read.
  const [retryRef, holdingRetry] = useHeldFocus();
  const readBefore = useRef(0);
  const [reveal, setReveal] = useState<{ key: string }>();
  const keepFocus = useEffectEvent(() => {
    if (pages.isFetchNextPageError) readBefore.current = rows?.length ?? 0;
    if (document.activeElement !== document.body) return;
    const next = rows?.[readBefore.current] ?? rows?.at(-1);
    if (retryRef.current && !pages.isFetchNextPageError && next) {
      retryRef.current = false;
      setReveal({ key: String(next.item.id) });
    } else if (held.current) {
      root.current?.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  });
  useLayoutEffect(() => keepFocus());

  const further = () => void pages.fetchNextPage({ cancelRefetch: false });

  let shown;
  if (error && !rows) {
    shown = <LoadError error={error} busy={pages.isFetching} onAction={() => void pages.refetch()} />;
  } else if (!rows) {
    shown = (
      <Waiting on="computer">
        <div className="flex flex-col gap-2">
          {Array.from({ length: 8 }, (_, at) => (
            <Skeleton key={at} className="h-20 w-full rounded-sm" />
          ))}
        </div>
      </Waiting>
    );
  } else if (!rows.length && !pages.hasNextPage) {
    shown = (
      <EmptyState
        message={t('empty')}
        action={
          <Button variant="primary" onClick={() => openSearch()}>
            {t('nav:search')}
          </Button>
        }
      />
    );
  } else {
    shown = (
      <div className="flex flex-col gap-4">
        <VirtualRows
          label={t('nav:history')}
          items={rows}
          keyOf={(row) => String(row.item.id)}
          rowHeight={(row) => (row.day ? FIRST_ROW : ROW)}
          reveal={reveal}
          onNearEnd={() => {
            // A page that could not be read is asked for by hand.
            if (pages.hasNextPage && !pages.isFetching && !pages.isFetchNextPageError) further();
          }}
        >
          {({ item, day }) => (
            <>
              {day && <h2 className="px-3 pt-3 pb-1 text-heading">{day}</h2>}
              <Sitting item={item} title={naming(item.show.info, item.show.title)} />
            </>
          )}
        </VirtualRows>
        {pages.isFetchNextPageError && (
          <div {...holdingRetry}>
            <LoadError error={pages.error} busy={pages.isFetchingNextPage} onAction={further} />
          </div>
        )}
      </div>
    );
  }

  return (
    <div ref={root} className="flex flex-col gap-6" {...holding}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <ScreenHeading>{t('nav:history')}</ScreenHeading>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="ghost" icon={<ChartColumn />} onClick={() => void navigate('/stats')}>
            {t('statistics')}
          </Button>
          <ClearDialog />
        </div>
      </div>
      {shown}
    </div>
  );
}
