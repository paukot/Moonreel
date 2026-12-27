// SPDX-License-Identifier: GPL-3.0-or-later
// Where Moonreel goes online, and what can be forgotten. The table is that of docs/13
// (Network endpoints); a test holds its hosts to those the host allows.
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { ClearDialog } from '../history/ClearDialog';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { useContactedRows } from './contacted';

export function PrivacyPage() {
  const clearId = useId();
  const { t } = useTranslation('settings');
  const rows = useContactedRows();
  return (
    <>
      <div className="flex flex-col gap-4">
        <p className="text-text-secondary">{t('privacy.intro')}</p>
        <div className="overflow-hidden rounded-lg bg-surface-2 light:border light:border-border">
          <table className="w-full table-fixed text-start wrap-anywhere">
            <caption className="sr-only">{t('privacy.table')}</caption>
            <thead>
              <tr className="text-label text-text-secondary">
                <th scope="col" className="w-2/5 p-3 text-start">
                  {t('privacy.columns.host')}
                </th>
                <th scope="col" className="p-3 text-start">
                  {t('privacy.columns.when')}
                </th>
                <th scope="col" className="p-3 text-start">
                  {t('privacy.columns.learns')}
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.name ?? row.hosts?.[0]} className="border-t border-border align-top">
                  <th scope="row" className="p-3 text-start text-label">
                    {row.name}
                    {row.hosts?.map((host) => (
                      <span key={host} className="block">
                        {host}
                      </span>
                    ))}
                  </th>
                  <td className="p-3">{row.when}</td>
                  <td className="p-3 text-text-secondary">{row.learns}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      <SettingGroup>
        <SettingRow label={t('privacy.clear.label')} help={t('privacy.clear.help')}>
          {(tied) => (
            <ClearDialog
              trigger={{
                // Named by what it does and what it does it to. Not by the row's label, a click
                // on which would open the dialog.
                id: clearId,
                'aria-labelledby': `${clearId} ${tied['aria-labelledby']}`,
                'aria-describedby': tied['aria-describedby'],
              }}
            />
          )}
        </SettingRow>
      </SettingGroup>
    </>
  );
}
