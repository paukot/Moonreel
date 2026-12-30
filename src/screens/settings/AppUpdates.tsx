// SPDX-License-Identifier: GPL-3.0-or-later
// Newer versions of Moonreel itself (docs/12, The app). Those of the engine have their own page.
import { useMutation } from '@tanstack/react-query';
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { AppUpdate } from '../../api/bindings/AppUpdate';
import type { InstallKind } from '../../api/bindings/InstallKind';
import { commands } from '../../api/commands';
import { PageButton } from '../../components/PageButton';
import { SettingGroup } from '../../components/SettingGroup';
import { Button } from '../../components/ui/Button';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useBannerStore } from '../../app/bannerStore';
import { toastError } from '../../app/toastError';
import { timeAgo } from '../../features/time';
import {
  ChangesDialog,
  DownloadPageButton,
  DownloadProgress,
  GetButton,
  RestartButton,
} from '../../features/updates/actions';
import { stageOf, topicOf } from '../../features/updates/state';
import { useSkip } from '../../features/updates/useSkip';
import { useUpdateText } from '../../features/updates/useUpdateText';
import { SelectRow, SwitchRow } from './rows';

interface AppUpdatesProps {
  /** Null without the data, and then nothing is looked for. */
  update: AppUpdate | null;
  kind: InstallKind;
  repository: string;
}

export function AppUpdates({ update, kind, repository }: AppUpdatesProps) {
  const { t } = useTranslation('settings');
  if (!update || update.state.kind === 'off') {
    return (
      <section className="flex flex-col items-start gap-3 rounded-md bg-surface-2 p-5 light:border light:border-border">
        <p className="max-w-prose text-text-secondary">
          {t(update ? 'about.updates.off' : 'about.updates.unreadable')}
        </p>
        <div className="flex">
          <PageButton address={`${repository}/releases`}>{t('about.updates.releases')}</PageButton>
        </div>
      </section>
    );
  }
  return (
    <div className="flex flex-col gap-5">
      <section className="flex flex-col items-start gap-4 rounded-md bg-surface-2 p-5 light:border light:border-border">
        <Status update={update} kind={kind} />
      </section>
      <SettingGroup title={t('updates.preferences_title')}>
        <SwitchRow setting="updates.app_auto_check" label={t('about.updates.auto')} help={t('updates.auto_help')} />
        <SelectRow
          setting="updates.channel"
          label={t('about.updates.channel.label')}
          options={[
            { value: 'stable', label: t('about.updates.channel.stable') },
            { value: 'beta', label: t('about.updates.channel.beta') },
          ]}
        />
      </SettingGroup>
    </div>
  );
}

function Status({ update, kind }: { update: AppUpdate; kind: InstallKind }) {
  const { t } = useTranslation(['settings', 'notices']);
  const text = useUpdateText(update);
  const check = useMutation({ mutationFn: commands.updates_check_app, onError: toastError });
  const skip = useSkip();
  // The buttons change with what there is to do.
  const buttons = useRef<HTMLDivElement>(null);
  const holding = useFocusAfter(
    () => buttons.current?.querySelector('button') ?? document.querySelector<HTMLElement>('h1'),
  );

  const { state, offer, checked_at: checkedAt, answered } = update;
  const stage = stageOf(update);
  // Before that is over there is nothing to look for.
  const isTakenOn = stage === 'running' || stage === 'installed';
  return (
    <>
      <div role="status" className="flex max-w-prose flex-col">
        {stage === 'none' ? answered && <p>{t('about.updates.current')}</p> : <p className="wrap-anywhere">{text}</p>}
        {stage === 'offer' && offer?.skipped && <p className="text-text-secondary">{t('about.updates.skipped')}</p>}
        {stage === 'offer' && kind === 'system' && <p className="text-text-secondary">{t('about.updates.system')}</p>}
        {!isTakenOn && (
          <p className="text-text-secondary">
            {checkedAt === undefined
              ? t('about.updates.never')
              : t('about.updates.checked', { when: timeAgo(checkedAt) })}
          </p>
        )}
      </div>
      <div ref={buttons} className="flex flex-wrap items-center gap-2 empty:hidden" {...holding}>
        {(stage === 'offer' || stage === 'failed') && offer && (
          <>
            <GetButton offer={offer} />
            {stage === 'failed' && offer.can_install && <DownloadPageButton offer={offer} />}
          </>
        )}
        {stage === 'running' && <DownloadProgress state={state} />}
        {stage === 'installed' && <RestartButton />}
        {!isTakenOn && (
          <Button loading={check.isPending || state.kind === 'checking'} onClick={() => check.mutate()}>
            {t('about.updates.check')}
          </Button>
        )}
        {stage === 'offer' && offer && (
          <>
            {!offer.skipped && <Button onClick={() => skip(offer.version)}>{t('notices:app_update.skip')}</Button>}
            <ChangesDialog offer={offer} onLater={() => useBannerStore.setState({ update: topicOf(update) })} />
          </>
        )}
      </div>
    </>
  );
}
