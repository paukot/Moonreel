// SPDX-License-Identifier: GPL-3.0-or-later
// Where Moonreel goes online: the table of docs/13 (Network endpoints), for the Privacy page
// and the notice of the first run.
import { useTranslation } from 'react-i18next';

/** Where the user's browser is sent. */
const BROWSER = ['anilist.co', 'github.com', 'myanimelist.net', 'www.dailymotion.com', 'www.youtube.com'];

interface Row {
  /** Said where the address is not one that is known here. */
  name?: string;
  hosts?: string[];
  when: string;
  learns: string;
}

/** Network endpoints contacted by the local-first Moonreel app. */
export function useContactedRows(): Row[] {
  const { t } = useTranslation('settings');
  return [
    { hosts: ['graphql.anilist.co'], when: t('privacy.anilist.when'), learns: t('privacy.anilist.learns') },
    { hosts: ['s4.anilist.co'], when: t('privacy.images.when'), learns: t('privacy.images.learns') },
    { hosts: ['api.aniskip.com'], when: t('privacy.aniskip.when'), learns: t('privacy.aniskip.learns') },
    {
      hosts: ['myanimelist.net', 'api.myanimelist.net'],
      when: t('privacy.trackers.when'),
      learns: t('privacy.trackers.learns'),
    },
    {
      hosts: ['kitsu.app'],
      when: t('privacy.trackers.when'),
      learns: t('privacy.trackers.learns'),
    },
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
    {
      name: t('privacy.browser.host'),
      hosts: BROWSER,
      when: t('privacy.browser.when'),
      learns: t('privacy.browser.learns'),
    },
  ];
}
