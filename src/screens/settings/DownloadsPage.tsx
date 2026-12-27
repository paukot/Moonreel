// SPDX-License-Identifier: GPL-3.0-or-later
// Where downloads go and how they run (docs/02, Settings; docs/09, Downloads).
import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { QUALITY_HEIGHTS, qualityName } from '../../features/downloads/words';
import { NumberRow, SelectRow, SwitchRow } from './rows';
import { useDraft } from './useDraft';
import { reason, useToastOnceGone } from '../../components/toastOnceGone';
import { readAgain, useSetting } from './useSetting';

const counted = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, at) => ({ value: from + at, label: String(from + at) }));

/** A folder, which is chosen in a dialog of the system. */
function FolderRow({ setting }: { setting: 'downloads.folder' | 'downloads.temp_dir' }) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const temporary = setting === 'downloads.temp_dir';
  const { value, write, error: clearError, forget } = useSetting(setting);
  const chooseButton = useRef<HTMLButtonElement>(null);
  const chooseId = useId();
  const refused = t('downloads.folder.refused');
  const tellOnceGone = useToastOnceGone(refused);
  // Not one of the writes that wait for each other: the dialog is open for as long as the user
  // likes, and nothing else would be written meanwhile.
  const choose = useMutation({
    mutationFn: () => commands.settings_choose_path(setting),
    onError: tellOnceGone,
    onSettled: () => readAgain(client, [setting]),
  });
  const error = choose.error ? reason(choose.error, refused) : clearError;

  return (
    <SettingRow
      label={t(temporary ? 'downloads.temp.label' : 'downloads.folder.label')}
      help={value || t('downloads.temp.inside')}
      error={error}
    >
      {(tied) => (
        <div className="flex flex-wrap gap-2">
          <Button
            ref={chooseButton}
            id={chooseId}
            // Named by what it does and to which folder. Not by the row's label, a click on
            // which would open the dialog.
            aria-labelledby={`${chooseId} ${tied['aria-labelledby']}`}
            aria-describedby={tied['aria-describedby']}
            loading={choose.isPending}
            onClick={() => {
              forget();
              choose.mutate();
            }}
          >
            {t('downloads.folder.choose')}
          </Button>
          {temporary && value && (
            <Button
              variant="ghost"
              onClick={() => {
                choose.reset();
                write('');
                // The button goes with the folder it clears.
                chooseButton.current?.focus();
              }}
            >
              {t('downloads.temp.clear')}
            </Button>
          )}
        </div>
      )}
    </SettingRow>
  );
}

/** What files are called, with what that makes of an example while it is typed. */
function TemplateRow() {
  const { t } = useTranslation('settings');
  const refused = t('downloads.template.refused');
  const { value, write, error, forget } = useSetting('downloads.template', refused);
  const { draft, type, finish, leave } = useDraft<string>((typed) => {
    if (typed !== value) write(typed);
  });
  const shown = draft ?? value;
  const example = useQuery({
    queryKey: ['downloads_template_example', shown],
    queryFn: () => commands.downloads_template_example(shown),
    placeholderData: keepPreviousData,
    gcTime: 0,
  });
  const said = error ?? (example.error ? reason(example.error, refused) : undefined);

  return (
    <SettingRow
      stacked
      label={t('downloads.template.label')}
      help={
        <>
          <span className="block">{t('downloads.template.help')}</span>
          {example.data !== undefined && !said && (
            <span className="block">{t('downloads.template.example', { name: example.data })}</span>
          )}
        </>
      }
      error={said}
    >
      {(tied) => (
        <Input
          id={tied.id}
          label={t('downloads.template.label')}
          hideLabel
          aria-describedby={tied['aria-describedby']}
          aria-invalid={said !== undefined || undefined}
          value={shown}
          onValueChange={(next) => {
            forget();
            type(next);
          }}
          onBlur={leave}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.nativeEvent.isComposing) finish();
          }}
          autoComplete="off"
          spellCheck={false}
        />
      )}
    </SettingRow>
  );
}

export function DownloadsPage() {
  const { t } = useTranslation(['settings', 'downloads']);

  return (
    <>
      <SettingGroup title={t('downloads.files')}>
        <FolderRow setting="downloads.folder" />
        <FolderRow setting="downloads.temp_dir" />
        <TemplateRow />
      </SettingGroup>
      <SettingGroup title={t('downloads.video')}>
        <SelectRow
          setting="downloads.quality"
          label={t('playback.quality.label')}
          options={['best', ...QUALITY_HEIGHTS, 'worst'].map((value) => ({ value, label: qualityName(value) }))}
        />
        <SelectRow
          setting="downloads.subtitles"
          label={t('downloads:dialog.subtitles')}
          options={[
            { value: 'embed', label: t('downloads:subtitle_choice.embed') },
            { value: 'sidecar', label: t('downloads:subtitle_choice.sidecar') },
            { value: 'none', label: t('downloads:subtitle_choice.none') },
          ]}
        />
      </SettingGroup>
      <SettingGroup title={t('downloads.queue')}>
        <SelectRow setting="downloads.parallel" label={t('downloads.parallel')} options={counted(1, 4)} />
        <SelectRow setting="downloads.fragments" label={t('downloads.fragments')} options={counted(1, 16)} />
        <NumberRow
          setting="downloads.speed_limit"
          label={t('downloads.speed.label')}
          help={t('downloads.speed.help')}
          refusal={t('downloads.speed.refused')}
        />
        <NumberRow
          setting="downloads.min_free_space"
          label={t('downloads.free.label')}
          help={t('downloads.free.help')}
          max={100}
          refusal={t('downloads.free.refused')}
        />
        <SelectRow setting="downloads.retries" label={t('downloads.retries')} options={counted(0, 10)} />
      </SettingGroup>
      <SettingGroup title={t('downloads.running')}>
        <SelectRow
          setting="downloads.on_close"
          label={t('downloads.close.label')}
          options={[
            { value: 'ask', label: t('downloads.close.ask') },
            { value: 'continue', label: t('downloads.close.continue') },
            { value: 'pause', label: t('downloads.close.pause') },
          ]}
        />
        <SwitchRow
          setting="downloads.prevent_sleep"
          label={t('downloads.awake.label')}
          help={t('downloads.awake.help')}
        />
      </SettingGroup>
    </>
  );
}
