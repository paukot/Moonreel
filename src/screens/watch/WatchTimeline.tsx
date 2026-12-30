// SPDX-License-Identifier: GPL-3.0-or-later
// Responsive media timeline with hover/scrub tooltip showing timestamp, chapter name, and skip segment.
import { useCallback, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChapterInfo } from '../../api/bindings/ChapterInfo';
import type { SkipSegment } from '../../api/bindings/SkipSegment';
import { cn } from '../../components/ui/cn';
import { clockTime } from '../../features/time';
import { useInputModeStore } from '../../nav/inputMode';

const SEGMENT_LABEL = {
  op: 'timeline.intro',
  mixed_op: 'timeline.intro',
  ed: 'timeline.outro',
  mixed_ed: 'timeline.outro',
  recap: 'timeline.recap',
} as const;

export function WatchTimeline({
  position,
  duration,
  disabled,
  segments,
  chapters,
  onSeek,
}: {
  position: number;
  duration: number;
  disabled: boolean;
  segments: SkipSegment[];
  chapters: ChapterInfo[];
  onSeek: (seconds: number) => void;
}) {
  const { t } = useTranslation('player');
  // A click leaves the focus here too, and the ring is only for who steers by it.
  const showsFocus = useInputModeStore((state) => state.mode !== 'pointer');
  const trackRef = useRef<HTMLDivElement>(null);
  const tooltipRef = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<{ percent: number; px: number; width: number; tipWidth: number } | null>(null);

  const updateHover = useCallback(
    (event: PointerEvent<HTMLDivElement>) => {
      if (duration <= 0) return;
      const el = trackRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0) return;
      const rawPx = Math.max(0, Math.min(rect.width, event.clientX - rect.left));
      const percent = (rawPx / rect.width) * 100;
      const tipWidth = tooltipRef.current?.offsetWidth ?? 0;
      setHover({ percent, px: rawPx, width: rect.width, tipWidth });
    },
    [duration],
  );

  const clearHover = useCallback(() => setHover(null), []);

  const playedPercent = duration > 0 ? Math.max(0, Math.min(100, (position / duration) * 100)) : 0;
  const hoverTime = hover && duration > 0 ? (hover.percent / 100) * duration : null;

  const hoveredChapter =
    hoverTime !== null && chapters.length > 0
      ? [...chapters].reverse().find((ch) => ch.time <= hoverTime + 0.05)
      : undefined;

  const hoveredSegment =
    hoverTime !== null ? segments.find((seg) => hoverTime >= seg.start && hoverTime <= seg.end) : undefined;

  // Clamp the floating tooltip horizontally inside the track bounds at every viewport size.
  let tooltipLeftStyle: string | undefined;
  let tooltipTransform = 'translateX(-50%)';
  if (hover) {
    if (hover.tipWidth > 0 && hover.width > hover.tipWidth) {
      const half = hover.tipWidth / 2;
      const clampedPx = Math.max(half, Math.min(hover.width - half, hover.px));
      tooltipLeftStyle = `${clampedPx}px`;
    } else {
      const clampedPct = Math.max(8, Math.min(92, hover.percent));
      tooltipLeftStyle = `${clampedPct}%`;
    }
  } else {
    tooltipTransform = '';
  }

  return (
    <div
      ref={trackRef}
      data-testid="watch-timeline"
      onPointerEnter={updateHover}
      onPointerMove={updateHover}
      onPointerLeave={clearHover}
      className="group/timeline relative flex h-6 w-full items-center select-none controller:h-8"
    >
      {hover && hoverTime !== null && (
        <div
          ref={tooltipRef}
          role="tooltip"
          data-testid="timeline-tooltip"
          className="pointer-events-none absolute bottom-full z-30 mb-2 flex flex-col items-center gap-0.5 rounded-sm border border-on-video/15 bg-wash px-2.5 py-1.5 text-center shadow-raised"
          style={{ left: tooltipLeftStyle, transform: tooltipTransform }}
        >
          {hoveredSegment && (
            <span className="text-caption font-semibold text-accent">{t(SEGMENT_LABEL[hoveredSegment.kind])}</span>
          )}
          {hoveredChapter?.title && (
            <span className="max-w-56 truncate text-caption font-medium text-on-video">{hoveredChapter.title}</span>
          )}
          <span className="text-caption font-semibold text-on-video tabular-nums">{clockTime(hoverTime)}</span>
        </div>
      )}

      {/* Visual track */}
      <div
        data-testid="timeline-track"
        className={cn(
          'relative h-1.5 w-full overflow-hidden rounded-xs bg-on-video/25 group-hover/timeline:h-2',
          showsFocus &&
            'group-focus-within/timeline:ring-2 group-focus-within/timeline:ring-focus group-focus-within/timeline:ring-offset-2',
        )}
      >
        {hover && (
          <span
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 start-0 bg-on-video/35"
            style={{ width: `${hover.percent}%` }}
          />
        )}
        {duration > 0 &&
          segments.map((seg, idx) => {
            const left = Math.max(0, Math.min(100, (seg.start / duration) * 100));
            const width = Math.max(0.5, Math.min(100 - left, ((seg.end - seg.start) / duration) * 100));
            return (
              <span
                key={`${seg.kind}-${idx}`}
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 bg-info/80"
                style={{ left: `${left}%`, width: `${width}%` }}
              />
            );
          })}
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-y-0 start-0 bg-accent"
          style={{ width: `${playedPercent}%` }}
        />
      </div>

      {/* Chapter divider ticks */}
      {duration > 0 &&
        chapters.map((chapter) => {
          if (chapter.time <= 0 || chapter.time >= duration) return null;
          const left = Math.max(0, Math.min(100, (chapter.time / duration) * 100));
          return (
            <span
              key={`ch-${chapter.index}`}
              aria-hidden="true"
              className="pointer-events-none absolute top-1/2 z-10 h-3 w-0.5 -translate-y-1/2 bg-on-video/90"
              style={{ left: `${left}%` }}
            />
          );
        })}

      {/* Scrub thumb */}
      {duration > 0 && (
        <span
          aria-hidden="true"
          className={cn(
            'pointer-events-none absolute top-1/2 z-10 size-3.5 -translate-x-1/2 -translate-y-1/2 scale-75 rounded-xs bg-accent shadow-raised transition-transform duration-(--duration-fast) group-hover/timeline:scale-100',
            showsFocus && 'group-focus-within/timeline:scale-100',
          )}
          style={{ left: `${playedPercent}%` }}
        />
      )}

      {/* Native accessible range input */}
      <input
        type="range"
        aria-label={t('bar.seek')}
        aria-valuetext={
          duration > 0
            ? t('bar.position', { position: clockTime(position), duration: clockTime(duration) })
            : clockTime(position)
        }
        min={0}
        max={duration || 1}
        step={0.5}
        value={position}
        disabled={disabled}
        onChange={(e) => onSeek(Number(e.target.value))}
        className="absolute inset-0 z-20 m-0 h-full w-full cursor-pointer opacity-0 disabled:cursor-default"
      />
    </div>
  );
}
