// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Library: local anime folders, startup scanning, progress automation,
// airing notifications, and library backup (docs/09-settings.md).
import { useMutation, useQuery } from '@tanstack/react-query';
import i18next from 'i18next';
import { FolderPlus, RefreshCw, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { ImportSummary } from '../../api/bindings/ImportSummary';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { SettingGroup } from '../../components/SettingGroup';
import { Button } from '../../components/ui/Button';
import { Switch } from '../../components/ui/Switch';
import { showToast } from '../../components/ui/toasts';
import {
  localRootsQuery,
  useAddLibraryRoot,
  useRemoveLibraryRoot,
  useScanLocalLibrary,
  useSetLibraryRootEnabled,
} from '../../features/local/queries';
import { listed } from './listed';
import { SliderRow, SwitchRow } from './rows';

function Row({ title, body, children }: { title: string; body: string; children: ReactNode }) {
  return (
    <li className="flex flex-wrap items-center gap-4 px-5 py-3.5">
      <div className="min-w-60 flex-1 wrap-anywhere">
        <h4 className="text-body font-medium text-text">{title}</h4>
        <p className="text-caption text-text-secondary">{body}</p>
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
  const { t } = useTranslation(['settings', 'local']);
  const roots = useQuery(localRootsQuery);
  const addRoot = useAddLibraryRoot();
  const removeRoot = useRemoveLibraryRoot();
  const setEnabled = useSetLibraryRootEnabled();
  const scan = useScanLocalLibrary();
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
      <SettingGroup title={t('local:roots.title')}>
        <Row title={t('local:add_folder')} body={t('local:roots.description')}>
          <div className="flex flex-wrap items-center gap-2">
            <Button icon={<FolderPlus />} loading={addRoot.isPending} onClick={() => addRoot.mutate()}>
              {t('local:add_folder')}
            </Button>
            {(roots.data?.length ?? 0) > 0 && (
              <Button
                variant="primary"
                icon={<RefreshCw />}
                loading={scan.isPending}
                onClick={() =>
                  scan.mutate(undefined, {
                    onSuccess: (summary) =>
                      showToast({
                        level: 'success',
                        message: t('local:scan_done', {
                          files: summary.files_found,
                          groups: summary.groups_total,
                          matched: summary.groups_matched,
                        }),
                      }),
                  })
                }
              >
                {scan.isPending ? t('local:scanning') : t('local:scan')}
              </Button>
            )}
          </div>
        </Row>
        {(roots.data ?? []).map((root) => (
          <Row key={root.id} title={root.label} body={root.path}>
            <div className="flex items-center gap-3">
              <Switch
                aria-label={t('library.root_toggle', { name: root.label })}
                checked={root.enabled}
                onChange={(enabled) => setEnabled.mutate({ rootId: root.id, enabled })}
              />
              <Button variant="ghost" icon={<Trash2 />} onClick={() => removeRoot.mutate(root.id)}>
                {t('local:roots.remove')}
              </Button>
            </div>
          </Row>
        ))}
      </SettingGroup>

      <SettingGroup title={t('library.progress')}>
        <SwitchRow
          setting="library.auto_scan_on_startup"
          label={t('library.auto_scan.label')}
          help={t('library.auto_scan.help')}
        />
        <SwitchRow
          setting="library.watch_folders"
          label={t('library.watch_folders.label')}
          help={t('library.watch_folders.help')}
        />
        <SwitchRow setting="library.auto_add" label={t('library.auto_add.label')} help={t('library.auto_add.help')} />
        <SwitchRow
          setting="library.auto_complete"
          label={t('library.auto_complete.label')}
          help={t('library.auto_complete.help')}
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
        <SwitchRow
          setting="notifications.new_episodes"
          label={t('library.new_episodes.label')}
          help={t('library.new_episodes.help')}
        />
      </SettingGroup>

      <SettingGroup title={t('library.actions')}>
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
      </SettingGroup>
    </>
  );
}
