// SPDX-License-Identifier: GPL-3.0-or-later
// The files that are there, by show (docs/02, Downloads).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import { commands } from '../../api/commands';
import { focusSearch } from '../../app/search';
import { settingsQuery, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';
import { toastFailure } from '../../features/downloads/commands';
import { byShow, type ShowFiles } from '../../features/downloads/files';
import { downloadedFilesQuery } from '../../features/downloads/queries';
import { play } from '../../features/player/play';
import { catalogQuery } from '../../features/show/show';
import { byteSize } from '../../features/units';
import { DeleteDialog, type Deletion } from './DeleteDialog';
import { FileRow, ShowHeader } from './LibraryRows';
import { focusBack, placeOf } from './rowFocus';

/** A first guess of a row. */
const HEADER = 56;
const FILE = 44;
/** The shows that are open before a header is pressed. */
const OPEN = 3;

const heading = () => document.querySelector<HTMLElement>('h1');

/** What a question about these files is asked with. */
const askerOf = ({ all, show, files }: Deletion) =>
  all ? `[data-show="${show}"] [aria-haspopup]` : `[data-file="${files[0]?.id}"] [data-delete]`;

type Row = { show: ShowFiles; open: boolean; file?: undefined } | { show: ShowFiles; file: DownloadedFile };

export function LibraryTab() {
  const { t } = useTranslation(['downloads', 'common', 'show']);
  const client = useQueryClient();
  const settings = useSettings().data;
  const query = useQuery(downloadedFilesQuery());
  const files = query.data;
  const error = useHeldError(query);
  const [opened, setOpened] = useState<ReadonlyMap<number, boolean>>(new Map());
  const [asked, setAsked] = useState<Deletion>();
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState(1);
  // "Clean up missing" goes with the last missing file, and its neighbour has the focus then.
  // Before the next one, which would give it to the heading.
  const rescanButton = useRef<HTMLButtonElement>(null);
  const cleaning = useFocusAfter(() => rescanButton.current);
  // The list goes with its last file, and with it whatever had the focus there.
  const holding = useFocusAfter(heading);
  const ask = (deletion: Deletion) => {
    setPlace(placeOf(askerOf(deletion)));
    setAsked(deletion);
    setOpen(true);
  };

  const read = () => void client.invalidateQueries({ queryKey: ['downloads_files'] });
  const rescan = useMutation({
    mutationFn: commands.downloads_rescan,
    onSuccess: ({ checked, missing }) => {
      showToast({ level: 'success', message: t('library.rescanned', { count: checked, missing }) });
      read();
    },
    onError: toastFailure,
  });
  const clean = useMutation({
    mutationFn: commands.downloads_clean_missing,
    onSuccess: (count) => {
      showToast({ level: 'success', message: t('library.cleaned', { count }) });
      read();
    },
    onError: toastFailure,
  });

  // The host looks once more, so a file that is back is never touched.
  const forget = (file: DownloadedFile) =>
    void commands
      .downloads_forget_file(file.id)
      .then((gone) => {
        if (!gone) showToast({ level: 'info', message: t('library.back') });
      }, toastFailure)
      .then(read);
  const again = ({ anilist_id, episode, mode }: DownloadedFile) => {
    if (!settings) return;
    const item = {
      anilist_id,
      episode,
      mode,
      quality: settings['downloads.quality'],
      subtitles: settings['downloads.subtitles'],
    };
    commands.downloads_enqueue([item]).then(({ refused }) => {
      const [first] = refused;
      if (first) toastFailure(first.error);
      else showToast({ level: 'success', message: t('library.queued') });
    }, toastFailure);
  };
  const playNext = async (show: ShowFiles) => {
    const wanted = { anilist: show.anilist_id };
    try {
      const { episodes } = await client.query(catalogQuery(wanted));
      const watched = new Set(episodes.filter((one) => one.watched).map((one) => one.episode));
      const unseen = show.files.filter((file) => !watched.has(file.episode));
      const unwatched = unseen.filter((file) => !file.missing);
      // Of an episode that is there twice, the one of the usual version.
      const next =
        unwatched.find((file) => file.mode === settings?.['playback.mode'] && file.episode === unwatched[0]?.episode) ??
        unwatched[0];
      if (!next) {
        const [gone] = unseen;
        const message = gone ? t('library.next_missing', { episode: gone.episode }) : t('library.all_watched');
        return showToast({ level: 'info', message });
      }
      const { title, episode, mode } = next;
      await play(client, { show: wanted, title, episode, mode }, 'saved');
    } catch (error) {
      toastFailure(error);
    }
  };
  const changeFolder = () =>
    void commands.settings_choose_path('downloads.folder').then((chosen) => {
      if (chosen !== null) void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
    }, toastFailure);

  if (error && !files) {
    return <LoadError error={error} busy={query.isFetching} onAction={() => void query.refetch()} />;
  }
  if (!files) {
    return (
      <Waiting on="computer">
        <div className="flex flex-col gap-2">
          {Array.from({ length: 6 }, (_, at) => (
            <Skeleton key={at} className="h-11 w-full rounded-sm" />
          ))}
        </div>
      </Waiting>
    );
  }

  const named = files.map((file) => (file.title ? file : { ...file, title: t('show:untitled') }));
  const rows: Row[] = byShow(named).flatMap((show, at) => {
    const isOpen = opened.get(show.anilist_id) ?? at < OPEN;
    return [{ show, open: isOpen }, ...(isOpen ? show.files.map((file) => ({ show, file })) : [])];
  });
  const total = files.reduce((sum, file) => sum + (file.missing ? 0 : file.size_bytes), 0);
  const gone = files.some((file) => file.missing);

  return (
    <div className="flex flex-col gap-4" {...holding}>
      {rows.length === 0 ? (
        <EmptyState
          message={t('library_empty')}
          action={
            <Button variant="primary" onClick={() => focusSearch()}>
              {t('common:search_for_show')}
            </Button>
          }
        />
      ) : (
        <VirtualRows
          label={t('library.label')}
          items={rows}
          keyOf={(row) => (row.file ? `f${row.file.id}` : `s${row.show.anilist_id}`)}
          rowHeight={(row) => (row.file ? FILE : HEADER)}
        >
          {(row) =>
            row.file ? (
              <FileRow
                file={row.file}
                onDelete={() =>
                  ask({ show: row.show.anilist_id, title: row.show.title, files: [row.file], all: false })
                }
                onForget={() => forget(row.file)}
                onAgain={() => again(row.file)}
              />
            ) : (
              <ShowHeader
                show={row.show}
                open={row.open}
                onToggle={() => setOpened(new Map(opened).set(row.show.anilist_id, !row.open))}
                onPlayNext={() => void playNext(row.show)}
                onDeleteAll={() =>
                  ask({
                    show: row.show.anilist_id,
                    title: row.show.title,
                    files: row.show.files.filter((file) => !file.missing),
                    all: true,
                  })
                }
              />
            )
          }
        </VirtualRows>
      )}
      <footer className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-border pt-4">
        <span>{t('library.total', { size: byteSize(total) })}</span>
        <span className="min-w-0 flex-1 wrap-anywhere text-text-secondary">{settings?.['downloads.folder']}</span>
        <Button onClick={changeFolder}>{t('library.change_folder')}</Button>
        <Button ref={rescanButton} loading={rescan.isPending} onClick={() => rescan.mutate()}>
          {t('library.rescan')}
        </Button>
        {gone && (
          <span className="contents" {...cleaning}>
            <Button loading={clean.isPending} onClick={() => clean.mutate()}>
              {t('library.clean_up')}
            </Button>
          </span>
        )}
      </footer>
      <DeleteDialog
        asked={asked}
        open={open}
        onOpenChange={setOpen}
        returnFocus={() => (asked ? focusBack(askerOf(asked), place) : null)}
      />
    </div>
  );
}
