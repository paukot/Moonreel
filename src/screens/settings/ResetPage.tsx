// SPDX-License-Identifier: GPL-3.0-or-later
// "Reset this page": its own settings go back to the defaults, and nothing else.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Page } from '../../api/bindings/Page';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { readAgain, usePageSettings, WRITES } from './useSetting';

/** Whether a reset of the page loses something that is hard to type or to find again. */
function useLoses(page: Page): boolean {
  const settings = usePageSettings();
  // Where downloads go and what they are called: the page cannot tell the defaults apart.
  if (page === 'downloads') return true;
  if (page === 'engine') return settings['engine.curl_impersonate_path'] !== '';
  if (page === 'advanced') return settings['network.proxy'] !== '';
  return (
    page === 'players' &&
    (settings['players.mpv_extra_args'].length > 0 ||
      settings['players.custom_command'].length > 0 ||
      Boolean(settings['players.mpv_path'] || settings['players.vlc_path'] || settings['players.syncplay_path']))
  );
}

/** What is lost, on the pages that ask. */
const LOST = {
  players: 'reset.players',
  downloads: 'reset.downloads',
  engine: 'reset.engine',
  advanced: 'reset.advanced',
} as const;
const asks = (page: Page): page is keyof typeof LOST => page in LOST;

export function ResetPage({ page, onReset }: { page: Page; onReset: () => void }) {
  const { t } = useTranslation(['settings', 'common', 'errors']);
  const client = useQueryClient();
  const button = useRef<HTMLButtonElement>(null);
  const [asking, setAsking] = useState(false);
  const loses = useLoses(page);
  const reset = useMutation({
    mutationFn: () => commands.settings_reset(page),
    // After the writes that are still on their way.
    scope: WRITES,
    onSuccess: async () => {
      // Whatever a page can change that the host fills in.
      await readAgain(client, ['players.mpv_path', 'library.continue_days', 'ui.title_language']);
      setAsking(false);
      // The page is drawn anew, without what was typed or refused.
      onReset();
    },
    onError: (error) => {
      setAsking(false);
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    },
  });

  return (
    <>
      <Button
        ref={button}
        variant="ghost"
        loading={reset.isPending && !asking}
        onClick={() => (loses ? setAsking(true) : reset.mutate())}
      >
        {t('reset.open')}
      </Button>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={t('reset.title')}
        busy={reset.isPending}
        returnFocus={() => button.current}
        actions={
          <>
            <DialogClose render={<Button disabled={reset.isPending} />}>{t('common:cancel')}</DialogClose>
            <Button variant="danger" loading={reset.isPending} onClick={() => reset.mutate()}>
              {t('reset.confirm')}
            </Button>
          </>
        }
      >
        {asks(page) && <p>{t(LOST[page])}</p>}
      </Dialog>
    </>
  );
}
