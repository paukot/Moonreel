// SPDX-License-Identifier: GPL-3.0-or-later
// What every step of the setup has: its heading, which takes the focus, its buttons, and the
// way back, which Escape takes too.
import { useEffect, useRef, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { keyIsTaken, layerIsOpen } from '../../app/useShortcuts';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { useFocusAfter } from '../../components/useHeldFocus';

export function StepFrame({
  title,
  mark,
  focus,
  onBack,
  backDisabled,
  actions,
  children,
}: {
  title: string;
  mark?: ReactNode;
  /** The element that takes the focus in place of the heading, where the step was entered for it. */
  focus?: string;
  onBack?: () => void;
  backDisabled?: boolean;
  /** The buttons that lead on, the main one last. */
  actions?: ReactNode;
  children?: ReactNode;
}) {
  const { t } = useTranslation('setup');
  const frame = useRef<HTMLDivElement>(null);
  const lead = useRef<HTMLDivElement>(null);
  // A button or a box that had the focus goes once it is done with. The main button takes it,
  // and where that cannot be pressed the heading.
  const holding = useFocusAfter(() => {
    const main = Array.from(lead.current?.querySelectorAll('button') ?? []).at(-1);
    return main && !main.disabled ? main : frame.current?.querySelector('h1');
  });
  const first = useRef(focus);
  // A step is no address of its own, which is what the focus on a heading follows elsewhere.
  useEffect(() => {
    const asked = first.current && document.getElementById(first.current);
    (asked || frame.current?.querySelector('h1'))?.focus();
  }, []);
  useEffect(() => {
    if (!onBack || backDisabled) return;
    const onKey = (event: KeyboardEvent) => {
      // A list or a dialog that is open closes first.
      if (event.key !== 'Escape' || keyIsTaken(event) || layerIsOpen()) return;
      event.preventDefault();
      onBack();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onBack, backDisabled]);

  return (
    <div ref={frame} className="flex flex-col gap-6" {...holding}>
      <div className="flex items-center gap-4">
        {mark}
        <ScreenHeading>{title}</ScreenHeading>
      </div>
      {children}
      <div
        className="flex flex-wrap items-center justify-between gap-2"
        // The next step has a button where this one had one: the second click of a double one
        // was meant for the step before.
        onClickCapture={(event) => {
          if (event.detail > 1) event.stopPropagation();
        }}
      >
        <div>
          {onBack && (
            <Button variant="ghost" disabled={backDisabled} onClick={onBack}>
              {t('back')}
            </Button>
          )}
        </div>
        <div ref={lead} className="flex flex-wrap items-center justify-end gap-2">
          {actions}
        </div>
      </div>
    </div>
  );
}
