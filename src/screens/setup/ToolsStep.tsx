// SPDX-License-Identifier: GPL-3.0-or-later
// Step 2: what Moonreel needs, and what there is to do about what is missing.
import { useTranslation } from 'react-i18next';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { Waiting } from '../../components/Waiting';
import { ToolCards } from '../../features/setup/ToolCards';
import { useTools } from '../../features/setup/useTools';
import { FlatpakSwitch } from '../settings/ToolSwitches';
import { StepFrame } from './StepFrame';

export function ToolsStep({ focus, onBack, onNext }: { focus?: string; onBack: () => void; onNext: () => void }) {
  const { t } = useTranslation(['setup', 'common', 'errors']);
  const tools = useTools();
  const { status, hasPlayer } = tools;
  const known = status !== undefined && hasPlayer !== undefined;

  const listed = status?.tools ?? [];
  const canGoOn = known && hasPlayer;
  // Only the frame thumbnails need ffmpeg.
  const withoutThumbnails = canGoOn && listed.some((tool) => tool.id === 'ffmpeg' && tool.place !== 'found');

  if (!known) {
    return (
      <StepFrame title={t('needs.title')} onBack={onBack}>
        {tools.error ? (
          <LoadError error={tools.error} busy={tools.isChecking} onAction={() => void tools.checkAgain()} />
        ) : (
          <Waiting on="computer">
            {/* The one card of the two rows. */}
            <Skeleton className="h-64 w-full rounded-xl" />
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
          <Button variant="primary" disabled={!canGoOn} onClick={onNext}>
            {t('continue')}
          </Button>
        </>
      }
    >
      <ToolCards
        status={status}
        hasPlayer={hasPlayer}
        usesCustom={tools.usesCustom}
        more={(row, listed) => {
          const [first] = listed;
          return first && row === 'player' ? <FlatpakSwitch mpv={first} /> : null;
        }}
      />
      <div className="flex flex-col gap-1 text-text-secondary">
        {!canGoOn && <p>{t('needs.required')}</p>}
        {withoutThumbnails && <p>{t('needs.without_thumbnails')}</p>}
      </div>
    </StepFrame>
  );
}
