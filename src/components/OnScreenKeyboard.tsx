// SPDX-License-Identifier: GPL-3.0-or-later
// On-screen keyboard for controller mode (docs/14-i18n-and-accessibility.md, On-screen keyboard).
import { useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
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
  const panel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // In the top layer, over the dialog it stands in and whatever moves or cuts that.
    panel.current?.showPopover?.();
    // However it is closed, the field has the focus again.
    return () => target.focus();
  }, [target]);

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

  return (
    <div
      ref={panel}
      popover="manual"
      role="dialog"
      aria-label={t('osk.title')}
      data-open=""
      data-nav-trap=""
      className="fixed inset-x-0 top-auto bottom-0 m-0 w-auto border-t border-border bg-surface-2 px-6 py-4 text-text"
    >
      <div className="mx-auto flex max-w-192 flex-col gap-3">
        <div className="flex items-center justify-between gap-3 rounded-md border border-control-border bg-surface-1 px-3 py-2 text-body text-text">
          <span className="truncate">{draft || t('osk.empty')}</span>
          <Button variant="ghost" size="md" onClick={onClose}>
            {t('close')}
          </Button>
        </div>

        <div className="flex flex-col gap-1.5">
          {ROWS.map((row, rowIdx) => (
            <div key={rowIdx} className="grid grid-cols-13 gap-1.5">
              {row.map((key, at) => {
                const label = shift ? key.toUpperCase() : key;
                return (
                  <Button
                    key={key}
                    data-nav-start={rowIdx + at === 0 ? '' : undefined}
                    variant="secondary"
                    size="md"
                    onClick={() => typeChar(key)}
                    className="min-h-12 min-w-0 px-0"
                  >
                    {label}
                  </Button>
                );
              })}
            </div>
          ))}

          <div className="mt-1 flex items-center gap-2 *:min-h-12">
            <Button variant={shift ? 'primary' : 'secondary'} size="md" onClick={() => setShift((s) => !s)}>
              {t('osk.shift')}
            </Button>
            <Button variant="secondary" size="md" onClick={() => typeChar(' ')} className="flex-1">
              {t('osk.space')}
            </Button>
            <Button variant="secondary" size="md" onClick={backspace}>
              {t('osk.backspace')}
            </Button>
            <Button variant="secondary" size="md" onClick={() => typeChar(ZERO_KEY)}>
              {ZERO_KEY}
            </Button>
            <Button variant="primary" size="md" onClick={onClose}>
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
  // A dialog holds the focus within it, so the keyboard for a field of one has to be in there too.
  return createPortal(
    <KeyboardPanel key={target.name || target.id || 'osk'} target={target} onClose={closeOsk} />,
    target.closest('[role="dialog"]') ?? document.body,
  );
}
