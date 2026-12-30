// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Playback: default player, hardware decoding, subtitles, progress, seeking,
// auto-next, and AniSkip (docs/09-settings.md).
import { useTranslation } from 'react-i18next';
import type { Backend } from '../../api/bindings/Backend';
import { useBackends } from '../../app/queries';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { Select } from '../../components/ui/Select';
import { cn } from '../../components/ui/cn';
import { playerName } from '../../features/player/names';
import { SPEEDS } from '../../features/player/speeds';
import { percent } from './percent';
import { SelectRow, SliderRow, SwitchRow } from './rows';
import { usePageSettings, useSetting } from './useSetting';

const SUBTITLE_PRESETS = [
  { value: '#FFFFFF', labelKey: 'playback.subtitle_color.white', swatch: 'bg-[#FFFFFF]' },
  { value: '#FFE4B5', labelKey: 'playback.subtitle_color.warm', swatch: 'bg-[#FFE4B5]' },
  { value: '#FACC15', labelKey: 'playback.subtitle_color.yellow', swatch: 'bg-[#FACC15]' },
  { value: '#67E8F9', labelKey: 'playback.subtitle_color.cyan', swatch: 'bg-[#67E8F9]' },
] as const;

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
  if (!options.some((option) => option.value === value)) {
    options.push({ value, label: name(value), disabled: true });
  }
  return (
    <SettingRow label={t('playback.player.label')} help={help} error={error}>
      {(tied) => <Select {...tied} value={value} options={options} onChange={write} />}
    </SettingRow>
  );
}

function SubtitleColorRow() {
  const { t } = useTranslation('settings');
  const { value, write, error } = useSetting('playback.subtitle_color');
  const activeIndex = Math.max(
    0,
    SUBTITLE_PRESETS.findIndex((preset) => value.toUpperCase() === preset.value),
  );
  return (
    <SettingRow label={t('playback.subtitle_color.label')} help={t('playback.subtitle_color.help')} error={error}>
      {() => (
        <div role="radiogroup" aria-label={t('playback.subtitle_color.label')} className="flex items-center gap-2">
          {SUBTITLE_PRESETS.map((preset, idx) => {
            const active = idx === activeIndex;
            return (
              <button
                key={preset.value}
                type="button"
                role="radio"
                tabIndex={active ? 0 : -1}
                aria-checked={active}
                aria-label={t(preset.labelKey)}
                onClick={() => write(preset.value)}
                onKeyDown={(event) => {
                  const step =
                    event.key === 'ArrowRight' || event.key === 'ArrowDown'
                      ? 1
                      : event.key === 'ArrowLeft' || event.key === 'ArrowUp'
                        ? -1
                        : 0;
                  if (step === 0) return;
                  event.preventDefault();
                  const nextIdx = (idx + step + SUBTITLE_PRESETS.length) % SUBTITLE_PRESETS.length;
                  const next = SUBTITLE_PRESETS[nextIdx];
                  if (next) {
                    write(next.value);
                    const buttons =
                      event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>('[role="radio"]');
                    buttons?.[nextIdx]?.focus();
                  }
                }}
                className={cn(
                  'size-9 rounded-full border-2 transition-transform duration-(--duration-fast) controller:size-12',
                  preset.swatch,
                  active ? 'scale-110 border-accent ring-2 ring-accent/40' : 'border-border hover:scale-105',
                )}
              />
            );
          })}
        </div>
      )}
    </SettingRow>
  );
}

export function PlaybackPage() {
  const { t } = useTranslation(['settings', 'player']);
  const settings = usePageSettings();
  const speed = settings['playback.speed'];
  const speeds = SPEEDS.includes(speed) ? SPEEDS : [...SPEEDS, speed].sort((a, b) => a - b);

  return (
    <>
      <SettingGroup title={t('playback.video')} note={t('playback.later')}>
        <PlayerRow />
        <SelectRow
          setting="playback.hardware_decoding"
          label={t('playback.hwdec.label')}
          help={t('playback.hwdec.help')}
          options={[
            { value: 'auto', label: t('playback.hwdec.auto') },
            { value: 'off', label: t('playback.hwdec.off') },
          ]}
        />
        <SwitchRow
          setting="playback.pause_on_minimise"
          label={t('playback.pause_minimise.label')}
          help={t('playback.pause_minimise.help')}
        />
        <SliderRow
          setting="playback.volume"
          label={t('playback.volume.label')}
          min={0}
          max={100}
          format={(value) => percent(value / 100)}
        />
        <SelectRow
          setting="playback.speed"
          label={t('playback.speed.label')}
          options={speeds.map((one) => ({ value: one, label: t('player:more.times', { speed: one }) }))}
        />
        <SwitchRow
          setting="playback.remember_speed"
          label={t('playback.remember_speed.label')}
          help={t('playback.remember_speed.help')}
        />
      </SettingGroup>

      <SettingGroup title={t('playback.subtitles_group')}>
        <SelectRow
          setting="playback.audio_language"
          label={t('playback.audio_language.label')}
          help={t('playback.audio_language.help')}
          options={[
            { value: 'jpn,ja,jp', label: t('playback.audio_language.japanese') },
            { value: 'eng,en', label: t('playback.audio_language.english') },
            { value: '', label: t('playback.audio_language.default') },
          ]}
        />
        <SelectRow
          setting="playback.subtitle_language"
          label={t('playback.subtitle_language.label')}
          help={t('playback.subtitle_language.help')}
          options={[
            { value: 'eng,en', label: t('playback.subtitle_language.english') },
            { value: 'pol,pl', label: t('playback.subtitle_language.polish') },
            { value: 'spa,es', label: t('playback.subtitle_language.spanish') },
            { value: 'fra,fr', label: t('playback.subtitle_language.french') },
            { value: 'deu,de', label: t('playback.subtitle_language.german') },
            { value: 'jpn,ja,jp', label: t('playback.subtitle_language.japanese') },
            { value: '', label: t('playback.subtitle_language.default') },
          ]}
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
        <SubtitleColorRow />
        <SliderRow
          setting="playback.subtitle_outline"
          label={t('playback.subtitle_outline.label')}
          help={t('playback.subtitle_outline.help')}
          min={0}
          max={4}
          step={0.5}
          format={(value) => String(value)}
        />
      </SettingGroup>

      <SettingGroup title={t('playback.progress')}>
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
        <SliderRow
          setting="playback.seek_small"
          label={t('playback.seek_small.label')}
          help={t('playback.seek_small.help')}
          min={1}
          max={30}
          format={(count) => t('playback.countdown.seconds', { count })}
        />
        <SliderRow
          setting="playback.seek_large"
          label={t('playback.seek_large.label')}
          help={t('playback.seek_large.help')}
          min={5}
          max={120}
          step={5}
          format={(count) => t('playback.countdown.seconds', { count })}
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
        <SwitchRow
          setting="playback.skip_times"
          label={t('playback.skip_times.label')}
          help={t('playback.skip_times.help')}
        />
        <SwitchRow setting="playback.auto_skip_intro" label={t('playback.skip_intro.label')} />
        <SwitchRow setting="playback.auto_skip_outro" label={t('playback.skip_outro.label')} />
        <SwitchRow setting="playback.auto_skip_recap" label={t('playback.skip_recap.label')} />
      </SettingGroup>
    </>
  );
}
