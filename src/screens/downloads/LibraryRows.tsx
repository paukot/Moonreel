// SPDX-License-Identifier: GPL-3.0-or-later
// A show of the library and a file of it (docs/02, Downloads).
import { useQueryClient } from '@tanstack/react-query';
import { ChevronDown, ChevronRight, Ellipsis, FolderOpen, Play, Trash2, TriangleAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import { commands } from '../../api/commands';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { ListRow } from '../../components/ui/ListRow';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { toastFailure } from '../../features/downloads/commands';
import type { ShowFiles } from '../../features/downloads/files';
import { play } from '../../features/player/play';
import { titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';
import { shortDuration } from '../../features/time';
import { byteSize } from '../../features/units';

// Written out, so that the check of the strings finds them.
const SUBTITLES = {
  embedded: 'library.subtitles.embedded',
  sidecar: 'library.subtitles.sidecar',
  none: 'library.subtitles.none',
} as const;

export function ShowHeader({
  show,
  open,
  onToggle,
  onPlayNext,
  onDeleteAll,
}: {
  show: ShowFiles;
  open: boolean;
  onToggle: () => void;
  onPlayNext: () => void;
  onDeleteAll: () => void;
}) {
  const { t } = useTranslation(['downloads']);
  const navigate = useNavigate();
  const { title, anilist_id } = show;
  return (
    <div data-show={anilist_id} className="flex items-center gap-2 pt-3">
      <h2 className="min-w-0 flex-1">
        <button
          type="button"
          aria-expanded={open}
          onClick={onToggle}
          className="flex min-h-11 w-full flex-wrap items-center gap-x-4 rounded-sm px-2 text-start wrap-anywhere hover:bg-surface-3 controller:min-h-14"
        >
          {open ? <ChevronDown className="size-4 shrink-0" /> : <ChevronRight className="size-4 shrink-0" />}
          <span lang={titleLang(title)} className="min-w-0 flex-1 text-heading">
            {title}
          </span>
          <span className="flex gap-4 text-caption text-text-muted">
            <span>{t('library.episodes', { count: show.files.length })}</span>
            <span>{byteSize(show.size_bytes)}</span>
          </span>
        </button>
      </h2>
      <Menu trigger={<IconButton label={t('library.menu', { title })} icon={<Ellipsis />} />}>
        <MenuItem icon={<Play />} onClick={onPlayNext}>
          {t('library.play_next')}
        </MenuItem>
        {show.files.some((file) => !file.missing) && (
          <MenuItem icon={<Trash2 />} onClick={onDeleteAll}>
            {t('library.delete_all')}
          </MenuItem>
        )}
        <MenuItem onClick={() => void navigate(showPath({ anilist: anilist_id }))}>{t('action.open_show')}</MenuItem>
      </Menu>
    </div>
  );
}

export function FileRow({
  file,
  onDelete,
  onForget,
  onAgain,
}: {
  file: DownloadedFile;
  onDelete: () => void;
  onForget: () => void;
  onAgain: () => void;
}) {
  const { t } = useTranslation(['downloads', 'show', 'settings']);
  const client = useQueryClient();
  const { id, anilist_id, title, episode, mode, incomplete } = file;
  const named = { title, episode };
  const facts = [
    t('row.episode', { episode }),
    file.quality,
    t(mode === 'sub' ? 'show:sub' : 'show:dub'),
    t(SUBTITLES[file.subtitles]),
    byteSize(file.size_bytes),
  ];
  const line = (
    <span className="flex flex-wrap gap-x-4">{facts.map((fact, at) => fact && <span key={at}>{fact}</span>)}</span>
  );

  if (file.missing) {
    return (
      <div data-file={id} className="flex min-h-11 flex-wrap items-center gap-x-4 gap-y-1 px-3 py-1 text-text-muted">
        <div className="min-w-0 flex-1">{line}</div>
        <span>{t('library.missing')}</span>
        <Button aria-label={t('library.forget_named', named)} onClick={onForget}>
          {t('library.forget')}
        </Button>
      </div>
    );
  }
  return (
    <div data-file={id}>
      <ListRow
        onClick={() => void play(client, { show: { anilist: anilist_id }, title, episode, mode }, 'saved')}
        second={
          incomplete && (
            <span className="flex flex-wrap items-center gap-x-3 pt-1">
              <Badge icon={<TriangleAlert className="size-4 text-warning" />}>{t('row.incomplete')}</Badge>
              <span>
                {t('library.length', {
                  found: shortDuration(incomplete.found_s),
                  expected: shortDuration(incomplete.expected_s),
                })}
              </span>
            </span>
          )
        }
        actions={
          <>
            {incomplete && (
              <Button aria-label={t('library.again_named', named)} onClick={onAgain}>
                {t('library.again')}
              </Button>
            )}
            <IconButton
              label={t('library.reveal', named)}
              icon={<FolderOpen />}
              onClick={() => void commands.downloads_reveal_file(id).catch(toastFailure)}
            />
            <IconButton data-delete label={t('library.delete', named)} icon={<Trash2 />} onClick={onDelete} />
          </>
        }
      >
        {line}
      </ListRow>
    </div>
  );
}
