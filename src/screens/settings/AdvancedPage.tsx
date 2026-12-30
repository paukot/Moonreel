// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQuery } from '@tanstack/react-query';
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { settingsQuery } from '../../app/queries';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { Button } from '../../components/ui/Button';
import { showToast } from '../../components/ui/toasts';
import { ExportDiagnosticsDialog } from '../../features/diagnostics/ExportDiagnosticsDialog';
import { LOOK_AGAIN_MS } from '../../features/time';
import { ClearImages, ClearMetadata, DeleteAllData, ResetSettings } from './AdvancedActions';
import { LogDialog } from './LogDialog';
import { LEVEL_NAMES, LEVELS } from './logLevels';
import { NumberRow, SelectRow, TextRow } from './rows';

export function AdvancedPage() {
  const { t } = useTranslation(['settings', 'common', 'errors']);
  // The host sets `debug` back after a day, and says nothing when it does (docs/09).
  useQuery({
    ...settingsQuery,
    refetchOnMount: 'always',
    refetchInterval: (query) => (query.state.data?.['advanced.log_level'] === 'debug' ? LOOK_AGAIN_MS : false),
  });
  // A field is drawn anew after all settings were reset, without what was typed or refused.
  const [resets, setResets] = useState(0);
  const openFolder = useMutation({
    mutationFn: () => commands.app_open_logs_folder(),
    onError: (error) => {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    },
  });

  return (
    <>
      <SettingGroup title={t('advanced.network')}>
        <TextRow
          key={`proxy ${resets}`}
          setting="network.proxy"
          label={t('advanced.proxy.label')}
          help={t('advanced.proxy.help')}
          refusal={t('advanced.proxy.refusal')}
        />
        <NumberRow
          key={`images ${resets}`}
          setting="storage.image_cache_mb"
          label={t('advanced.image_cache.label')}
          help={t('advanced.image_cache.help')}
          max={5000}
          refusal={t('advanced.image_cache.refusal')}
        />
      </SettingGroup>
      <SettingGroup title={t('advanced.logs')}>
        <SelectRow
          setting="advanced.log_level"
          label={t('advanced.log_level.label')}
          help={t('advanced.log_level.help')}
          options={LEVELS.map((value) => ({ value, label: t(LEVEL_NAMES[value]) }))}
        />
        <ActionRow label={t('advanced.log.label')} help={t('advanced.log.help')}>
          {(named) => <LogDialog trigger={<Button {...named}>{t('advanced.log.open')}</Button>} />}
        </ActionRow>
        <ActionRow label={t('advanced.folder.label')} help={t('advanced.folder.help')}>
          {(named) => (
            <Button {...named} loading={openFolder.isPending} onClick={() => openFolder.mutate()}>
              {t('advanced.folder.open')}
            </Button>
          )}
        </ActionRow>
        <ActionRow label={t('advanced.diagnostics.label')} help={t('advanced.diagnostics.help')}>
          {(named) => <ExportDiagnosticsDialog trigger={<Button {...named}>{t('common:diagnostics.open')}</Button>} />}
        </ActionRow>
      </SettingGroup>
      {/* What takes something away stands last. */}
      <SettingGroup title={t('advanced.remove')} tone="danger">
        <ActionRow label={t('advanced.clear_images.label')} help={t('advanced.clear_images.help')}>
          {(named) => <ClearImages trigger={<Button {...named}>{t('advanced.clear_images.open')}</Button>} />}
        </ActionRow>
        <ActionRow label={t('advanced.clear_metadata.label')} help={t('advanced.clear_metadata.help')}>
          {(named) => <ClearMetadata trigger={<Button {...named}>{t('advanced.clear_metadata.open')}</Button>} />}
        </ActionRow>
        <ActionRow label={t('advanced.reset_all.label')} help={t('advanced.reset_all.help')}>
          {(named) => (
            <ResetSettings
              trigger={<Button {...named}>{t('advanced.reset_all.open')}</Button>}
              onDone={() => setResets((count) => count + 1)}
            />
          )}
        </ActionRow>
        <ActionRow label={t('advanced.delete_all.label')} help={t('advanced.delete_all.help')}>
          {(named) => <DeleteAllData trigger={<Button {...named}>{t('advanced.delete_all.open')}</Button>} />}
        </ActionRow>
      </SettingGroup>
    </>
  );
}

/** What names a button that stands in a row. */
interface Named {
  id: string;
  'aria-labelledby': string;
  'aria-describedby': string | undefined;
}

/** A row whose control is a button, named by what it does and what it does it to. */
function ActionRow({ label, help, children }: { label: string; help: string; children: (named: Named) => ReactNode }) {
  const id = useId();
  return (
    <SettingRow label={label} help={help}>
      {(tied) =>
        children({
          id,
          'aria-labelledby': `${id} ${tied['aria-labelledby']}`,
          'aria-describedby': tied['aria-describedby'],
        })
      }
    </SettingRow>
  );
}
