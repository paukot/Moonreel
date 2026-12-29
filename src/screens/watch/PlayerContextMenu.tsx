// SPDX-License-Identifier: GPL-3.0-or-later
// mpv / VLC-style cascading right-click context menu for the built-in libmpv player.
import {
  Activity,
  Camera,
  Captions,
  Cpu,
  Eye,
  FastForward,
  FilePlus2,
  Film,
  FolderOpen,
  Gauge,
  Info,
  LightbulbOff,
  ListOrdered,
  Maximize,
  Minimize2,
  Pause,
  Play,
  Repeat,
  RotateCcw,
  RotateCw,
  SkipBack,
  SkipForward,
  Square,
  StepBack,
  StepForward,
  Volume2,
  VolumeX,
  ZoomIn,
} from 'lucide-react';
import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { TrackInfo } from '../../api/bindings/TrackInfo';
import { commands } from '../../api/commands';
import {
  MenuCheckboxItem,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuSubmenu,
} from '../../components/ui/Menu';
import { sendPlayer } from '../../features/player/play';
import { clockTime } from '../../features/time';

const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2] as const;

const ASPECT_RATIOS = [
  { value: '-1', key: 'menu.aspect_auto' },
  { value: '16:9', key: 'menu.aspect_16_9' },
  { value: '4:3', key: 'menu.aspect_4_3' },
  { value: '21:9', key: 'menu.aspect_21_9' },
  { value: '1:1', key: 'menu.aspect_1_1' },
] as const;

const ROTATIONS = [0, 90, 180, 270] as const;

function trackLabel(track: TrackInfo, unnamed: string): string {
  const parts = [track.title, track.lang?.toUpperCase(), track.codec?.toUpperCase()].filter(Boolean);
  return parts.length > 0 ? parts.join(' · ') : unnamed;
}

export interface PlayerContextMenuProps {
  snapshot: PlayerSnapshot;
  paused: boolean;
  fullWindow: boolean;
  lightsOff: boolean;
  showStats: boolean;
  canRevealFile: boolean;
  canOpenShow: boolean;
  onToggleFullscreen: () => void;
  onMiniPlayer: () => void;
  onToggleLightsOff: () => void;
  onToggleStats: () => void;
  onOpenShow: () => void;
  onRevealFile: () => void;
}

function sameMenuState(prev: PlayerContextMenuProps, next: PlayerContextMenuProps): boolean {
  if (
    prev.paused !== next.paused ||
    prev.fullWindow !== next.fullWindow ||
    prev.lightsOff !== next.lightsOff ||
    prev.showStats !== next.showStats ||
    prev.canRevealFile !== next.canRevealFile ||
    prev.canOpenShow !== next.canOpenShow
  ) {
    return false;
  }
  const a = prev.snapshot;
  const b = next.snapshot;
  return (
    a.has_previous === b.has_previous &&
    a.has_next === b.has_next &&
    a.speed === b.speed &&
    a.loop_file === b.loop_file &&
    a.volume === b.volume &&
    a.muted === b.muted &&
    a.audio_delay === b.audio_delay &&
    a.subtitles_visible === b.subtitles_visible &&
    a.subtitle_delay === b.subtitle_delay &&
    a.subtitle_scale === b.subtitle_scale &&
    a.aspect_ratio === b.aspect_ratio &&
    a.video_zoom === b.video_zoom &&
    a.video_rotate === b.video_rotate &&
    a.deinterlace === b.deinterlace &&
    a.hwdec_active === b.hwdec_active &&
    a.capabilities.mini_player === b.capabilities.mini_player &&
    a.tracks === b.tracks &&
    a.chapters === b.chapters
  );
}

export const PlayerContextMenu = memo(function PlayerContextMenu({
  snapshot,
  paused,
  fullWindow,
  lightsOff,
  showStats,
  canRevealFile,
  canOpenShow,
  onToggleFullscreen,
  onMiniPlayer,
  onToggleLightsOff,
  onToggleStats,
  onOpenShow,
  onRevealFile,
}: PlayerContextMenuProps) {
  const { t } = useTranslation('player');

  const audioTracks = snapshot.tracks.filter((track) => track.kind === 'audio');
  const subtitleTracks = snapshot.tracks.filter((track) => track.kind === 'sub');
  const activeAudio = audioTracks.find((track) => track.selected);
  const activeSub = subtitleTracks.find((track) => track.selected);

  const audioDelayMs = Math.round(snapshot.audio_delay * 1000);
  const subDelayMs = Math.round(snapshot.subtitle_delay * 1000);
  const subScalePct = Math.round(snapshot.subtitle_scale * 100);
  const zoomPct = Math.round(Math.pow(2, snapshot.video_zoom) * 100);

  return (
    <>
      <MenuItem icon={paused ? <Play /> : <Pause />} onClick={() => void sendPlayer('toggle_pause')}>
        {paused ? t('bar.play') : t('bar.pause')}
      </MenuItem>
      <MenuItem icon={<Square />} onClick={() => void sendPlayer('stop')}>
        {t('bar.stop')}
      </MenuItem>
      <MenuSeparator />

      {/* Playback submenu */}
      <MenuSubmenu label={t('menu.playback')} icon={<Gauge />}>
        <MenuItem icon={<SkipBack />} disabled={!snapshot.has_previous} onClick={() => void sendPlayer('previous')}>
          {t('bar.previous')}
        </MenuItem>
        <MenuItem icon={<SkipForward />} disabled={!snapshot.has_next} onClick={() => void sendPlayer('next')}>
          {t('bar.next')}
        </MenuItem>
        <MenuItem icon={<RotateCcw />} onClick={() => void sendPlayer('replay')}>
          {t('menu.replay')}
        </MenuItem>
        <MenuSeparator />
        <MenuItem icon={<StepForward />} onClick={() => void sendPlayer('frame_step')}>
          {t('menu.frame_step')}
        </MenuItem>
        <MenuItem icon={<StepBack />} onClick={() => void sendPlayer('frame_back_step')}>
          {t('menu.frame_back_step')}
        </MenuItem>
        <MenuSubmenu label={t('menu.seek')} icon={<FastForward />}>
          <MenuItem onClick={() => void sendPlayer({ seek_by: -60 })}>{t('menu.seek_back_1m')}</MenuItem>
          <MenuItem onClick={() => void sendPlayer({ seek_by: -10 })}>{t('menu.seek_back_10s')}</MenuItem>
          <MenuItem onClick={() => void sendPlayer({ seek_by: -5 })}>{t('menu.seek_back_5s')}</MenuItem>
          <MenuSeparator />
          <MenuItem onClick={() => void sendPlayer({ seek_by: 5 })}>{t('menu.seek_fwd_5s')}</MenuItem>
          <MenuItem onClick={() => void sendPlayer({ seek_by: 10 })}>{t('menu.seek_fwd_10s')}</MenuItem>
          <MenuItem onClick={() => void sendPlayer({ seek_by: 60 })}>{t('menu.seek_fwd_1m')}</MenuItem>
        </MenuSubmenu>
        <MenuSeparator />
        <MenuSubmenu label={t('more.speed')} icon={<Gauge />}>
          <MenuRadioGroup
            value={String(snapshot.speed)}
            onValueChange={(value) => void sendPlayer({ set_speed: Number(value) })}
          >
            {SPEEDS.map((speed) => (
              <MenuRadioItem key={speed} value={String(speed)}>
                {t('more.times', { speed })}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </MenuSubmenu>
        <MenuCheckboxItem
          icon={<Repeat />}
          checked={snapshot.loop_file}
          onCheckedChange={(checked) => void sendPlayer({ set_loop_file: checked })}
        >
          {t('menu.loop_file')}
        </MenuCheckboxItem>
        <MenuItem icon={<Repeat />} onClick={() => void sendPlayer('ab_loop')}>
          {t('menu.ab_loop')}
        </MenuItem>
      </MenuSubmenu>

      {/* Chapters submenu (only when embedded chapters exist) */}
      {snapshot.chapters.length > 0 && (
        <MenuSubmenu label={t('menu.chapters')} icon={<ListOrdered />}>
          {snapshot.chapters.map((chapter) => (
            <MenuItem key={chapter.index} onClick={() => void sendPlayer({ seek_to: chapter.time })}>
              {t('menu.chapter_item', { time: clockTime(chapter.time), title: chapter.title })}
            </MenuItem>
          ))}
        </MenuSubmenu>
      )}

      {/* Audio submenu */}
      <MenuSubmenu label={t('menu.audio')} icon={<Volume2 />}>
        <MenuSubmenu label={t('menu.audio_track')}>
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
        </MenuSubmenu>
        <MenuSeparator />
        <MenuItem
          icon={<Volume2 />}
          onClick={() => void sendPlayer({ set_volume: Math.min(100, snapshot.volume + 10) })}
        >
          {t('menu.volume_up')}
        </MenuItem>
        <MenuItem icon={<Volume2 />} onClick={() => void sendPlayer({ set_volume: Math.max(0, snapshot.volume - 10) })}>
          {t('menu.volume_down')}
        </MenuItem>
        <MenuCheckboxItem
          icon={<VolumeX />}
          checked={snapshot.muted}
          onCheckedChange={(checked) => void sendPlayer({ set_muted: checked })}
        >
          {t('more.mute')}
        </MenuCheckboxItem>
        <MenuSeparator />
        <MenuSubmenu label={t('menu.audio_delay', { ms: audioDelayMs })}>
          <MenuItem
            onClick={() => void sendPlayer({ set_audio_delay: Number((snapshot.audio_delay - 0.1).toFixed(2)) })}
          >
            {t('menu.delay_minus')}
          </MenuItem>
          <MenuItem
            onClick={() => void sendPlayer({ set_audio_delay: Number((snapshot.audio_delay + 0.1).toFixed(2)) })}
          >
            {t('menu.delay_plus')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_audio_delay: 0 })}>{t('menu.delay_reset')}</MenuItem>
        </MenuSubmenu>
      </MenuSubmenu>

      {/* Subtitles submenu */}
      <MenuSubmenu label={t('menu.subtitles')} icon={<Captions />}>
        <MenuCheckboxItem
          checked={snapshot.subtitles_visible}
          onCheckedChange={(checked) => void sendPlayer({ set_subtitles_visible: checked })}
        >
          {t('menu.show_subtitles')}
        </MenuCheckboxItem>
        <MenuSubmenu label={t('menu.subtitle_track')}>
          <MenuRadioGroup
            value={activeSub ? String(activeSub.id) : 'none'}
            onValueChange={(value) => void sendPlayer({ set_subtitle_track: value === 'none' ? null : Number(value) })}
          >
            <MenuRadioItem value="none">{t('menu.track_off')}</MenuRadioItem>
            {subtitleTracks.map((track) => (
              <MenuRadioItem key={track.id} value={String(track.id)}>
                {trackLabel(track, t('menu.track_unnamed', { id: track.id }))}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </MenuSubmenu>
        <MenuItem icon={<FilePlus2 />} onClick={() => void commands.player_pick_subtitle()}>
          {t('menu.load_subtitle')}
        </MenuItem>
        <MenuSeparator />
        <MenuSubmenu label={t('menu.subtitle_delay', { ms: subDelayMs })}>
          <MenuItem
            onClick={() => void sendPlayer({ set_subtitle_delay: Number((snapshot.subtitle_delay - 0.1).toFixed(2)) })}
          >
            {t('menu.delay_minus')}
          </MenuItem>
          <MenuItem
            onClick={() => void sendPlayer({ set_subtitle_delay: Number((snapshot.subtitle_delay + 0.1).toFixed(2)) })}
          >
            {t('menu.delay_plus')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_subtitle_delay: 0 })}>{t('menu.delay_reset')}</MenuItem>
        </MenuSubmenu>
        <MenuSubmenu label={t('menu.subtitle_scale', { percent: subScalePct })}>
          <MenuItem
            onClick={() =>
              void sendPlayer({ set_subtitle_scale: Math.max(0.5, Number((snapshot.subtitle_scale - 0.1).toFixed(2))) })
            }
          >
            {t('menu.scale_smaller')}
          </MenuItem>
          <MenuItem
            onClick={() =>
              void sendPlayer({ set_subtitle_scale: Math.min(2, Number((snapshot.subtitle_scale + 0.1).toFixed(2))) })
            }
          >
            {t('menu.scale_larger')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_subtitle_scale: 1 })}>{t('menu.scale_reset')}</MenuItem>
        </MenuSubmenu>
      </MenuSubmenu>

      {/* Video submenu */}
      <MenuSubmenu label={t('menu.video')} icon={<Film />}>
        <MenuSubmenu label={t('menu.aspect_ratio')}>
          <MenuRadioGroup
            value={snapshot.aspect_ratio}
            onValueChange={(value) => void sendPlayer({ set_aspect_ratio: value })}
          >
            {ASPECT_RATIOS.map((ratio) => (
              <MenuRadioItem key={ratio.value} value={ratio.value}>
                {t(ratio.key)}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </MenuSubmenu>
        <MenuSubmenu label={t('menu.zoom', { percent: zoomPct })} icon={<ZoomIn />}>
          <MenuItem onClick={() => void sendPlayer({ set_video_zoom: Number((snapshot.video_zoom + 0.1).toFixed(2)) })}>
            {t('menu.zoom_in')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_video_zoom: Number((snapshot.video_zoom - 0.1).toFixed(2)) })}>
            {t('menu.zoom_out')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_video_zoom: 0 })}>{t('menu.zoom_reset')}</MenuItem>
        </MenuSubmenu>
        <MenuSubmenu label={t('menu.rotate', { deg: snapshot.video_rotate })} icon={<RotateCw />}>
          <MenuRadioGroup
            value={String(snapshot.video_rotate)}
            onValueChange={(value) => void sendPlayer({ set_video_rotate: Number(value) })}
          >
            {ROTATIONS.map((deg) => (
              <MenuRadioItem key={deg} value={String(deg)}>
                {t('menu.rotate_deg', { deg })}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </MenuSubmenu>
        <MenuSeparator />
        <MenuCheckboxItem
          checked={snapshot.deinterlace}
          onCheckedChange={(checked) => void sendPlayer({ set_deinterlace: checked })}
        >
          {t('menu.deinterlace')}
        </MenuCheckboxItem>
        <MenuCheckboxItem
          icon={<Cpu />}
          checked={snapshot.hwdec_active}
          onCheckedChange={(checked) => void sendPlayer({ set_hardware_decoding: checked })}
        >
          {t('menu.hwdec')}
        </MenuCheckboxItem>
        <MenuSeparator />
        <MenuItem icon={<Camera />} onClick={() => void sendPlayer('screenshot')}>
          {t('menu.screenshot')}
        </MenuItem>
      </MenuSubmenu>

      <MenuSeparator />

      {/* View submenu */}
      <MenuSubmenu label={t('menu.view')} icon={<Eye />}>
        <MenuCheckboxItem icon={<Maximize />} checked={fullWindow} onCheckedChange={() => onToggleFullscreen()}>
          {t('overlay.fullscreen')}
        </MenuCheckboxItem>
        {snapshot.capabilities.mini_player && (
          <MenuItem icon={<Minimize2 />} onClick={onMiniPlayer}>
            {t('overlay.mini_player')}
          </MenuItem>
        )}
        {!fullWindow && (
          <MenuCheckboxItem icon={<LightbulbOff />} checked={lightsOff} onCheckedChange={() => onToggleLightsOff()}>
            {t('overlay.lights_off')}
          </MenuCheckboxItem>
        )}
        <MenuCheckboxItem icon={<Activity />} checked={showStats} onCheckedChange={() => onToggleStats()}>
          {t('menu.media_stats')}
        </MenuCheckboxItem>
      </MenuSubmenu>

      {(canOpenShow || canRevealFile) && (
        <>
          <MenuSeparator />
          {canOpenShow && (
            <MenuItem icon={<Info />} onClick={onOpenShow}>
              {t('overlay.show_details')}
            </MenuItem>
          )}
          {canRevealFile && (
            <MenuItem icon={<FolderOpen />} onClick={onRevealFile}>
              {t('menu.reveal_file')}
            </MenuItem>
          )}
        </>
      )}
    </>
  );
}, sameMenuState);
