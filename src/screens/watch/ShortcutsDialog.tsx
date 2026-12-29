// SPDX-License-Identifier: GPL-3.0-or-later
// VLC-default keyboard shortcuts reference modal for WatchScreen (triggered via ? / F1 or the Shortcuts button).
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import { Dialog } from '../../components/ui/Dialog';

const GROUPS = [
  {
    titleKey: 'shortcuts.group_playback',
    rows: [
      { keys: 'Space', labelKey: 'shortcuts.play_pause' },
      { keys: 'S', labelKey: 'shortcuts.stop' },
      { keys: 'N / P', labelKey: 'shortcuts.next_prev_episode' },
      { keys: '[ / ]', labelKey: 'shortcuts.speed_fine' },
      { keys: '- / +', labelKey: 'shortcuts.speed_step' },
      { keys: '=', labelKey: 'shortcuts.speed_reset' },
      { keys: 'E / Shift + E', labelKey: 'shortcuts.frame_step' },
      { keys: 'L', labelKey: 'shortcuts.loop' },
      { keys: 'T', labelKey: 'shortcuts.show_time' },
    ],
  },
  {
    titleKey: 'shortcuts.group_seeking',
    rows: [
      { keys: 'Shift + ← / →', labelKey: 'shortcuts.seek_tiny' },
      { keys: '← / → · Alt + ← / →', labelKey: 'shortcuts.seek_small' },
      { keys: 'Ctrl + ← / →', labelKey: 'shortcuts.seek_medium' },
      { keys: 'Ctrl + Alt + ← / →', labelKey: 'shortcuts.seek_long' },
      { keys: 'Shift + N / P · PgUp / PgDn', labelKey: 'shortcuts.chapters' },
    ],
  },
  {
    titleKey: 'shortcuts.group_audio_subs',
    rows: [
      { keys: '↑ / ↓ · Ctrl + ↑ / ↓', labelKey: 'shortcuts.volume' },
      { keys: 'M', labelKey: 'shortcuts.mute' },
      { keys: 'B', labelKey: 'shortcuts.audio_track' },
      { keys: 'J / K', labelKey: 'shortcuts.audio_delay' },
      { keys: 'V', labelKey: 'shortcuts.subtitle_track' },
      { keys: 'Shift + V', labelKey: 'shortcuts.subtitles' },
      { keys: 'G / H', labelKey: 'shortcuts.sub_delay' },
    ],
  },
  {
    titleKey: 'shortcuts.group_video',
    rows: [
      { keys: 'F / F11', labelKey: 'shortcuts.fullscreen' },
      { keys: 'A', labelKey: 'shortcuts.aspect_ratio' },
      { keys: 'Z / Shift + Z', labelKey: 'shortcuts.zoom' },
      { keys: 'D', labelKey: 'shortcuts.deinterlace' },
      { keys: 'Shift + S', labelKey: 'shortcuts.screenshot' },
      { keys: 'Ctrl + I / Ctrl + J', labelKey: 'shortcuts.stats' },
      { keys: '? / F1', labelKey: 'shortcuts.help' },
    ],
  },
] as const;

export function ShortcutsDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation(['player', 'common']);
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('shortcuts.title')}
      actions={<Button onClick={() => onOpenChange(false)}>{t('common:close')}</Button>}
    >
      <div className="flex max-h-[60vh] flex-col gap-4 overflow-y-auto pe-1">
        {GROUPS.map((group) => (
          <section key={group.titleKey} className="flex flex-col gap-2">
            <h3 className="text-caption font-semibold text-text-muted">{t(group.titleKey)}</h3>
            <dl className="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1.5 text-body">
              {group.rows.map(({ keys, labelKey }) => (
                <div key={labelKey} className="contents">
                  <dt className="font-mono text-caption text-accent">{keys}</dt>
                  <dd className="text-text-secondary">{t(labelKey)}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Dialog>
  );
}
