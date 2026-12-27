// SPDX-License-Identifier: GPL-3.0-or-later
// Step 4: the history of ani-cli, where an import would add something. Nothing is written
// before its button (docs/07, ani-cli history).
import { useMutation, useQuery } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { useHeldError } from '../../components/useHeldError';
import { Details } from '../settings/AnicliImportDialog';
import { historyPreviewQuery } from './queries';
import { StepFrame } from './StepFrame';

export function LibraryStep({
  onBack,
  onFinish,
  isFinishing,
}: {
  onBack: () => void;
  onFinish: () => void;
  isFinishing: boolean;
}) {
  const { t } = useTranslation(['setup', 'settings', 'common', 'errors']);
  const preview = useQuery(historyPreviewQuery);
  const error = useHeldError(preview);
  const run = useMutation({ mutationFn: () => commands.history_import_anicli(false) });
  const finish = useRef<HTMLButtonElement>(null);
  const done = run.data;
  useEffect(() => {
    if (done) finish.current?.focus();
  }, [done]);
  const read = preview.data;
  const shows = read ? read.added + read.updated : 0;

  return (
    <StepFrame
      title={t('library.title')}
      // Nothing is taken back once it is imported.
      onBack={done ? undefined : onBack}
      backDisabled={run.isPending}
      actions={
        done || error || shows === 0 ? (
          <Button ref={finish} variant="primary" loading={isFinishing} onClick={onFinish}>
            {t('finish')}
          </Button>
        ) : (
          <>
            <Button disabled={run.isPending} loading={isFinishing} onClick={onFinish}>
              {t('library.skip')}
            </Button>
            <Button variant="primary" loading={run.isPending} onClick={() => run.mutate()}>
              {t('library.import', { count: shows })}
            </Button>
          </>
        )
      }
    >
      {error ? (
        <LoadError error={error} busy={preview.isFetching} onAction={() => void preview.refetch()} />
      ) : (
        read &&
        !done &&
        (shows > 0 ? (
          <div>
            <p className="text-body-lg wrap-anywhere">{t('library.offer', { count: shows, file: read.file })}</p>
            <Details preview={read} />
          </div>
        ) : (
          <p>{t('library.nothing')}</p>
        ))
      )}
      <p role="status">{done && t('library.done', { count: done.added + done.updated })}</p>
      {run.error && (
        <p role="alert" className="flex items-start gap-2">
          <CircleAlert className="text-danger" />
          {errorText(toIpcError(run.error)).body}
        </p>
      )}
    </StepFrame>
  );
}
