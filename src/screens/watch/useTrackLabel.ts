// SPDX-License-Identifier: GPL-3.0-or-later
import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import type { TrackInfo } from '../../api/bindings/TrackInfo';

/** What a track is called, by all the file says of it. */
export function useTrackLabel() {
  const { t } = useTranslation('player');
  return useCallback(
    ({ id, title, lang, codec }: TrackInfo) =>
      [title, lang?.toUpperCase(), codec?.toUpperCase()].filter(Boolean).join(', ') || t('menu.track_unnamed', { id }),
    [t],
  );
}
