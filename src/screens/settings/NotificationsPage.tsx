// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Notifications: what Moonreel tells about through the system.
import { useTranslation } from 'react-i18next';
import { SwitchRow } from './rows';

export function NotificationsPage() {
  const { t } = useTranslation('settings');
  return (
    <ul className="flex flex-col gap-2">
      <SwitchRow setting="notifications.download_finished" label={t('notifications.download_finished')} />
    </ul>
  );
}
