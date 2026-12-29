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
      className="pointer-events-none fixed inset-x-0 bottom-0 z-40 flex flex-wrap items-center justify-center gap-x-6 gap-y-1 border-t border-border bg-surface-1 px-4 py-2 text-caption text-text-secondary"
    >
      {hints.map((hint) => (
        <span key={hint.key} className="flex items-center gap-1.5 whitespace-nowrap">
          <kbd className="rounded-sm bg-surface-3 px-1.5 py-0.5 font-sans text-label text-text">{hint.key}</kbd>
          <span>{hint.label}</span>
        </span>
      ))}
    </div>
  );
}
