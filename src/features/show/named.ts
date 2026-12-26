// SPDX-License-Identifier: GPL-3.0-or-later
import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { useSettings } from '../../app/queries';
import { showTitle } from './facts';

/**
 * What a show is called in a list: the title in the chosen language, else what the source
 * calls it.
 */
export function useNaming() {
  const { t } = useTranslation('show');
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  return useCallback(
    (info: ShowInfo | null, stored: string) => (info && showTitle(info, language)) || stored || t('untitled'),
    [language, t],
  );
}
