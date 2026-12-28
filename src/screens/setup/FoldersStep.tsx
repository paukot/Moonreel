// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { FolderPlus, HardDrive, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import {
  localRootsQuery,
  useAddLibraryRoot,
  useRemoveLibraryRoot,
  useScanLocalLibrary,
} from '../../features/local/queries';
import { StepFrame } from './StepFrame';

export function FoldersStep({
  onBack,
  onFinish,
  isFinishing,
}: {
  onBack: () => void;
  onFinish: () => void;
  isFinishing: boolean;
}) {
  const { t } = useTranslation(['local', 'setup']);
  const roots = useQuery(localRootsQuery);
  const addRoot = useAddLibraryRoot();
  const removeRoot = useRemoveLibraryRoot();
  const scan = useScanLocalLibrary();
  const list = roots.data ?? [];

  const handleFinish = () => {
    if (list.length > 0) {
      scan.mutate();
    }
    onFinish();
  };

  return (
    <StepFrame
      title={t('setup.title')}
      onBack={onBack}
      actions={
        <Button variant="primary" loading={isFinishing} onClick={handleFinish}>
          {t('setup:finish')}
        </Button>
      }
    >
      <div className="flex flex-col gap-4">
        <p className="text-body text-text-secondary">{t('setup.body')}</p>
        <div>
          <Button icon={<FolderPlus />} loading={addRoot.isPending} onClick={() => addRoot.mutate()}>
            {t('add_folder')}
          </Button>
        </div>
        {list.length > 0 ? (
          <ul className="flex flex-col gap-2">
            {list.map((root) => (
              <li
                key={root.id}
                className="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface-2 px-4 py-3"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <HardDrive className="size-4 shrink-0 text-accent" aria-hidden="true" />
                  <div className="min-w-0">
                    <p className="truncate text-label text-text">{root.label}</p>
                    <p className="truncate text-caption text-text-muted">{root.path}</p>
                  </div>
                </div>
                <Button variant="ghost" icon={<Trash2 />} onClick={() => removeRoot.mutate(root.id)}>
                  {t('roots.remove')}
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-body text-text-secondary">{t('setup.skip_hint')}</p>
        )}
      </div>
    </StepFrame>
  );
}
