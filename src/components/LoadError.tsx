// SPDX-License-Identifier: GPL-3.0-or-later
import { CircleAlert } from 'lucide-react';
import { useLayoutEffect, useRef, type Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { ReportError } from '../features/diagnostics/ReportError';
import { OpenTools } from '../features/setup/OpenTools';
import { Button } from './ui/Button';

/**
 * What takes the focus from the button once the box is gone: what it is shown in, or the title of the screen.
 */
const after = (box: Element) =>
  box.closest<HTMLElement>('[role="dialog"]') ??
  document.getElementById('settings-page') ??
  document.querySelector('h1');

/**
 * Why something could not be loaded, in the place where it would be (docs/10). Retry goes with the
 * box once there is something in its place, and hands on the focus it had.
 */
export function LoadError({
  error,
  action,
  onAction,
  busy,
  buttonRef,
  onLeave,
}: {
  error: unknown;
  /** The words of the button, "Retry" unless the error asks for something else. */
  action?: string;
  /** Left out where there is nothing to do about it. */
  onAction?: () => void;
  /** While what the button asked for is under way. */
  busy?: boolean;
  buttonRef?: Ref<HTMLButtonElement>;
  /** Closes what this is shown in, on the way to where the error can be mended. */
  onLeave?: () => void;
}) {
  const { t } = useTranslation(['common', 'errors']);
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const shown = box.current;
    return () => {
      if (!shown?.contains(document.activeElement)) return;
      const next = after(shown);
      // Not before it is gone, and only if nobody else has given the focus to something by then.
      queueMicrotask(() => {
        if (document.activeElement === document.body) next?.focus({ preventScroll: true });
      });
    };
  }, []);
  const failure = toIpcError(error);
  const { title, body, code } = errorText(failure);

  return (
    <div ref={box} role="alert" className="flex flex-col items-start gap-2 rounded-lg bg-surface-2 p-4 wrap-anywhere">
      <p className="flex items-center gap-2 text-title">
        <CircleAlert className="text-danger" />
        {title}
      </p>
      <p className="max-w-prose text-text-secondary">{body}</p>
      {code && <p className="text-caption text-text-muted">{code}</p>}
      <div className="flex flex-wrap gap-2 empty:hidden">
        {onAction && (
          <Button ref={buttonRef} loading={busy} onClick={onAction}>
            {action ?? t('retry')}
          </Button>
        )}
        <OpenTools error={failure} onLeave={onLeave} />
        <ReportError code={failure.code} />
      </div>
    </div>
  );
}
