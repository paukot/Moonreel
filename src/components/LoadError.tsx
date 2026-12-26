// SPDX-License-Identifier: GPL-3.0-or-later
import { CircleAlert } from 'lucide-react';
import type { Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { Button } from './ui/Button';

/** Why something could not be loaded, in the place where it would be (docs/10). */
export function LoadError({
  error,
  action,
  onAction,
  busy,
  buttonRef,
}: {
  error: unknown;
  /** The words of the button, "Retry" unless the error asks for something else. */
  action?: string;
  /** Left out where there is nothing to do about it. */
  onAction?: () => void;
  /** While what the button asked for is under way. */
  busy?: boolean;
  buttonRef?: Ref<HTMLButtonElement>;
}) {
  const { t } = useTranslation(['common', 'errors']);
  const { title, body, code } = errorText(toIpcError(error));

  return (
    <div role="alert" className="flex flex-col items-start gap-2 rounded-md bg-surface-2 p-4 wrap-anywhere">
      <p className="flex items-center gap-2 text-title">
        <CircleAlert className="text-danger" />
        {title}
      </p>
      <p className="max-w-prose text-text-secondary">{body}</p>
      {code && <p className="text-caption text-text-muted">{code}</p>}
      {onAction && (
        <Button ref={buttonRef} loading={busy} onClick={onAction}>
          {action ?? t('retry')}
        </Button>
      )}
    </div>
  );
}
