// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Library: what follows from watching, and three actions: the history of ani-cli,
// and the library as a file, to keep or to take elsewhere (docs/07, Import and export).
import { useMutation } from '@tanstack/react-query';
import i18next from 'i18next';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { ImportSummary } from '../../api/bindings/ImportSummary';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { showToast } from '../../components/ui/toasts';
import { AnicliImportDialog } from './AnicliImportDialog';
import { listed } from './listed';
import { SliderRow, SwitchRow } from './rows';

function Row({ title, body, children }: { title: string; body: string; children: ReactNode }) {
  return (
    <li className="flex flex-wrap items-center gap-4 rounded-md bg-surface-2 p-4 light:border light:border-border">
      <div className="min-w-60 flex-1 wrap-anywhere">
        <h4 className="text-body-lg">{title}</h4>
        <p className="text-text-secondary">{body}</p>
      </div>
      {children}
    </li>
  );
}

function failed(error: unknown) {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}

/** What an import added, in one sentence. */
function added({ added, updated, episodes, history, hidden }: ImportSummary): string {
  const parts = [
    added && i18next.t('settings:library.import.shows', { count: added }),
    updated && i18next.t('settings:library.import.updated', { count: updated }),
    episodes && i18next.t('settings:library.import.episodes', { count: episodes }),
    history && i18next.t('settings:library.import.history', { count: history }),
    hidden && i18next.t('settings:library.import.hidden', { count: hidden }),
  ].filter((part) => part !== 0);
  if (!parts.length) return i18next.t('settings:library.import.nothing');
  return i18next.t('settings:library.import.summary', { parts: listed(parts) });
}

export function LibraryPage() {
  const { t } = useTranslation('settings');
  // On the mutations themselves, so that the word comes also after the page was left.
  const exporting = useMutation({
    mutationFn: () => commands.library_export(),
    onSuccess: (written) => {
      if (!written) return;
      showToast({
        level: 'success',
        title: i18next.t('settings:library.export.done_title'),
        message: i18next.t('settings:library.export.done', { count: written.shows, file: written.file }),
      });
    },
    onError: failed,
  });
  const importing = useMutation({
    mutationFn: () => commands.library_import(),
    onSuccess: (summary) => {
      if (!summary) return;
      showToast({ level: 'success', title: i18next.t('settings:library.import.done_title'), message: added(summary) });
    },
    onError: failed,
  });

  return (
    <>
      <ul className="flex flex-col gap-2">
        <SwitchRow setting="library.auto_add" label={t('library.auto_add.label')} help={t('library.auto_add.help')} />
        <SwitchRow
          setting="library.auto_complete"
          label={t('library.auto_complete.label')}
          help={t('library.auto_complete.help')}
        />
        <SwitchRow
          setting="library.anicli_writeback"
          label={t('library.writeback.label')}
          help={t('library.writeback.help')}
        />
        <SliderRow
          setting="library.continue_days"
          label={t('library.continue_days.label')}
          help={t('library.continue_days.help')}
          min={30}
          max={365}
          step={5}
          format={(count) => t('library.continue_days.days', { count })}
        />
      </ul>
      <h3 className="text-heading">{t('library.actions')}</h3>
      <ul className="flex flex-col gap-2">
        <Row title={t('library.anicli.title')} body={t('library.anicli.body')}>
          <AnicliImportDialog />
        </Row>
        <Row title={t('library.export.title')} body={t('library.export.body')}>
          <Button loading={exporting.isPending} onClick={() => exporting.mutate()}>
            {t('library.export.open')}
          </Button>
        </Row>
        <Row title={t('library.import.title')} body={t('library.import.body')}>
          <Button loading={importing.isPending} onClick={() => importing.mutate()}>
            {t('library.import.open')}
          </Button>
        </Row>
      </ul>
    </>
  );
}
