// SPDX-License-Identifier: GPL-3.0-or-later
// Lightweight mpv-style technical media stats overlay (toggled via View -> Media info or Shift+I).
import { useTranslation } from 'react-i18next';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';

export function StatsOverlay({ snapshot, fileName }: { snapshot: PlayerSnapshot; fileName?: string }) {
  const { t } = useTranslation('player');
  const stats = snapshot.stats;
  const rows: Array<{ label: string; value: string }> = [];

  if (stats?.width && stats.height) {
    rows.push({
      label: t('stats.resolution'),
      value: t('stats.resolution_value', { width: stats.width, height: stats.height }),
    });
  }
  if (stats?.video_codec) {
    rows.push({ label: t('stats.video_codec'), value: stats.video_codec });
  }
  if (stats?.audio_codec) {
    rows.push({ label: t('stats.audio_codec'), value: stats.audio_codec });
  }
  if (stats?.fps) {
    rows.push({ label: t('stats.fps'), value: t('stats.fps_value', { fps: stats.fps.toFixed(2) }) });
  }
  rows.push({
    label: t('stats.hwdec'),
    value: stats?.hwdec ?? t('stats.hwdec_sw'),
  });
  if (stats?.dropped_frames !== null && stats?.dropped_frames !== undefined) {
    rows.push({ label: t('stats.dropped_frames'), value: String(stats.dropped_frames) });
  }
  rows.push({ label: t('stats.speed'), value: t('more.times', { speed: snapshot.speed }) });
  rows.push({
    label: t('stats.av_delay'),
    value: t('stats.delay_value', {
      audio: Math.round(snapshot.audio_delay * 1000),
      sub: Math.round(snapshot.subtitle_delay * 1000),
    }),
  });

  return (
    <aside
      aria-label={t('stats.title')}
      className="pointer-events-none absolute start-4 top-4 z-20 flex max-w-sm flex-col gap-1.5 rounded-lg bg-scrim p-3 text-caption text-on-video shadow-raised"
    >
      <p className="truncate text-label font-semibold text-on-video">{fileName ?? snapshot.title}</p>
      <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-0.5 tabular-nums">
        {rows.map((row) => (
          <div key={row.label} className="contents">
            <dt className="text-on-video/70">{row.label}</dt>
            <dd className="truncate text-on-video">{row.value}</dd>
          </div>
        ))}
      </dl>
    </aside>
  );
}
