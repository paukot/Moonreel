// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Tools (docs/02): the rows of the setup, with every tool, where it is and what can
// be done about it.
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import type { ToolStatus } from '../../api/bindings/ToolStatus';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { Switch } from '../../components/ui/Switch';
import { Waiting } from '../../components/Waiting';
import { ListNotice } from '../../features/setup/ListNotice';
import { ToolCards } from '../../features/setup/ToolCards';
import { useTools } from '../../features/setup/useTools';
import { useSetting } from './useSetting';

export function ToolsPage() {
  const { t } = useTranslation('setup');
  const tools = useTools();
  const { status, hasPlayer, error } = tools;

  if (!status || hasPlayer === undefined) {
    return error ? (
      <LoadError error={error} busy={tools.isChecking} onAction={() => void tools.checkAgain()} />
    ) : (
      <Waiting on="computer">
        <Skeleton className="h-32 w-full" />
        <Skeleton className="h-32 w-full" />
      </Waiting>
    );
  }
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="max-w-prose text-text-secondary">{t('tools.downloads_note')}</p>
        <Button loading={tools.isChecking} onClick={() => void tools.checkAgain()}>
          {t('tools.check_again')}
        </Button>
      </div>
      <ListNotice status={status} busy={tools.isLoadingList} onRetry={tools.loadList} />
      <ToolCards
        status={status}
        hasPlayer={hasPlayer}
        variant="page"
        more={(row, listed) => row === 'protection' && listed[0] && <UseSwitch tool={listed[0]} />}
      />
    </>
  );
}

/** "Site protection help" (docs/09). Only where there is something to switch. */
function UseSwitch({ tool }: { tool: ToolStatus }) {
  const { t } = useTranslation('setup');
  const { value, write, error } = useSetting('engine.use_curl_impersonate');
  const id = useId();
  const hasCopy = tool.place !== 'missing' || tool.managed !== null || tool.user_path !== null;
  if (!hasCopy && value === 'auto') return null;
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <p id={`${id}-label`} className="text-label">
          {t('tools.use.label')}
        </p>
        <p id={`${id}-help`} className="text-caption text-text-secondary">
          {t('tools.use.help')}
        </p>
        {error && (
          <p role="alert" className="text-caption">
            {error}
          </p>
        )}
      </div>
      <Switch
        aria-labelledby={`${id}-label`}
        aria-describedby={`${id}-help`}
        checked={value === 'auto'}
        onChange={(on) => write(on ? 'auto' : 'off')}
      />
    </div>
  );
}
