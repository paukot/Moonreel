// SPDX-License-Identifier: GPL-3.0-or-later
// The other actions of a show page (docs/02, Show page).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleHelp, Clapperboard, Copy, Ellipsis, Eraser, ExternalLink, RefreshCw } from 'lucide-react';
import type { Ref } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { TrailerInfo } from '../../api/bindings/TrailerInfo';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { openPage } from '../../app/openPage';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { showToast } from '../../components/ui/toasts';

const TRAILERS: Partial<Record<string, string>> = {
  youtube: 'https://www.youtube.com/watch?v=',
  dailymotion: 'https://www.dailymotion.com/video/',
};

/** Opens the trailer in the browser. Nothing for a site that Moonreel does not know the pages of. */
export function TrailerButton({ trailer }: { trailer: TrailerInfo | null | undefined }) {
  const { t } = useTranslation('show');
  const site = trailer && TRAILERS[trailer.site.toLowerCase()];
  if (!site) return null;
  return (
    <Button icon={<Clapperboard />} onClick={() => openPage(site + encodeURIComponent(trailer.id))}>
      {t('trailer')}
    </Button>
  );
}

/** Only where the show has tracks, a delay or a speed of its own. It asks as the menu opens. */
function ForgetPlayback({ anilist }: { anilist: AnilistId }) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  // They change while the show plays, and nothing tells of it.
  const query = { queryKey: ['player_show_playback', anilist], queryFn: () => commands.player_show_playback(anilist) };
  const own = useQuery({ ...query, staleTime: 0 }).data;
  if (!own) return null;
  const forget = async () => {
    try {
      await commands.player_forget_playback(anilist);
      client.setQueryData(query.queryKey, null);
      showToast({ level: 'success', message: t('playback_forgotten') });
    } catch (error) {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    }
  };
  return (
    <MenuItem icon={<Eraser />} onClick={() => void forget()}>
      {t('forget_playback')}
    </MenuItem>
  );
}

export function ShowMenu({
  trigger,
  onPicture,
  title,
  anilist,
  mal,
  onRefresh,
  onWrongShow,
}: {
  trigger: Ref<HTMLButtonElement>;
  onPicture: boolean;
  title: string;
  anilist: number | null;
  mal: number | null;
  onRefresh: () => void;
  onWrongShow?: () => void;
}) {
  const { t } = useTranslation('show');
  const copy = () =>
    navigator.clipboard.writeText(title).then(
      () => showToast({ level: 'success', message: t('copied') }),
      () => showToast({ level: 'danger', message: t('copy_failed') }),
    );

  return (
    <Menu
      trigger={
        <IconButton ref={trigger} label={t('more')} icon={<Ellipsis />} variant={onPicture ? 'on-video' : 'ghost'} />
      }
    >
      {anilist !== null && (
        <MenuItem icon={<ExternalLink />} onClick={() => openPage(`https://anilist.co/anime/${anilist}`)}>
          {t('open_anilist')}
        </MenuItem>
      )}
      {mal !== null && (
        <MenuItem icon={<ExternalLink />} onClick={() => openPage(`https://myanimelist.net/anime/${mal}`)}>
          {t('open_mal')}
        </MenuItem>
      )}
      <MenuItem icon={<RefreshCw />} onClick={onRefresh}>
        {t('refresh_show')}
      </MenuItem>
      {onWrongShow && (
        <MenuItem icon={<CircleHelp />} onClick={onWrongShow}>
          {t('wrong_show.menu')}
        </MenuItem>
      )}
      <MenuItem icon={<Copy />} onClick={() => void copy()}>
        {t('copy_title')}
      </MenuItem>
      {anilist !== null && <ForgetPlayback anilist={anilist} />}
    </Menu>
  );
}
