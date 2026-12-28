// SPDX-License-Identifier: GPL-3.0-or-later
import type { AppUpdate } from '../../api/bindings/AppUpdate';
import { Banner } from '../../components/ui/Banner';
import { useBannerStore } from '../../app/bannerStore';
import { ChangesDialog, DownloadPageButton, DownloadProgress, GetButton, RestartButton } from './actions';
import { stageOf, topicOf } from './state';
import { useUpdateText } from './useUpdateText';

export function UpdateBanner({ update }: { update: AppUpdate }) {
  const text = useUpdateText(update);
  const { state, offer } = update;
  const stage = stageOf(update);
  const putAway = () => useBannerStore.setState({ update: topicOf(update) });
  return (
    <Banner
      level={stage === 'failed' ? 'warning' : 'info'}
      action={
        <>
          {stage === 'offer' && offer && (
            <>
              <ChangesDialog offer={offer} onLater={putAway} />
              <GetButton offer={offer} />
            </>
          )}
          {stage === 'running' && <DownloadProgress state={state} atEnd />}
          {stage === 'installed' && <RestartButton />}
          {stage === 'failed' && offer && <DownloadPageButton offer={offer} />}
        </>
      }
      onDismiss={putAway}
    >
      {text}
    </Banner>
  );
}
