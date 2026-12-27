// SPDX-License-Identifier: GPL-3.0-or-later
// The queue and the library, each at its own address.
import { useQuery } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, useNavigate, useParams } from 'react-router';
import { ScreenHeading } from '../../components/ScreenHeading';
import { useHeldFocus } from '../../components/useHeldFocus';
import { Tabs } from '../../components/ui/Tabs';
import { downloadsQuery } from '../../features/downloads/queries';
import { count } from '../../features/units';
import { LibraryTab } from './LibraryTab';
import { QueueTab } from './QueueTab';

export function DownloadsScreen() {
  const { t } = useTranslation(['downloads', 'nav']);
  const { tab } = useParams();
  const navigate = useNavigate();
  const unfinished = useQuery({
    ...downloadsQuery,
    select: ({ queue }) => queue.waiting + queue.active + queue.paused_jobs + queue.failed,
  }).data;

  // What has the focus can go, such as the last row. The heading has it then.
  const root = useRef<HTMLDivElement>(null);
  const [held, holding] = useHeldFocus();
  useLayoutEffect(() => {
    if (held.current && document.activeElement === document.body) {
      root.current?.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  });

  if (tab !== 'queue' && tab !== 'library') return <Navigate to="/downloads/queue" replace />;

  return (
    <div ref={root} className="flex flex-col gap-4" {...holding}>
      <ScreenHeading>{t('nav:downloads')}</ScreenHeading>
      <Tabs
        label={t('tabs.label')}
        value={tab}
        onChange={(next) =>
          // The focus stays on the tab, and Back leaves the screen.
          void navigate(`/downloads/${next}`, { replace: true, state: { heading: `downloads-${next}` } })
        }
        tabs={[
          {
            value: 'queue',
            id: 'downloads-queue',
            label: unfinished ? (
              <>
                {t('tabs.queue')} <span className="text-text-muted">{count(unfinished)}</span>
              </>
            ) : (
              t('tabs.queue')
            ),
          },
          { value: 'library', id: 'downloads-library', label: t('tabs.library') },
        ]}
      >
        {tab === 'queue' ? <QueueTab /> : <LibraryTab />}
      </Tabs>
    </div>
  );
}
