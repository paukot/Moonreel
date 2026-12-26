// SPDX-License-Identifier: GPL-3.0-or-later
// What was watched, by day, the newest first (docs/02, History).
import { useInfiniteQuery, useQueryClient } from '@tanstack/react-query';
import { Ellipsis, Info, Play, Trash2 } from 'lucide-react';
import { memo, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { HistoryCursor } from '../../api/bindings/HistoryCursor';
import type { HistoryItem } from '../../api/bindings/HistoryItem';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useSettings } from '../../app/queries';
import { focusSearch } from '../../app/search';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { Skeleton } from '../../components/ui/Skeleton';
import { Tooltip } from '../../components/ui/Tooltip';
import { showToast } from '../../components/ui/toasts';
import { useHeldError } from '../../components/useHeldError';
import { useHeldFocus } from '../../components/useHeldFocus';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { play } from '../../features/player/play';
import { titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { ClearDialog } from './ClearDialog';
import { dayBefore, dayOf, useToday } from './days';

const PAGE = 100;
/** A row, and one that carries the heading of its day. */
const ROW = 44;
const FIRST_ROW = 84;

// Named in full, so that the check of the translation files finds them.
const PLAYERS = {
  embedded: 'backend.embedded',
  mpv: 'backend.mpv',
  iina: 'backend.iina',
  vlc: 'backend.vlc',
  syncplay: 'backend.syncplay',
  custom: 'backend.custom',
  // A sitting of an import that did not say what played it.
  unknown: 'backend.unknown',
} as const;

function remove(id: number) {
  commands.history_remove(id).catch((error: unknown) => {
    const { title, body } = errorText(toIpcError(error));
    showToast({ level: 'danger', title, message: body });
  });
}

/** Memoised: the list is drawn anew as it scrolls, and a row has its menus to build. */
const Sitting = memo(function Sitting({ item, title }: { item: HistoryItem; title: string }) {
  const { t, i18n } = useTranslation(['history', 'common']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const show = { anilist: item.show.anilist_id };
  const { episode } = item;
  const time = new Intl.DateTimeFormat(i18n.language, { timeStyle: 'short' }).format(item.started_at * 1000);
  const player = PLAYERS[item.backend as keyof typeof PLAYERS];
  const mode = item.mode ?? settings.data?.['playback.mode'] ?? 'sub';
  const menu = (
    <>
      <MenuItem icon={<Info />} onClick={() => void navigate(showPath(show))}>
        {t('row.open')}
      </MenuItem>
      <MenuItem icon={<Trash2 />} onClick={() => remove(item.id)}>
        {t('row.remove')}
      </MenuItem>
    </>
  );

  return (
    <ListRow
      onClick={() => void play(client, { show, title, episode, mode }, 'resume')}
      wrap={(row) => (
        <ContextMenu menu={menu}>
          <Tooltip label={title}>{row}</Tooltip>
        </ContextMenu>
      )}
      actions={
        <Menu trigger={<IconButton label={t('row.open_menu', { title, episode })} icon={<Ellipsis />} />}>{menu}</Menu>
      }
    >
      <span className="grid grid-cols-[5rem_minmax(0,1fr)_4rem_7rem_1.25rem] items-center gap-3">
        <span className="text-numeric">{time}</span>
        <span className="flex min-w-0 gap-x-2">
          <span lang={titleLang(title)} className="min-w-0 truncate">
            {title}
          </span>
          <span className="shrink-0 text-text-secondary">{t('episode', { episode })}</span>
        </span>
        <span className="text-numeric text-text-muted">
          {t('minutes', { minutes: Math.max(1, Math.round(item.seconds_watched / 60)) })}
        </span>
        <span className="text-caption wrap-anywhere text-text-muted">{player ? t(player) : item.backend}</span>
        <Play aria-hidden="true" className="size-4" />
      </span>
    </ListRow>
  );
});

export function HistoryScreen() {
  const { t, i18n } = useTranslation(['history', 'nav', 'common']);
  const pages = useInfiniteQuery({
    queryKey: ['history_list'],
    queryFn: ({ pageParam }) => commands.history_list({ before: pageParam ?? undefined, limit: PAGE }),
    initialPageParam: null as HistoryCursor | null,
    getNextPageParam: (last) => last.next ?? undefined,
  });
  const naming = useNaming();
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
            <Skeleton key={at} className="h-11 w-full" />
          ))}
        </div>
      </Waiting>
    );
  } else if (!rows.length && !pages.hasNextPage) {
    shown = (
      <EmptyState
        message={t('empty')}
        action={
          <Button variant="primary" onClick={() => focusSearch()}>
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
        <ClearDialog />
      </div>
      {shown}
    </div>
  );
}
