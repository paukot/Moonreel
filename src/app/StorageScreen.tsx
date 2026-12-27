// SPDX-License-Identifier: GPL-3.0-or-later
// What is shown in place of the app when its database cannot be used at all (docs/10, Crashes).
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../api/commands';
import type { Bootstrap } from '../api/bindings/Bootstrap';
import type { CommandError } from '../api/bindings/CommandError';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { ScreenHeading } from '../components/ScreenHeading';
import { Button } from '../components/ui/Button';
import { ExportDiagnosticsDialog } from '../features/diagnostics/ExportDiagnosticsDialog';
import { errorText } from './errorText';

const WHOLE_SCREEN = ['storage.corrupt', 'storage.migration_failed'];

/** The failure that leaves nothing of the app to show. Any other is told in a banner. */
export function storageFailure(data: Bootstrap | undefined): CommandError | undefined {
  const error = data?.storage_error;
  return error && WHOLE_SCREEN.includes(error.code) ? error : undefined;
}

export function StorageScreen({ error, backupDate }: { error: CommandError; backupDate: number | undefined }) {
  const { t, i18n } = useTranslation(['common', 'errors']);
  const screen = useRef<HTMLElement>(null);
  useEffect(() => {
    screen.current?.querySelector('h1')?.focus();
  }, []);
  const { title, body } = errorText(error);
  const damaged = error.code === 'storage.corrupt';
  const date =
    backupDate === undefined
      ? undefined
      : new Intl.DateTimeFormat(i18n.language, { dateStyle: 'long', timeStyle: 'short' }).format(backupDate * 1000);
  const keptCopy = error.params?.['backup'];

  return (
    <main ref={screen} className="relative h-dvh overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-2xl flex-col justify-center gap-4 p-6">
        <ScreenHeading>{title}</ScreenHeading>
        <p>{body}</p>
        {keptCopy !== undefined && (
          <p className="wrap-anywhere text-text-muted">{t('storage.copy_kept', { name: keptCopy })}</p>
        )}
        {date !== undefined && <p className="text-text-muted">{t('storage.backup_from', { date })}</p>}
        <div className="flex flex-wrap gap-2">
          {date !== undefined && (
            <ConfirmDialog
              trigger={<Button variant="primary">{t('storage.restore')}</Button>}
              title={t('storage.restore_title')}
              confirm={t('storage.restore')}
              run={() => commands.app_restore_backup()}
            >
              <p>{t('storage.restore_body', { date })}</p>
            </ConfirmDialog>
          )}
          {damaged && (
            <ConfirmDialog
              trigger={<Button>{t('storage.fresh')}</Button>}
              title={t('storage.fresh_title')}
              confirm={t('storage.fresh')}
              run={() => commands.app_start_fresh()}
              danger
            >
              <p>{t('storage.fresh_body')}</p>
            </ConfirmDialog>
          )}
          <ExportDiagnosticsDialog trigger={<Button>{t('diagnostics.open')}</Button>} />
          <Button variant="ghost" onClick={() => void commands.app_quit()}>
            {t('storage.quit')}
          </Button>
        </div>
      </div>
    </main>
  );
}
