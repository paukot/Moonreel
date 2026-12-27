// SPDX-License-Identifier: GPL-3.0-or-later
import { Copy } from 'lucide-react';
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from './ui/Button';
import { showToast } from './ui/toasts';

/** The package command that installs a missing program, selected whole with one press or copied. */
export function InstallCommand({ command, family }: { command: string; family?: string | number }) {
  const { t } = useTranslation('player');
  const id = useId();
  const copy = () =>
    navigator.clipboard.writeText(command).then(
      () => showToast({ level: 'success', message: t('install.copied') }),
      () => showToast({ level: 'danger', message: t('install.copy_failed') }),
    );

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <p className="text-caption wrap-anywhere text-text-secondary">
        {t('install.with')}{' '}
        <code id={id} className="text-text select-all">
          {command}
        </code>
        {family === 'fedora' && <span className="block">{t('install.fedora')}</span>}
      </p>
      {/* Where a page has two, the description tells them apart. */}
      <Button variant="ghost" icon={<Copy />} aria-describedby={id} onClick={() => void copy()}>
        {t('install.copy')}
      </Button>
    </div>
  );
}
