// SPDX-License-Identifier: GPL-3.0-or-later
// The program of a player: what is chosen, and the dialog that chooses it. The dialog is
// opened by the host, so that no path comes from the page (G41).
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { Backend } from '../../api/bindings/Backend';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBackends } from '../../app/queries';
import { SettingRow } from '../../components/SettingRow';
import { Button } from '../../components/ui/Button';
import { readAgain, usePageSettings, useSetting, useToastOnceGone } from './useSetting';

export function PathRow({
  setting,
  backend,
  label,
}: {
  setting: 'players.mpv_path' | 'players.vlc_path' | 'players.syncplay_path';
  backend: Backend;
  label: string;
}) {
  const { t } = useTranslation(['settings', 'errors']);
  const client = useQueryClient();
  const backends = useBackends();
  const flatpak = usePageSettings()['players.mpv_flatpak'];
  const { value, write, error: clearError, forget } = useSetting(setting);
  const chooseButton = useRef<HTMLButtonElement>(null);
  const chooseId = useId();
  const tellOnceGone = useToastOnceGone();
  // Not one of the writes that wait for each other: the dialog is open for as long as the user
  // likes, and nothing else would be written meanwhile.
  const choose = useMutation({
    mutationFn: () => commands.settings_choose_path(setting),
    onError: tellOnceGone,
    onSettled: () => readAgain(client, [setting]),
  });
  const info = backends.data?.find((one) => one.backend === backend);
  // The Flatpak is found by `flatpak` itself, which says nothing about a chosen file.
  const inSandbox = backend === 'mpv' && flatpak;
  const gone = value !== '' && !inSandbox && !backends.isFetching && info !== undefined && info.path !== value;

  let error = clearError;
  if (choose.error) {
    const failure = toIpcError(choose.error);
    error = failure.code === 'app.setting_invalid' ? t('players.path.refused') : errorText(failure).body;
  }
  let help = value ? t('players.path.chosen', { path: value }) : t('players.path.help');
  if (gone) help = t('players.path.gone', { path: value });

  return (
    <SettingRow label={label} help={help} error={error}>
      {(tied) => (
        <div className="flex flex-wrap gap-2">
          <Button
            ref={chooseButton}
            id={chooseId}
            // Named by what it does and which program it does it for. Not by the row's label,
            // a click on which would open the dialog.
            aria-labelledby={`${chooseId} ${tied['aria-labelledby']}`}
            aria-describedby={tied['aria-describedby']}
            loading={choose.isPending}
            onClick={() => {
              forget();
              choose.mutate();
            }}
          >
            {t('players.path.choose')}
          </Button>
          {value !== '' && (
            <Button
              variant="ghost"
              aria-describedby={tied['aria-labelledby']}
              // What the dialog that is open answers with would not be heard after it.
              disabled={choose.isPending}
              onClick={() => {
                choose.reset();
                write('');
                // This button goes, and the focus must not go with it.
                chooseButton.current?.focus();
              }}
            >
              {t('players.path.clear')}
            </Button>
          )}
        </div>
      )}
    </SettingRow>
  );
}
