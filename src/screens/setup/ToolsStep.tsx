// SPDX-License-Identifier: GPL-3.0-or-later
// Step 2: what Moonreel needs, and what there is to do about what is missing.
import { useMutation } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { ListNotice } from '../../features/setup/ListNotice';
import { ToolCards } from '../../features/setup/ToolCards';
import { missingDownloads, rowStanding, toolsOf } from '../../features/setup/tools';
import { useTools } from '../../features/setup/useTools';
import { byteSize } from '../../features/units';
import { StepFrame } from './StepFrame';

export function ToolsStep({ focus, onBack, onNext }: { focus?: string; onBack: () => void; onNext: () => void }) {
  const { t } = useTranslation(['setup', 'common', 'errors']);
  const tools = useTools();
  const { status, hasPlayer } = tools;
  const known = status !== undefined && hasPlayer !== undefined;

  const listed = status?.tools ?? [];
  const missing = missingDownloads(listed);
  const installing = toolsOf(listed, 'downloads').some((tool) => tool.installing);
  const size = missing.reduce((sum, id) => sum + (listed.find((tool) => tool.id === id)?.download?.size ?? 0), 0);
  const canGoOn = known && hasPlayer && rowStanding('shell', toolsOf(listed, 'shell'), hasPlayer) === 'ready';
  const withoutDownloads = canGoOn && toolsOf(listed, 'downloads').some((tool) => tool.place !== 'found');

  const install = useMutation({
    mutationFn: async () => {
      for (const id of missing) await commands.setup_install(id);
    },
  });
  const next = useRef<HTMLButtonElement>(null);
  // "Install missing" goes once nothing is left to install.
  const holding = useFocusAfter(() => next.current);

  if (!known) {
    return (
      <StepFrame title={t('needs.title')} onBack={onBack}>
        {tools.error ? (
          <LoadError error={tools.error} busy={tools.isChecking} onAction={() => void tools.checkAgain()} />
        ) : (
          <Waiting on="computer">
            <Skeleton className="h-28 w-full" />
            <Skeleton className="h-28 w-full" />
          </Waiting>
        )}
      </StepFrame>
    );
  }

  return (
    <StepFrame
      title={t('needs.title')}
      focus={focus}
      onBack={onBack}
      actions={
        <>
          <Button loading={tools.isChecking} onClick={() => void tools.checkAgain()}>
            {t('tools.check_again')}
          </Button>
          <div className="contents" {...holding}>
            {(missing.length > 0 || installing) && (
              <Button variant="primary" loading={installing || install.isPending} onClick={() => install.mutate()}>
                {t('needs.install_missing', { size: byteSize(size) })}
              </Button>
            )}
          </div>
          <Button
            ref={next}
            variant={missing.length > 0 ? 'secondary' : 'primary'}
            disabled={!canGoOn}
            onClick={onNext}
          >
            {t('continue')}
          </Button>
        </>
      }
    >
      <ListNotice status={status} busy={tools.isLoadingList} onRetry={tools.loadList} />
      <ToolCards status={status} hasPlayer={hasPlayer} variant="setup" />
      <div className="flex flex-col gap-1 text-text-secondary">
        {missing.length > 0 && <p>{t('tools.downloads_note')}</p>}
        {!canGoOn && <p>{t('needs.required')}</p>}
        {withoutDownloads && <p>{t('needs.without_downloads')}</p>}
        {/* Before the click that starts it. */}
        <p>{t('needs.next')}</p>
      </div>
      {install.error && (
        <p role="alert" className="flex items-start gap-2">
          <CircleAlert className="text-danger" />
          {errorText(toIpcError(install.error)).body}
        </p>
      )}
    </StepFrame>
  );
}
