// SPDX-License-Identifier: GPL-3.0-or-later
// Bottom overlay control bar for WatchScreen with AniSkip seek markers and direct audio/subtitle track pickers.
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
      className={`duration-base flex flex-col gap-2.5 bg-gradient-to-t from-scrim to-transparent px-5 pt-4 pb-4 text-on-video transition-opacity ${
        showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
      }`}
    >
      <div className="relative flex items-center">
        {duration > 0 &&
          snapshot.segments.map((seg, idx) => {
            const left = Math.max(0, Math.min(100, (seg.start / duration) * 100));
            const width = Math.max(0.5, Math.min(100 - left, ((seg.end - seg.start) / duration) * 100));
            return (
              <span
                key={`${seg.kind}-${idx}`}
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-accent"
                style={{ left: `${left}%`, width: `${width}%` }}
              />
            );
          })}
        {duration > 0 &&
          snapshot.chapters.map((chapter) => {
            if (chapter.time <= 0 || chapter.time >= duration) return null;
            const left = Math.max(0, Math.min(100, (chapter.time / duration) * 100));
            return (
              <span
                key={`ch-${chapter.index}`}
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 z-20 h-3 w-0.5 -translate-y-1/2 bg-on-video/80"
                style={{ left: `${left}%` }}
              />
            );
          })}
        <input
          type="range"
          aria-label={t('bar.seek')}
          min={0}
          max={duration || 1}
          step={0.5}
          value={position}
          disabled={!snapshot.capabilities.seek || duration <= 0}
          onChange={(e) => void sendPlayer({ seek_to: Number(e.target.value) })}
          className="relative z-10 h-2 w-full cursor-pointer accent-accent"
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1.5">
          <IconButton
            label={t('bar.previous')}
            icon={<SkipBack />}
            disabled={!snapshot.has_previous}
            onClick={() => void sendPlayer('previous')}
          />
          <IconButton
            label={paused ? t('bar.play') : t('bar.pause')}
            icon={paused ? <Play /> : <Pause />}
            onClick={() => void sendPlayer('toggle_pause')}
          />
          <IconButton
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
            onChange={(e) => void sendPlayer({ set_volume: Number(e.target.value) })}
            className="h-1.5 w-20 cursor-pointer accent-accent"
          />

          {audioTracks.length > 1 && (
            <Menu trigger={<IconButton label={t('overlay.audio_tracks')} icon={<AudioLines />} />}>
              <MenuRadioGroup
                value={activeAudio ? String(activeAudio.id) : 'none'}
                onValueChange={(value) => void sendPlayer({ set_audio_track: value === 'none' ? null : Number(value) })}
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

          {subtitleTracks.length > 0 ? (
            <Menu
              trigger={
                <IconButton
                  label={t('overlay.subtitle_tracks')}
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
              <MenuSeparator />
              <MenuItem icon={<FilePlus2 />} onClick={() => void commands.player_pick_subtitle()}>
                {t('menu.load_subtitle')}
              </MenuItem>
            </Menu>
          ) : (
            <IconButton
              label={t('more.subtitles')}
              icon={<Captions />}
              disabled={!snapshot.capabilities.subtitles}
              onClick={() => void sendPlayer({ set_subtitles_visible: !snapshot.subtitles_visible })}
            />
          )}

          <Menu trigger={<Button variant="ghost">{t('more.times', { speed: snapshot.speed })}</Button>}>
            {SPEEDS.map((speed) => (
              <MenuItem key={speed} onClick={() => void sendPlayer({ set_speed: speed })}>
                {t('more.times', { speed })}
              </MenuItem>
            ))}
          </Menu>
          {snapshot.capabilities.mini_player && (
            <IconButton label={t('overlay.mini_player')} icon={<Minimize2 />} onClick={onMiniPlayer} />
          )}
          <IconButton label={t('overlay.fullscreen')} icon={<Maximize />} onClick={onToggleFullscreen} />
        </div>
      </div>
    </footer>
  );
}
