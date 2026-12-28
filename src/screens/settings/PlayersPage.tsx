// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Players: detected backends with re-scan, in-window libmpv config,
// external mpv, keybindings, VLC, Syncplay, and custom player (docs/09-settings.md).
import { Check, CircleAlert, RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useBackends } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { SettingGroup } from '../../components/SettingGroup';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { playerName } from '../../features/player/names';
import { ArgumentsRow } from './ArgumentsRow';
import { PathRow } from './PathRow';
import { SwitchRow, TextRow } from './rows';
import { usePageSettings } from './useSetting';

/** What could play here, with status pills and a Re-scan action. */
function Found() {
  const { t } = useTranslation('settings');
  const backends = useBackends();
  const custom = usePageSettings()['players.custom_name'];
  const error = useHeldError(backends);
  const holding = useFocusAfter(() => document.getElementById('settings-page'));

  if (backends.data) {
    return (
      <SettingGroup
        title={t('players.found')}
        action={
          <Button
            variant="ghost"
            icon={<RefreshCw />}
            loading={backends.isFetching}
            onClick={() => void backends.refetch()}
          >
            {t('players.rescan')}
          </Button>
        }
      >
        {backends.data.map((one) => (
          <li key={one.backend} className="flex flex-wrap items-center gap-x-4 gap-y-1 px-5 py-3 wrap-anywhere">
            <span className="min-w-32 text-body font-medium text-text">{playerName(one.backend, custom)}</span>
            <span className="min-w-0 grow basis-48 text-caption text-text-secondary">
              {one.path ?? t('players.missing')}
            </span>
            {one.version && (
              <span className="text-numeric text-caption text-text-secondary">
                {t('players.version', { version: one.version })}
              </span>
            )}
            <Badge
              icon={one.available ? <Check /> : <CircleAlert />}
              className={one.available ? 'text-accent' : 'text-text-muted'}
            >
              {t(one.available ? 'players.ready' : 'players.missing')}
            </Badge>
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
        <Skeleton className="h-40 w-full rounded-xl" />
      )}
    </section>
  );
}

export function PlayersPage() {
  const { t } = useTranslation(['settings', 'common']);
  const disabledReason = usePageSettings()['playback.embedded_disabled_reason'];

  return (
    <>
      <Found />

      <SettingGroup title={t('players.embedded.title')} note={t('players.later')}>
        {disabledReason && (
          <li className="flex items-start gap-2.5 bg-danger/10 px-5 py-3.5 text-caption text-danger">
            <CircleAlert className="mt-0.5 size-4 shrink-0" />
            <span>{t('players.embedded.disabled', { reason: disabledReason })}</span>
          </li>
        )}
        <SwitchRow
          setting="playback.embedded_load_mpv_conf"
          label={t('players.embedded.load_conf.label')}
          help={t('players.embedded.load_conf.help')}
        />
      </SettingGroup>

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
          remove={(index) =>
            index ? t('players.command.remove', { number: index }) : t('players.command.remove_program')
          }
          written={(fields) => fields.slice(0, fields.findLastIndex((field) => field !== '') + 1)}
        />
      </SettingGroup>
    </>
  );
}
