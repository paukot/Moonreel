// SPDX-License-Identifier: GPL-3.0-or-later
// Words that more than one part of the downloads uses. Whoever shows them has the namespace loaded.
import i18next from 'i18next';
import type { QualityPref } from '../../api/bindings/QualityPref';

/** The quality that was asked for, as the settings name it. */
export function qualityName(quality: QualityPref) {
  if (quality === 'best') return i18next.t('settings:playback.quality.best');
  if (quality === 'worst') return i18next.t('settings:playback.quality.worst');
  return i18next.t('settings:playback.quality.height', { height: quality });
}
