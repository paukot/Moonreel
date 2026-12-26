// SPDX-License-Identifier: GPL-3.0-or-later
import i18next from 'i18next';
import { useEffect } from 'react';
import { commands } from '../api/commands';
import { chooseLanguage, hostStrings } from './i18n';

/** Follows `ui.language`, and gives the host its texts in the same language. */
export function useLanguage(setting: string | undefined): void {
  useEffect(() => {
    if (setting === undefined) return;
    const apply = async () => {
      await i18next.changeLanguage(chooseLanguage(setting, navigator.languages));
      await commands.app_set_host_strings(hostStrings());
    };
    // The host goes on with the last texts it got.
    apply().catch((error: unknown) =>
      commands.app_log('warn', `host strings not sent: ${String(error)}`).catch(() => undefined),
    );
  }, [setting]);
}
