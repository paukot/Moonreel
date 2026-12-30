// SPDX-License-Identifier: GPL-3.0-or-later
// Bottom overlay control bar for WatchScreen with high-contrast dark wash, responsive timeline tooltip,
// and direct audio/subtitle track pickers.
import {
  AudioLines,
  Captions,
  FilePlus2,
  Maximize,
  Minimize2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { TrackInfo } from '../../api/bindings/TrackInfo';
import { commands } from '../../api/commands';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import {
  Menu,
  MenuCheckboxItem,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from '../../components/ui/Menu';
import { sendPlayer } from '../../features/player/play';
import { clockTime } from '../../features/time';
import { SleepMenu } from './SleepMenu';
import { WatchTimeline } from './WatchTimeline';

const SPEEDS = [0.75, 1, 1.25, 1.5, 2] as const;

function trackLabel(track: TrackInfo, fallback: string): string {
  const parts = [track.title, track.lang?.toUpperCase(), track.codec?.toUpperCase()].filter(Boolean);
  return parts.length > 0 ? parts.join(' · ') : fallback;
}

export function WatchControls({
  snapshot,
  paused,
  showChrome,
  onMiniPlayer,
  onToggleFullscreen,
}: {
  snapshot: PlayerSnapshot;
  paused: boolean;
  showChrome: boolean;
  onMiniPlayer: () => void;
  onToggleFullscreen: () => void;
}) {
  const { t } = useTranslation('player');
  const duration = snapshot.duration ?? 0;
  const position = Math.min(snapshot.position, duration || snapshot.position);
  const audioTracks = snapshot.tracks.filter((tr) => tr.kind === 'audio');
  const subtitleTracks = snapshot.tracks.filter((tr) => tr.kind === 'sub');
  const activeAudio = audioTracks.find((tr) => tr.selected);
  const activeSub = subtitleTracks.find((tr) => tr.selected);
  const activeChapter =
    snapshot.chapters.length > 0 ? [...snapshot.chapters].reverse().find((ch) => ch.time <= position + 0.5) : undefined;

  return (
    <footer
      className={`bg-linear-to-t from-video/95 via-video/75 to-transparent px-4 pt-10 pb-3.5 text-on-video transition-opacity duration-(--duration-base) ${
        showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
      }`}
    >
      <div className="flex flex-col gap-2 rounded-xl border border-on-video/10 bg-wash px-3.5 py-2.5 shadow-raised">
        <WatchTimeline
          position={position}
          duration={duration}
          disabled={!snapshot.capabilities.seek || duration <= 0}
          segments={snapshot.segments}
          chapters={snapshot.chapters}
          onSeek={(seconds) => void sendPlayer({ seek_to: seconds })}
        />

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-1.5">
            <IconButton
              variant="on-video"
              label={t('bar.previous')}
              icon={<SkipBack />}
              disabled={!snapshot.has_previous}
              onClick={() => void sendPlayer('previous')}
            />
            <IconButton
              variant="on-video"
              label={paused ? t('bar.play') : t('bar.pause')}
              icon={paused ? <Play /> : <Pause />}
              onClick={() => void sendPlayer('toggle_pause')}
            />
            <IconButton
              variant="on-video"
              label={t('bar.next')}
              icon={<SkipForward />}
              disabled={!snapshot.has_next}
              onClick={() => void sendPlayer('next')}
            />
            <span className="ms-2 text-caption text-on-video tabular-nums">
              {clockTime(position)} {duration > 0 ? t('bar.duration', { duration: clockTime(duration) }) : ''}
            </span>
            {activeChapter?.title && (
              <span className="ms-2 hidden max-w-48 truncate text-caption text-on-video/80 sm:inline">
                {activeChapter.title}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            <IconButton
              variant="on-video"
              label={snapshot.muted ? t('more.unmute') : t('more.mute')}
              icon={snapshot.muted ? <VolumeX /> : <Volume2 />}
              onClick={() => void sendPlayer({ set_muted: !snapshot.muted })}
            />
            <input
              type="range"
              aria-label={t('more.volume')}
              min={0}
              max={100}
              value={snapshot.muted ? 0 : snapshot.volume}
              onChange={(e) => {
                const next = Number(e.target.value);
                if (snapshot.muted && next > 0) {
                  void sendPlayer({ set_muted: false });
                }
                void sendPlayer({ set_volume: next });
              }}
              className="h-1.5 w-20 cursor-pointer accent-accent"
            />

            {audioTracks.length > 1 && (
              <Menu trigger={<IconButton variant="on-video" label={t('overlay.audio_tracks')} icon={<AudioLines />} />}>
                <MenuRadioGroup
                  value={activeAudio ? String(activeAudio.id) : 'none'}
                  onValueChange={(value) =>
                    void sendPlayer({ set_audio_track: value === 'none' ? null : Number(value) })
                  }
                >
                  <MenuRadioItem value="none">{t('menu.track_off')}</MenuRadioItem>
                  {audioTracks.map((track) => (
                    <MenuRadioItem key={track.id} value={String(track.id)}>
                      {trackLabel(track, t('menu.track_unnamed', { id: track.id }))}
                    </MenuRadioItem>
                  ))}
                </MenuRadioGroup>
              </Menu>
            )}

            <Menu
              trigger={
                <IconButton
                  variant="on-video"
                  label={subtitleTracks.length > 0 ? t('overlay.subtitle_tracks') : t('more.subtitles')}
                  icon={<Captions />}
                  disabled={!snapshot.capabilities.subtitles}
                />
              }
            >
              <MenuCheckboxItem
                checked={snapshot.subtitles_visible}
                onCheckedChange={(checked) => void sendPlayer({ set_subtitles_visible: checked })}
              >
                {t('menu.show_subtitles')}
              </MenuCheckboxItem>
              {subtitleTracks.length > 0 && (
                <>
                  <MenuSeparator />
                  <MenuRadioGroup
                    value={activeSub ? String(activeSub.id) : 'none'}
                    onValueChange={(value) =>
                      void sendPlayer({ set_subtitle_track: value === 'none' ? null : Number(value) })
                    }
                  >
                    <MenuRadioItem value="none">{t('menu.track_off')}</MenuRadioItem>
                    {subtitleTracks.map((track) => (
                      <MenuRadioItem key={track.id} value={String(track.id)}>
                        {trackLabel(track, t('menu.track_unnamed', { id: track.id }))}
                      </MenuRadioItem>
                    ))}
                  </MenuRadioGroup>
                </>
              )}
              <MenuSeparator />
              <MenuItem icon={<FilePlus2 />} onClick={() => void commands.player_pick_subtitle()}>
                {t('menu.load_subtitle')}
              </MenuItem>
            </Menu>

            <Menu
              trigger={
                <Button variant="ghost" className="text-on-video hover:bg-on-video/15">
                  {t('more.times', { speed: snapshot.speed })}
                </Button>
              }
            >
              {SPEEDS.map((speed) => (
                <MenuItem key={speed} onClick={() => void sendPlayer({ set_speed: speed })}>
                  {t('more.times', { speed })}
                </MenuItem>
              ))}
            </Menu>
            <SleepMenu sleep={snapshot.sleep} />
            {snapshot.capabilities.mini_player && (
              <IconButton
                variant="on-video"
                label={t('overlay.mini_player')}
                icon={<Minimize2 />}
                onClick={onMiniPlayer}
              />
            )}
            <IconButton
              variant="on-video"
              label={t('overlay.fullscreen')}
              icon={<Maximize />}
              onClick={onToggleFullscreen}
            />
          </div>
        </div>
      </div>
    </footer>
  );
}
