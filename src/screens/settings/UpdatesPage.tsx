// SPDX-License-Identifier: GPL-3.0-or-later
// Dedicated Updates settings page: current version status, manual check, automatic update schedule,
// release channel selection, and what changed.
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import changelog from 'virtual:changelog';
import { useBootstrap } from '../../app/queries';
import { WhatsNew } from '../../components/WhatsNew';
import { AppUpdates } from './AppUpdates';

export function UpdatesPage() {
  const { t } = useTranslation('settings');
  const changesId = useId();
  const { data } = useBootstrap();
  if (!data) return null;
  const { version, repository, install_kind: kind, app_update: update } = data;
  return (
    <div className="flex flex-col gap-6">
      <p className="text-heading tabular-nums">{t('about.app.version', { version })}</p>
      <AppUpdates update={update} kind={kind} repository={repository} />
      <section aria-labelledby={changesId} className="flex flex-col gap-2.5">
        <h3 id={changesId} className="px-0.5 text-heading">
          {t('about.whats_new')}
        </h3>
        <div className="rounded-md bg-surface-2 p-5 light:border light:border-border">
          <WhatsNew entries={changelog} />
        </div>
      </section>
    </div>
  );
}
