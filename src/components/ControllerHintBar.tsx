// SPDX-License-Identifier: GPL-3.0-or-later
// Bottom button hint bar shown in controller mode (docs/14-i18n-and-accessibility.md).
import { useTranslation } from 'react-i18next';
import { useInputModeStore } from '../nav/inputMode';

export function ControllerHintBar() {
  const { t } = useTranslation('common');
  const mode = useInputModeStore((s) => s.mode);
  const visible = useInputModeStore((s) => s.hintBarVisible);
  const oskOpen = useInputModeStore((s) => s.oskTarget !== null);

  if (mode !== 'controller' || !visible || oskOpen) return null;

  const hints = [
    { key: 'A', label: t('controller.select') },
    { key: 'B', label: t('controller.back') },
    { key: 'Y', label: t('controller.search') },
    { key: 'LB/RB', label: t('controller.tabs') },
    { key: 'Start', label: t('controller.settings') },
  ];

  return (
    <div
      role="status"
      aria-label={t('controller.hints_label')}
      className="border-line/70 bg-surface-raised/90 text-xs text-ink-muted pointer-events-none fixed inset-x-0 bottom-0 z-40 flex items-center justify-center gap-6 border-t px-4 py-2 backdrop-blur-md"
    >
      {hints.map((hint) => (
        <span key={hint.key} className="flex items-center gap-1.5">
          <kbd className="rounded bg-surface text-ink px-1.5 py-0.5 font-mono text-[11px] font-semibold">
            {hint.key}
          </kbd>
          <span>{hint.label}</span>
        </span>
      ))}
    </div>
  );
}
