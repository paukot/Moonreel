// SPDX-License-Identifier: GPL-3.0-or-later
// On-screen keyboard for controller mode (docs/14-i18n-and-accessibility.md, On-screen keyboard).
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useInputModeStore } from '../nav/inputMode';
import { Button } from './ui/Button';

const ROWS: readonly (readonly string[])[] = [
  ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p', '7', '8', '9'],
  ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', "'", '4', '5', '6'],
  ['z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '-', '1', '2', '3'],
];

const ZERO_KEY = '0';

/** Updates a controlled React input/textarea and fires its native `input` event. */
function setInputValue(target: HTMLInputElement | HTMLTextAreaElement, value: string): void {
  Reflect.set(target, 'value', value);
  target.dispatchEvent(new Event('input', { bubbles: true }));
}

function KeyboardPanel({ target, onClose }: { target: HTMLInputElement | HTMLTextAreaElement; onClose: () => void }) {
  const { t } = useTranslation('common');
  const [shift, setShift] = useState(false);
  const [draft, setDraft] = useState(() => target.value);

  const apply = (next: string) => {
    setDraft(next);
    setInputValue(target, next);
  };

  const typeChar = (raw: string) => {
    const ch = shift ? raw.toUpperCase() : raw;
    apply(draft + ch);
    if (shift) setShift(false);
  };

  const backspace = () => {
    if (draft.length > 0) apply(draft.slice(0, -1));
  };

  const confirm = () => {
    target.focus();
    onClose();
  };

  return (
    <div
      role="dialog"
      aria-label={t('osk.title')}
      data-open=""
      data-nav-trap=""
      className="border-line bg-surface-raised/95 fixed inset-x-0 bottom-0 z-50 border-t px-6 py-4 backdrop-blur-md"
    >
      <div className="mx-auto flex max-w-3xl flex-col gap-3">
        <div className="border-line bg-surface text-sm text-ink flex items-center justify-between gap-3 rounded-md border px-3 py-2 font-mono">
          <span className="truncate">{draft || t('osk.empty')}</span>
          <Button variant="ghost" size="md" onClick={onClose}>
            {t('close')}
          </Button>
        </div>

        <div className="flex flex-col gap-1.5">
          {ROWS.map((row, rowIdx) => (
            <div key={rowIdx} className="grid grid-cols-13 gap-1.5">
              {row.map((key) => {
                const label = shift ? key.toUpperCase() : key;
                return (
                  <Button
                    key={key}
                    variant="secondary"
                    size="md"
                    onClick={() => typeChar(key)}
                    className="min-w-0 justify-center px-0 font-mono"
                  >
                    {label}
                  </Button>
                );
              })}
            </div>
          ))}

          <div className="mt-1 flex items-center gap-2">
            <Button variant={shift ? 'primary' : 'secondary'} size="md" onClick={() => setShift((s) => !s)}>
              {t('osk.shift')}
            </Button>
            <Button variant="secondary" size="md" onClick={() => typeChar(' ')} className="flex-1 justify-center">
              {t('osk.space')}
            </Button>
            <Button variant="secondary" size="md" onClick={backspace}>
              {t('osk.backspace')}
            </Button>
            <Button variant="secondary" size="md" onClick={() => typeChar(ZERO_KEY)}>
              {ZERO_KEY}
            </Button>
            <Button variant="primary" size="md" onClick={confirm}>
              {t('osk.done')}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function OnScreenKeyboard() {
  const target = useInputModeStore((s) => s.oskTarget);
  const closeOsk = useInputModeStore((s) => s.closeOsk);

  if (!target) return null;
  return <KeyboardPanel key={target.name || target.id || 'osk'} target={target} onClose={closeOsk} />;
}
