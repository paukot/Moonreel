// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import type { AppUpdate } from '../../api/bindings/AppUpdate';
import { errorText } from '../../app/errorText';

/** The sentence that the banner and the About page say of a newer Moonreel. */
export function useUpdateText({ state, offer }: AppUpdate): string {
  const { t } = useTranslation(['notices', 'errors']);
  const version = offer?.version ?? '';
  switch (state.kind) {
    case 'downloading':
      return t('app_update.downloading', { version });
    case 'installing':
    case 'restarting':
      return t('app_update.restarting', { version });
    case 'installed':
      return t('app_update.installed', { version });
    case 'failed':
      return t('app_update.failed', { version, reason: errorText(state.error).body });
    default:
      return t('app_update.available', { version });
  }
}
