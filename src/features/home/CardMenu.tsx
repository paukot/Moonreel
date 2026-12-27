// SPDX-License-Identifier: GPL-3.0-or-later
// The secondary menu of a card on Home (docs/02, Home). It is mounted while the menu is open,
// so the list a show is on is read only then.
import { useQuery } from '@tanstack/react-query';
import { Check, Download, EyeOff, Info, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { MenuGroup, MenuItem, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { showToast } from '../../components/ui/toasts';
import { LIST_STATUSES } from '../show/facts';
import { catalogQuery, showPath } from '../show/show';
import { useShowActions } from '../show/useShowActions';

function hide(show: AnilistId) {
  commands.history_hide_continue(show).catch((error: unknown) => {
    const { title, body } = errorText(toIpcError(error));
    showToast({ level: 'danger', title, message: body });
  });
}

export function CardMenu({
  show,
  episode,
  onPlay,
  onDownload,
  continuing,
}: {
  show: AnilistId;
  /** The episode the card names, if it names one. */
  episode?: EpisodeNumber;
  onPlay?: () => void;
  onDownload?: () => void;
  /** For a card of Continue watching, which can be taken off it. */
  continuing?: boolean;
}) {
  const { t } = useTranslation(['home', 'common']);
  const navigate = useNavigate();
  const wanted = { anilist: show };
  const status = useQuery(catalogQuery(wanted)).data?.library?.status;
  const actions = useShowActions(wanted);

  return (
    <>
      {onPlay && episode && (
        <MenuItem icon={<Play />} onClick={onPlay}>
          {t('menu.play', { episode })}
        </MenuItem>
      )}
      {onDownload && (
        <MenuItem icon={<Download />} onClick={onDownload}>
          {t('menu.download')}
        </MenuItem>
      )}
      <MenuItem icon={<Info />} onClick={() => void navigate(showPath(wanted))}>
        {t('menu.open')}
      </MenuItem>
      {episode && (
        <MenuItem icon={<Check />} onClick={() => actions.mark([episode], true)}>
          {t('menu.mark', { episode })}
        </MenuItem>
      )}
      {continuing && (
        <MenuItem icon={<EyeOff />} onClick={() => hide(show)}>
          {t('menu.remove')}
        </MenuItem>
      )}
      <MenuGroup label={t('menu.watchlist')}>
        <MenuRadioGroup value={status ?? null} onValueChange={(next) => actions.setStatus(next as LibraryStatus)}>
          {(Object.keys(LIST_STATUSES) as LibraryStatus[]).map((one) => (
            <MenuRadioItem key={one} value={one}>
              {t(LIST_STATUSES[one])}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </MenuGroup>
    </>
  );
}
