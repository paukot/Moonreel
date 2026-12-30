// SPDX-License-Identifier: GPL-3.0-or-later
import { FolderOpen, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import { commands } from '../../api/commands';
import { Facts } from '../../components/Facts';
import { Button } from '../../components/ui/Button';
import { fileName, fileTags } from '../../features/local/files';

/** The files of a show that are no episodes, such as an opening without its titles. */
export function Extras({
  files,
  onPlay,
}: {
  files: readonly LocalMediaFile[];
  onPlay: (file: LocalMediaFile) => void;
}) {
  const { t } = useTranslation(['show', 'local']);
  return (
    <ul aria-label={t('local:show.extras')} className="flex flex-col gap-2">
      {files.map((file) => (
        <li
          key={file.id}
          className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-surface-2 px-4 py-2.5"
        >
          <div className="min-w-0">
            <p className="text-label wrap-anywhere">{fileName(file)}</p>
            <p className="flex flex-wrap text-caption text-text-muted">
              <Facts facts={fileTags(file)} />
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button icon={<Play />} onClick={() => onPlay(file)}>
              {t('row.play')}
            </Button>
            <Button variant="ghost" icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(file.id)}>
              {t('local:show.reveal_folder')}
            </Button>
          </div>
        </li>
      ))}
    </ul>
  );
}
