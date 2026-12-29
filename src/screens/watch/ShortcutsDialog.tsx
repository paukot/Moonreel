// SPDX-License-Identifier: GPL-3.0-or-later
// Keyboard shortcuts reference modal for WatchScreen (triggered via ? or the Shortcuts button).
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import { Dialog } from '../../components/ui/Dialog';

const ROWS = [
  { keys: 'Space / K', labelKey: 'shortcuts.play_pause' },
  { keys: '← / →', labelKey: 'shortcuts.seek_small' },
  { keys: 'J / L', labelKey: 'shortcuts.seek_large' },
  { keys: '↑ / ↓', labelKey: 'shortcuts.volume' },
  { keys: 'M', labelKey: 'shortcuts.mute' },
  { keys: 'S', labelKey: 'shortcuts.subtitles' },
  { keys: 'Z / X', labelKey: 'shortcuts.sub_delay' },
  { keys: 'F / F11', labelKey: 'shortcuts.fullscreen' },
  { keys: 'N', labelKey: 'shortcuts.next_episode' },
  { keys: 'PgUp / PgDn', labelKey: 'shortcuts.chapters' },
  { keys: ', / .', labelKey: 'shortcuts.frame_step' },
  { keys: 'Shift + I', labelKey: 'shortcuts.stats' },
  { keys: '?', labelKey: 'shortcuts.help' },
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
      <dl className="grid grid-cols-[auto_1fr] gap-x-5 gap-y-2.5 text-body">
        {ROWS.map(({ keys, labelKey }) => (
          <div key={labelKey} className="contents">
            <dt className="font-mono text-caption text-accent">{keys}</dt>
            <dd className="text-text-secondary">{t(labelKey)}</dd>
          </div>
        ))}
      </dl>
    </Dialog>
  );
}
