// SPDX-License-Identifier: GPL-3.0-or-later
// What the page says when the window was asked to close and the host kept it (docs/02, Window
// and OS behaviour). The host decides; this asks, and tells it the answer.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { CloseChoice } from '../../api/bindings/CloseChoice';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { settingsQuery } from '../../app/queries';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { Dialog } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { downloadsQuery } from './queries';

interface Asked {
  withPlayer: boolean;
  hasTray: boolean;
  open: boolean;
  remember: boolean;
}

export function CloseQuestion() {
  const { t } = useTranslation(['downloads', 'common']);
  const client = useQueryClient();
  const [asked, setAsked] = useState<Asked>();
  const [noTray, setNoTray] = useState(0);
  const { data: queue } = useQuery({ ...downloadsQuery, select: (list) => list.queue });
  const left = queue ? queue.active + queue.waiting : undefined;

  useEffect(() => {
    const listening = onHostEvent('moonreel://app/close-requested', (request) => {
      if (request.kind === 'no_tray') setNoTray((count) => count + 1);
      else if (request.kind === 'withdrawn') setAsked((before) => before && { ...before, open: false });
      else if (request.kind === 'reword')
        setAsked((before) => before && { ...before, withPlayer: request.with_player });
      else setAsked({ withPlayer: request.with_player, hasTray: request.has_tray, open: true, remember: false });
    });
    listening.catch((error: unknown) =>
      commands.app_log('warn', `close requests not heard: ${String(error)}`).catch(() => undefined),
    );
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    if (noTray) showToast({ level: 'info', message: t('close.no_tray') });
  }, [noTray, t]);

  // Nothing is left to decide about, and the host has forgotten that it asked.
  const goesOn = !queue || queue.active > 0 || (queue.waiting > 0 && !queue.paused);
  if (asked?.open && !goesOn) setAsked({ ...asked, open: false });

  if (!asked) return null;
  const keeping = asked.hasTray ? 'close.hint' : 'close.hint_no_tray';

  const answer = async (choice: CloseChoice) => {
    setAsked({ ...asked, open: false });
    if (asked.remember && choice !== 'cancel') {
      // Stored first: the answer may end the app.
      try {
        await commands.settings_set('downloads.on_close', choice === 'keep' ? 'continue' : 'pause');
        void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
      } catch (thrown) {
        const { title, body } = errorText(toIpcError(thrown));
        showToast({ level: 'danger', title, message: body });
      }
    }
    await commands.app_close_answer(choice);
  };
  const press = (choice: CloseChoice) => void answer(choice);

  return (
    <Dialog
      open={asked.open}
      onOpenChange={(open) => {
        if (!open) press('cancel');
      }}
      title={t('close.title')}
      actions={
        <>
          <Button onClick={() => press('cancel')}>{t('common:cancel')}</Button>
          <Button onClick={() => press('pause')}>{t(asked.withPlayer ? 'close.pause_player' : 'close.pause')}</Button>
          <Button variant="primary" onClick={() => press('keep')}>
            {t('close.keep')}
          </Button>
        </>
      }
    >
      {left !== undefined && <p>{t('close.body', { count: left })}</p>}
      {/* The words change under an open question, and only a live region says so. */}
      <p role="status" className="mt-2 text-text-secondary">
        {t(asked.withPlayer ? 'close.player_hint' : keeping)}
      </p>
      <div className="mt-3">
        <Checkbox
          label={t('close.remember')}
          checked={asked.remember}
          onChange={(remember) => setAsked({ ...asked, remember })}
        />
      </div>
    </Dialog>
  );
}
