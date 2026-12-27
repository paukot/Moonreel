// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import type { Backend } from '../../api/bindings/Backend';
import { useBackends } from '../../app/queries';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { Select } from '../../components/ui/Select';
import { QUALITY_HEIGHTS } from '../../features/downloads/words';
import { playerName } from '../../features/player/names';
import { SPEEDS } from '../../features/player/speeds';
import { percent } from './percent';
import { SelectRow, SliderRow, SwitchRow } from './rows';
import { usePageSettings, useSetting } from './useSetting';

/** The player a play uses. Only one that can be used here can be chosen. */
function PlayerRow() {
  const { t } = useTranslation('settings');
  const backends = useBackends().data;
  const custom = usePageSettings()['players.custom_name'];
  const { value, write, error } = useSetting('playback.default_backend');
  const name = (backend: Backend) => playerName(backend, custom);
  const chosen = backends?.find((one) => one.backend === value);
  const used = backends?.find((one) => one.used);
  let help = t('playback.player.help');
  if (backends && !used) help = t('playback.player.none');
  else if (used && !chosen?.available) {
    help = t('playback.player.missing', { player: name(value), used: name(used.backend) });
  }
  const options = (backends ?? []).map((one) => ({
    value: one.backend,
    label: name(one.backend),
    disabled: !one.available,
  }));
  // One that this build does not list is still shown as what is chosen.
  if (!options.some((option) => option.value === value)) {
    options.push({ value, label: name(value), disabled: true });
  }
  return (
    <SettingRow label={t('playback.player.label')} help={help} error={error}>
      {(tied) => <Select {...tied} value={value} options={options} onChange={write} />}
    </SettingRow>
  );
}

export function PlaybackPage() {
  const { t } = useTranslation(['settings', 'show', 'player']);
  const speed = usePageSettings()['playback.speed'];
  // One that was remembered from a player's own window need not be among the offered ones.
  const speeds = SPEEDS.includes(speed) ? SPEEDS : [...SPEEDS, speed].sort((a, b) => a - b);
  return (
    <>
      <SettingGroup title={t('playback.video')} note={t('playback.later')}>
        <PlayerRow />
        <SelectRow
          setting="playback.quality"
          label={t('playback.quality.label')}
          help={t('playback.quality.help')}
          options={[
            { value: 'best', label: t('playback.quality.best') },
            ...QUALITY_HEIGHTS.map((height) => ({ value: height, label: t('playback.quality.height', { height }) })),
            { value: 'worst', label: t('playback.quality.worst') },
          ]}
        />
        <SelectRow
          setting="playback.speed"
          label={t('playback.speed.label')}
          options={speeds.map((one) => ({ value: one, label: t('player:more.times', { speed: one }) }))}
        />
        <SliderRow
          setting="playback.volume"
          label={t('playback.volume.label')}
          min={0}
          max={100}
          format={(value) => percent(value / 100)}
        />
        <SwitchRow setting="playback.subtitles" label={t('playback.subtitles.label')} />
        <SliderRow
          setting="playback.subtitle_scale"
          label={t('playback.subtitle_size.label')}
          help={t('playback.subtitle_size.help')}
          min={0.5}
          max={2}
          step={0.25}
          format={percent}
        />
      </SettingGroup>
      <SettingGroup title={t('playback.progress')}>
        <SelectRow
          setting="playback.mode"
          label={t('playback.mode.label')}
          options={[
            { value: 'sub', label: t('show:sub') },
            { value: 'dub', label: t('show:dub') },
          ]}
        />
        <SelectRow
          setting="playback.resume"
          label={t('playback.resume.label')}
          help={t('playback.resume.help')}
          options={[
            { value: 'ask', label: t('playback.resume.ask') },
            { value: 'always', label: t('playback.resume.always') },
            { value: 'never', label: t('playback.resume.never') },
          ]}
        />
        <SliderRow
          setting="playback.watched_threshold"
          label={t('playback.threshold.label')}
          help={t('playback.threshold.help')}
          min={50}
          max={95}
          format={(value) => percent(value / 100)}
        />
        <SwitchRow
          setting="playback.remember_speed"
          label={t('playback.remember_speed.label')}
          help={t('playback.remember_speed.help')}
        />
      </SettingGroup>
      <SettingGroup title={t('playback.next_episode')}>
        <SwitchRow
          setting="playback.auto_next"
          label={t('playback.auto_next.label')}
          help={t('playback.auto_next.help')}
        />
        <SliderRow
          setting="playback.auto_next_seconds"
          label={t('playback.countdown.label')}
          min={0}
          max={30}
          format={(count) => (count ? t('playback.countdown.seconds', { count }) : t('playback.countdown.none'))}
        />
      </SettingGroup>
      <SettingGroup title={t('playback.skipping')}>
        <SwitchRow setting="playback.auto_skip_intro" label={t('playback.skip_intro.label')} />
        <SwitchRow setting="playback.auto_skip_outro" label={t('playback.skip_outro.label')} />
        <SwitchRow setting="playback.auto_skip_recap" label={t('playback.skip_recap.label')} />
        <SwitchRow
          setting="playback.skip_times"
          label={t('playback.skip_times.label')}
          help={t('playback.skip_times.help')}
        />
      </SettingGroup>
    </>
  );
}
