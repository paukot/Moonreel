// SPDX-License-Identifier: GPL-3.0-or-later
// What clears or deletes on the Advanced page (docs/07, Reset and uninstall).
import type { ComponentProps, ReactElement } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { usePageSettings, WRITES } from './useSetting';

/** After the writes that are still on their way. */
function Confirmed(props: Omit<ComponentProps<typeof ConfirmDialog>, 'scope'>) {
  return <ConfirmDialog scope={WRITES} {...props} />;
}

export function ClearImages({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.clear_images.title')}
      confirm={t('advanced.clear_images.confirm')}
      run={() => commands.app_reset('image_cache')}
      done={t('advanced.clear_images.done')}
    >
      <p>{t('advanced.clear_images.body')}</p>
    </Confirmed>
  );
}

export function ClearMetadata({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.clear_metadata.title')}
      confirm={t('advanced.clear_metadata.confirm')}
      run={() => commands.app_reset('metadata_cache')}
      done={t('advanced.clear_metadata.done')}
    >
      <p>{t('advanced.clear_metadata.body')}</p>
    </Confirmed>
  );
}

export function ResetSettings({ trigger, onDone }: { trigger: ReactElement; onDone: () => void }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.reset_all.title')}
      confirm={t('advanced.reset_all.confirm')}
      run={() => commands.settings_reset()}
      done={t('advanced.reset_all.done')}
      onDone={onDone}
      danger
    >
      <p>{t('advanced.reset_all.body')}</p>
    </Confirmed>
  );
}

export function DeleteAllData({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  const folder = usePageSettings()['downloads.folder'];
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.delete_all.title')}
      confirm={t('advanced.delete_all.confirm')}
      run={() => commands.app_reset('everything')}
      danger
    >
      <div className="flex flex-col gap-3">
        <p>{t('advanced.delete_all.goes')}</p>
        <p>{t('advanced.delete_all.downloads', { folder })}</p>
        <p>{t('advanced.delete_all.stays')}</p>
      </div>
    </Confirmed>
  );
}
