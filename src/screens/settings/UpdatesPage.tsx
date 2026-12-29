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
      <div className="rounded-2xl flex flex-wrap items-center justify-between gap-3 border border-border/70 bg-surface-2 px-5 py-4">
        <div className="flex flex-col gap-0.5">
          <span className="text-caption font-medium text-text-muted">{t('updates.installed_label')}</span>
          <span className="text-heading font-semibold text-text">{t('about.app.version', { version })}</span>
        </div>
        <span className="rounded-full bg-surface-3 px-3 py-1 text-caption font-medium text-text-secondary">
          {t(`about.kind.${kind}`)}
        </span>
      </div>
      <AppUpdates update={update} kind={kind} repository={repository} />
    </div>
  );
}
