// SPDX-License-Identifier: GPL-3.0-or-later
// The next episode, over the end of the one that is over, with the time until it starts.
import { useTranslation } from 'react-i18next';
import type { NextOffer } from '../../api/bindings/NextOffer';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { Button } from '../../components/ui/Button';
import { EpisodeFrame } from '../../features/player/EpisodeFrame';
import { sendPlayer } from '../../features/player/play';
import { useSecondsLeft } from '../../features/player/useSecondsLeft';
import { titleLang } from '../../features/show/facts';
import type { WatchEpisodeEntry } from './WatchEpisodesSidebar';

export function UpNext({
  offer,
  show,
  episodes,
}: {
  offer: NextOffer & { until: number };
  /** The one that played. */
  show: WantedShow | null;
  /** Of the show that played. */
  episodes: readonly WatchEpisodeEntry[];
}) {
  const { t } = useTranslation(['player', 'common']);
  const seconds = useSecondsLeft(offer);
  const { queued, episode } = offer;
  const entry = queued ? undefined : episodes.find((one) => one.episode === episode);
  const name = entry?.title ?? queued?.title;

  return (
    <section
      aria-label={t('up_next.label')}
      className="pointer-events-auto flex w-80 max-w-full flex-col gap-3 rounded-md border border-border bg-surface-2 p-3 text-text shadow-raised @sm:w-96"
    >
      {/* Said once, and not again with every second. */}
      <p role="status" className="sr-only">
        {t('bar.next_in', { episode, seconds: offer.seconds })}
      </p>
      <div className="flex items-start gap-3">
        <EpisodeFrame
          fileId={entry?.fileId ?? queued?.file_id}
          show={queued?.show ?? show}
          width={36}
          className="w-28 @sm:w-36"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <p className="text-caption text-text-secondary tabular-nums" aria-hidden="true">
            {t('up_next.starts_in', { count: seconds ?? offer.seconds })}
          </p>
          <p className="text-label">{t('overlay.episode', { episode })}</p>
          {name && (
            <p lang={titleLang(name)} className="line-clamp-2 text-caption wrap-anywhere text-text-secondary">
              {name}
            </p>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="primary" onClick={() => void sendPlayer('next')}>
          {t('bar.play_now')}
        </Button>
        <Button variant="ghost" onClick={() => void sendPlayer('cancel_auto_next')}>
          {t('common:cancel')}
        </Button>
      </div>
    </section>
  );
}
