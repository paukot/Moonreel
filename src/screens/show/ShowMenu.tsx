// SPDX-License-Identifier: GPL-3.0-or-later
// The other actions of a show page (docs/02, Show page).
import { CircleHelp, Clapperboard, Copy, Ellipsis, ExternalLink, RefreshCw } from 'lucide-react';
import type { Ref } from 'react';
import { useTranslation } from 'react-i18next';
import type { TrailerInfo } from '../../api/bindings/TrailerInfo';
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

export function ShowMenu({
  trigger,
  onPicture,
  title,
  anilist,
  onRefresh,
  onWrongShow,
}: {
  trigger: Ref<HTMLButtonElement>;
  onPicture: boolean;
  title: string;
  anilist: number | null;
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
    </Menu>
  );
}
