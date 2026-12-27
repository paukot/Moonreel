// SPDX-License-Identifier: GPL-3.0-or-later
// Step 2: what Moonreel needs, and what there is to do about what is missing.
import { useMutation, useQuery } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { Waiting } from '../../components/Waiting';
import { ListNotice } from '../../features/setup/ListNotice';
import { ToolCards } from '../../features/setup/ToolCards';
import { missingDownloads, rowStanding, toolsOf } from '../../features/setup/tools';
import { useHelperOff } from '../../features/setup/useHelperOff';
import { useTools } from '../../features/setup/useTools';
import { byteSize } from '../../features/units';
import { FlatpakSwitch, HelperSwitch } from '../settings/ToolSwitches';
import { passed, setupTestQuery } from './queries';
import { StepFrame } from './StepFrame';

export function ToolsStep({ focus, onBack, onNext }: { focus?: string; onBack: () => void; onNext: () => void }) {
  const { t } = useTranslation(['setup', 'common', 'errors']);
  const tools = useTools();
  const { status, hasPlayer } = tools;
  // Continue asks nothing where a check has passed, or runs still.
  const test = useQuery({ ...setupTestQuery, enabled: false });
  const willCheck = !test.isFetching && !passed(test.data);
  // The way to the switch for someone who turned it off before there was a setup. It stays once
  // turned on again, so that it can be turned back.
  const [hasSwitch] = useState(useHelperOff());
  const known = status !== undefined && hasPlayer !== undefined;

  const listed = status?.tools ?? [];
  const missing = missingDownloads(listed);
  const installing = toolsOf(listed, 'downloads').some((tool) => tool.installing);
  // "Install missing" stays while its installations run, and is named by all of them.
  const offersInstall = missing.length > 0 || installing;
  const size = toolsOf(listed, 'downloads')
    .filter((tool) => tool.installing || missing.some((id) => id === tool.id))
    .reduce((sum, tool) => sum + (tool.download?.size ?? 0), 0);
  const canGoOn = known && hasPlayer && rowStanding('shell', toolsOf(listed, 'shell'), hasPlayer) === 'ready';
  // ffmpeg is what nothing is downloaded without. yt-dlp is only the better way (docs/06).
  const withoutDownloads = canGoOn && listed.some((tool) => tool.id === 'ffmpeg' && tool.place !== 'found');

  const install = useMutation({
    mutationFn: async () => {
      for (const id of missing) await commands.setup_install(id);
    },
  });
  if (!known) {
    return (
      <StepFrame title={t('needs.title')} onBack={onBack}>
        {tools.error ? (
          <LoadError error={tools.error} busy={tools.isChecking} onAction={() => void tools.checkAgain()} />
        ) : (
          <Waiting on="computer">
            <Skeleton className="h-28 w-full rounded-lg" />
            <Skeleton className="h-28 w-full rounded-lg" />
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
          {offersInstall && (
            <Button variant="primary" loading={installing || install.isPending} onClick={() => install.mutate()}>
              {t('needs.install_missing', { size: byteSize(size) })}
            </Button>
          )}
          <Button variant={offersInstall ? 'secondary' : 'primary'} disabled={!canGoOn} onClick={onNext}>
            {t('continue')}
          </Button>
        </>
      }
    >
      <ListNotice status={status} hasPlayer={hasPlayer} busy={tools.isLoadingList} onRetry={tools.loadList} />
      <ToolCards
        status={status}
        hasPlayer={hasPlayer}
        usesCustom={tools.usesCustom}
        variant="setup"
        more={(row, listed) => {
          const [first] = listed;
          if (!first) return null;
          if (row === 'player') return <FlatpakSwitch mpv={first} />;
          return hasSwitch && row === 'protection' && <HelperSwitch tool={first} />;
        }}
      />
      <div className="flex flex-col gap-1 text-text-secondary">
        {missing.length > 0 && <p>{t('tools.downloads_note')}</p>}
        {!canGoOn && <p>{t('needs.required')}</p>}
        {withoutDownloads && <p>{t('needs.without_downloads')}</p>}
        {/* Before the click that starts it. */}
        {willCheck && <p>{t('needs.next')}</p>}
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
