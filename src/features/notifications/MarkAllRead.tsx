// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { useBootstrap } from '../../app/queries';
import { Button } from '../../components/ui/Button';
import { useFocusAfter } from '../../components/useHeldFocus';
import { markRead } from './queries';

/** Is there while something is unread, and hands its focus on to the first row of the list. */
export function MarkAllRead({ list }: { /** Its id. */ list: string }) {
  const { t } = useTranslation('nav');
  const unread = useBootstrap().data?.unread_notifications ?? 0;
  const holding = useFocusAfter(() => document.querySelector<HTMLElement>(`#${list} button`));
  if (unread === 0) return null;
  return (
    <span {...holding}>
      <Button variant="ghost" onClick={() => markRead()}>
        {t('notifications.mark_all')}
      </Button>
    </span>
  );
}
