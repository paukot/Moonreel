// SPDX-License-Identifier: GPL-3.0-or-later
// Dedicated Updates settings page: current version status, manual check, automatic update schedule,
// and release channel selection.
import { useTranslation } from 'react-i18next';
import { useBootstrap } from '../../app/queries';
import { AppUpdates } from './AppUpdates';

export function UpdatesPage() {
  const { t } = useTranslation('settings');
  const { data } = useBootstrap();
  if (!data) return null;
  const { version, repository, install_kind: kind, app_update: update } = data;
  return (
    <div className="flex flex-col gap-6">
      <p className="text-heading tabular-nums">{t('about.app.version', { version })}</p>
      <AppUpdates update={update} kind={kind} repository={repository} />
    </div>
  );
}
