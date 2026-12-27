// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { useBackends } from '../../app/queries';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { LoadError } from '../../components/LoadError';
import { SettingGroup } from '../../components/SettingGroup';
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
  const error = useHeldError(backends);
  // The box with Retry goes once the players are there, and the page's title has the focus then.
  const holding = useFocusAfter(() => document.getElementById('settings-page'));
  if (backends.data) {
    return (
      <SettingGroup title={t('players.found')}>
        {backends.data.map((one) => (
          <li key={one.backend} className="flex flex-wrap gap-x-4 px-4 py-2 wrap-anywhere">
            <span className="min-w-32 text-label">{playerName(one.backend, custom)}</span>
            <span className="min-w-0 grow basis-48 text-text-secondary">{one.path ?? t('players.missing')}</span>
            {one.version && (
              <span className="text-numeric text-text-secondary">{t('players.version', { version: one.version })}</span>
            )}
          </li>
        ))}
      </SettingGroup>
    );
  }
  return (
    <section aria-labelledby="players-found" className="flex flex-col gap-2" {...holding}>
      <h3 id="players-found" className="text-heading">
        {t('players.found')}
      </h3>
      {error ? (
        <LoadError error={error} busy={backends.isFetching} onAction={() => void backends.refetch()} />
      ) : (
        // As tall as the four that are listed, so that the settings below stay where they are.
        <Skeleton className="h-36 w-full rounded-lg" />
      )}
    </section>
  );
}

export function PlayersPage() {
  const { t } = useTranslation(['settings', 'common']);
  return (
    <>
      <Found />
      <SettingGroup title={t('common:backend.mpv')} note={t('players.later')}>
        <PathRow setting="players.mpv_path" backend="mpv" label={t('players.mpv')} />
        <SwitchRow setting="players.mpv_flatpak" label={t('players.flatpak.label')} help={t('players.flatpak.also')} />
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
      </SettingGroup>
      <SettingGroup title={t('players.keys.title')} note={t('players.keys.help')}>
        <TextRow
          setting="players.mpv_key_skip"
          label={t('players.key_skip.label')}
          refusal={t('players.keys.refused')}
        />
        <TextRow
          setting="players.mpv_key_next"
          label={t('players.key_next.label')}
          refusal={t('players.keys.refused')}
        />
        <TextRow
          setting="players.mpv_key_cancel_next"
          label={t('players.key_cancel.label')}
          refusal={t('players.keys.refused')}
        />
      </SettingGroup>
      <SettingGroup title={t('players.other')} note={t('players.later')}>
        <PathRow setting="players.vlc_path" backend="vlc" label={t('players.vlc')} />
        <PathRow setting="players.syncplay_path" backend="syncplay" label={t('players.syncplay')} />
      </SettingGroup>
      <SettingGroup title={t('players.own')}>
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
      </SettingGroup>
    </>
  );
}
