// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';

/** The package command that installs a missing program, selected whole with one press. */
export function InstallCommand({ command, family }: { command: string; family?: string | number }) {
  const { t } = useTranslation('player');
  return (
    <p className="text-caption wrap-anywhere text-text-secondary">
      {t('install.with')} <code className="text-text select-all">{command}</code>
      {family === 'fedora' && <span className="block">{t('install.fedora')}</span>}
    </p>
  );
}
