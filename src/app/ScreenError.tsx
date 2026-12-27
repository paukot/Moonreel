// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useRouteError } from 'react-router';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { ScreenHeading } from '../components/ScreenHeading';
import { Button } from '../components/ui/Button';
import { ReportError } from '../features/diagnostics/ReportError';
import { errorText } from './errorText';

/** What a screen shows in its own place when it failed, so that the rest stays usable. */
export function ScreenError() {
  const { t } = useTranslation(['common', 'errors']);
  const error = useRouteError();
  const failure = toIpcError(error);
  const { title, body } = errorText(failure);

  useEffect(() => {
    commands.app_log('error', `screen failed: ${String(error)}`).catch(() => undefined);
  }, [error]);

  return (
    <div role="alert" className="flex max-w-prose flex-col items-start gap-4">
      <ScreenHeading>{title}</ScreenHeading>
      <p className="text-text-secondary">{body}</p>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => window.location.reload()}>{t('reload')}</Button>
        <ReportError code={failure.code} />
      </div>
    </div>
  );
}
