// SPDX-License-Identifier: GPL-3.0-or-later
// The sound or subtitle tracks of the file, one of them chosen or none.
import { useTranslation } from 'react-i18next';
import type { TrackInfo } from '../../api/bindings/TrackInfo';
import { MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { sendPlayer } from '../../features/player/play';
import { useTrackLabel } from './useTrackLabel';

const OFF = 'none';

export function TrackChoices({ tracks, kind }: { tracks: readonly TrackInfo[]; kind: 'audio' | 'sub' }) {
  const { t } = useTranslation('player');
  const label = useTrackLabel();
  const offered = tracks.filter((track) => track.kind === kind);
  const chosen = offered.find((track) => track.selected);

  return (
    <MenuRadioGroup
      value={chosen ? String(chosen.id) : OFF}
      onValueChange={(value) => {
        const id = value === OFF ? null : Number(value);
        void sendPlayer(kind === 'audio' ? { set_audio_track: id } : { set_subtitle_track: id });
      }}
    >
      <MenuRadioItem value={OFF}>{t('menu.track_off')}</MenuRadioItem>
      {offered.map((track) => (
        <MenuRadioItem key={track.id} value={String(track.id)}>
          {label(track)}
        </MenuRadioItem>
      ))}
    </MenuRadioGroup>
  );
}
