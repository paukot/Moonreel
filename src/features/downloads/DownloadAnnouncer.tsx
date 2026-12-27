// SPDX-License-Identifier: GPL-3.0-or-later
// Says to a screen reader that a download is there, has failed or has stopped, on whatever
// screen it happens. Progress is not said: it would never end.
import { useTranslation } from 'react-i18next';
import { errorText } from '../../app/errorText';
import { useDownloadsStore, type News } from './store';
import { jobTitle } from './words';

export function DownloadAnnouncer() {
  const { t } = useTranslation(['a11y', 'errors', 'show']);
  const polite = useDownloadsStore((store) => store.polite);
  const assertive = useDownloadsStore((store) => store.assertive);

  const words = (news: News) => {
    if (news.kind === 'completed') {
      return t('downloads_said.completed', { title: jobTitle(news.title), episode: news.episode });
    }
    if (news.kind === 'moved') return t('downloads_said.moved', { position: news.position, total: news.total });
    const reason = news.error ? errorText(news.error).body : '';
    if (news.kind === 'failed')
      return t('downloads_said.failed', { title: jobTitle(news.title), episode: news.episode, reason });
    // The words of the queue's own failures say that it has stopped; those of the engine do not.
    return news.error.code.startsWith('engine.') ? t('downloads_said.stopped', { reason }) : reason;
  };

  return (
    <>
      <div aria-live="polite" className="sr-only">
        {polite && <p key={polite.serial}>{words(polite.news)}</p>}
      </div>
      <div aria-live="assertive" className="sr-only">
        {assertive && <p key={assertive.serial}>{words(assertive.news)}</p>}
      </div>
    </>
  );
}
