// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { useBackends } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { Skeleton } from '../../components/ui/Skeleton';
import { playerName } from '../../features/player/names';
import { ArgumentsRow } from './ArgumentsRow';
import { PathRow } from './PathRow';
import { SwitchRow, TextRow } from './rows';
import { usePageSettings } from './useSetting';

/** What could play here, with where it is. */
function Found() {
  const { t } = useTranslation('settings');
  const backends = useBackends();
  const custom = usePageSettings()['players.custom_name'];
  return (
    <section aria-labelledby="players-found" className="flex flex-col gap-2">
      <h3 id="players-found" className="text-heading">
        {t('players.found')}
      </h3>
      {backends.isPending && <Skeleton className="h-24 w-full rounded-lg" />}
      {backends.isError && (
        <LoadError error={backends.error} busy={backends.isFetching} onAction={() => void backends.refetch()} />
      )}
      {backends.data && (
        <ul className="flex flex-col gap-1">
          {backends.data.map((one) => (
            <li key={one.backend} className="flex flex-wrap gap-x-4 rounded-md px-4 py-2 wrap-anywhere">
              <span className="min-w-32 text-label">{playerName(one.backend, custom)}</span>
              <span className="min-w-0 grow basis-48 text-text-secondary">{one.path ?? t('players.missing')}</span>
              {one.version && (
                <span className="text-numeric text-text-secondary">
                  {t('players.version', { version: one.version })}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function PlayersPage() {
  const { t } = useTranslation('settings');
  return (
    <>
      <Found />
      <ul className="flex flex-col gap-2">
        <PathRow setting="players.mpv_path" backend="mpv" label={t('players.mpv')} />
        <SwitchRow setting="players.mpv_flatpak" label={t('players.flatpak.label')} help={t('players.flatpak.help')} />
        <ArgumentsRow
          setting="players.mpv_extra_args"
          label={t('players.args.label')}
          help={t('players.args.help')}
          refusal={t('players.args.refused')}
          add={t('players.args.add')}
          field={(index) => t('players.args.field', { number: index + 1 })}
          remove={(index) => t('players.args.remove', { number: index + 1 })}
          written={(fields) => fields.filter((field) => field !== '')}
        />
        <TextRow
          setting="players.mpv_key_skip"
          label={t('players.key_skip.label')}
          help={t('players.keys.help')}
          refusal={t('players.keys.refused')}
        />
        <TextRow
          setting="players.mpv_key_next"
          label={t('players.key_next.label')}
          help={t('players.keys.help')}
          refusal={t('players.keys.refused')}
        />
        <TextRow
          setting="players.mpv_key_cancel_next"
          label={t('players.key_cancel.label')}
          help={t('players.keys.help')}
          refusal={t('players.keys.refused')}
        />
        <PathRow setting="players.vlc_path" backend="vlc" label={t('players.vlc')} />
        <PathRow setting="players.syncplay_path" backend="syncplay" label={t('players.syncplay')} />
        <TextRow setting="players.custom_name" label={t('players.name.label')} help={t('players.name.help')} />
        <ArgumentsRow
          setting="players.custom_command"
          label={t('players.command.label')}
          help={t('players.command.help')}
          refusal={t('players.command.refused')}
          add={t('players.command.add')}
          field={(index) => (index ? t('players.command.field', { number: index }) : t('players.command.program'))}
          // Each button names the field beside it.
          remove={(index) =>
            index ? t('players.command.remove', { number: index }) : t('players.command.remove_program')
          }
          // An argument left empty at the end is none. One before it may be meant.
          written={(fields) => fields.slice(0, fields.findLastIndex((field) => field !== '') + 1)}
        />
      </ul>
    </>
  );
}
