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
import { useTranslation } from 'react-i18next';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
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
import { ASPECT_RATIOS, zoomOf, zoomPercent } from './picture';
import { TrackChoices } from './TrackChoices';

const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2] as const;

const ROTATIONS = [0, 90, 180, 270] as const;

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

export function PlayerContextMenu({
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

  const audioDelayMs = Math.round(snapshot.audio_delay * 1000);
  const subDelayMs = Math.round(snapshot.subtitle_delay * 1000);
  const subScalePct = Math.round(snapshot.subtitle_scale * 100);
  const zoomPct = zoomPercent(snapshot.video_zoom);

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
          <TrackChoices tracks={snapshot.tracks} kind="audio" />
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
          <TrackChoices tracks={snapshot.tracks} kind="sub" />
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
          <MenuItem onClick={() => void sendPlayer({ set_video_zoom: zoomOf(zoomPct + 10) })}>
            {t('menu.zoom_in')}
          </MenuItem>
          <MenuItem onClick={() => void sendPlayer({ set_video_zoom: zoomOf(Math.max(50, zoomPct - 10)) })}>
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
}
