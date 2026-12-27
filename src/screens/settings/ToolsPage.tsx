// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Tools (docs/02): the rows of the setup, with every tool, where it is and what can
// be done about it.
import { useRef, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { ListNotice } from '../../features/setup/ListNotice';
import { ToolCards } from '../../features/setup/ToolCards';
import { useTools } from '../../features/setup/useTools';
import { FlatpakSwitch, HelperSwitch } from './ToolSwitches';

export function ToolsPage() {
  const { t } = useTranslation('setup');
  const tools = useTools();
  const { status, hasPlayer, error } = tools;
  const check = useRef<HTMLButtonElement>(null);
  // A box with Retry goes once what it asked for is there.
  const holding = useFocusAfter(() => check.current);
  const held = (content: ReactNode) => (
    <div className="flex flex-col gap-4" {...holding}>
      {content}
    </div>
  );

  if (!status || hasPlayer === undefined) {
    return held(
      error ? (
        <LoadError error={error} busy={tools.isChecking} onAction={() => void tools.checkAgain()} />
      ) : (
        <Waiting on="computer">
          {/* The line with "Check again", and the one card of the four rows. */}
          <Skeleton className="h-9 w-32 self-end rounded-full controller:h-12" />
          <Skeleton className="h-112 w-full rounded-lg" />
        </Waiting>
      ),
    );
  }
  return held(
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        {/* Only where there is something to download. */}
        <p className="max-w-prose text-text-secondary">
          {status.tools.some((tool) => tool.download) && t('tools.downloads_note')}
        </p>
        <Button ref={check} loading={tools.isChecking} onClick={() => void tools.checkAgain()}>
          {t('tools.check_again')}
        </Button>
      </div>
      <ListNotice status={status} hasPlayer={hasPlayer} busy={tools.isLoadingList} onRetry={tools.loadList} />
      <ToolCards
        status={status}
        hasPlayer={hasPlayer}
        usesCustom={tools.usesCustom}
        variant="page"
        more={(row, listed) => {
          const [first] = listed;
          if (!first) return null;
          if (row === 'player') return <FlatpakSwitch mpv={first} />;
          return row === 'protection' && <HelperSwitch tool={first} />;
        }}
      />
    </>,
  );
}
