// SPDX-License-Identifier: GPL-3.0-or-later
// Where Moonreel goes online, and what can be forgotten. The table is that of docs/13
// (Network endpoints); a test holds its hosts to those the host allows.
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { ClearDialog } from '../history/ClearDialog';
import { SettingRow } from '../../components/SettingRow';

/** Where the user's browser is sent. */
const BROWSER = ['anilist.co', 'github.com', 'myanimelist.net'];

interface Row {
  /** Said where the address is not one that is known here. */
  name?: string;
  hosts?: string[];
  when: string;
  learns: string;
}

export function PrivacyPage() {
  const clearId = useId();
  const { t } = useTranslation('settings');
  const trackers = { when: t('privacy.trackers.when'), learns: t('privacy.trackers.learns') };
  const rows: Row[] = [
    { name: t('privacy.source.host'), when: t('privacy.source.when'), learns: t('privacy.source.learns') },
    { hosts: ['graphql.anilist.co'], when: t('privacy.anilist.when'), learns: t('privacy.anilist.learns') },
    { hosts: ['s4.anilist.co'], when: t('privacy.images.when'), learns: t('privacy.images.learns') },
    { hosts: ['api.aniskip.com'], when: t('privacy.aniskip.when'), learns: t('privacy.aniskip.learns') },
    { hosts: ['myanimelist.net', 'api.myanimelist.net'], ...trackers },
    { hosts: ['kitsu.app'], ...trackers },
    {
      hosts: [
        'github.com',
        'raw.githubusercontent.com',
        'codeload.github.com',
        'objects.githubusercontent.com',
        'release-assets.githubusercontent.com',
      ],
      when: t('privacy.github.when'),
      learns: t('privacy.github.learns'),
    },
    { name: t('privacy.tools.host'), when: t('privacy.tools.when'), learns: t('privacy.tools.learns') },
    { name: t('privacy.mirror.host'), when: t('privacy.mirror.when'), learns: t('privacy.mirror.learns') },
    {
      name: t('privacy.browser.host'),
      hosts: BROWSER,
      when: t('privacy.browser.when'),
      learns: t('privacy.browser.learns'),
    },
  ];
  return (
    <>
      <p className="text-text-secondary">{t('privacy.intro')}</p>
      <div className="overflow-hidden rounded-md bg-surface-2 light:border light:border-border">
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
      <ul>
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
      </ul>
    </>
  );
}
