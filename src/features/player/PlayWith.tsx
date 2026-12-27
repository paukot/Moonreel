// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import type { Backend } from '../../api/bindings/Backend';
import { useBackends, useSettings } from '../../app/queries';
import { MenuGroup, MenuItem } from '../../components/ui/Menu';
import { playerName } from './names';

/**
 * The players that can play here, in a menu, to pick one for this play only. Nothing where the
 * only one of them is the one a play would use anyway.
 */
export function PlayWith({ onPick }: { onPick: (backend: Backend) => void }) {
  const { t } = useTranslation('player');
  const custom = useSettings().data?.['players.custom_name'];
  const available = useBackends().data?.filter((one) => one.available) ?? [];
  if (available.length < 2 && available.every((one) => one.used)) return null;
  return (
    <MenuGroup label={t('play_with')}>
      {available.map(({ backend }) => (
        <MenuItem key={backend} onClick={() => onPick(backend)}>
          {playerName(backend, custom)}
        </MenuItem>
      ))}
    </MenuGroup>
  );
}
