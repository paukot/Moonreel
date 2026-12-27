// SPDX-License-Identifier: GPL-3.0-or-later
// In the top bar while there is unfinished work: how much of it, and whether it needs a look.
import { useQuery } from '@tanstack/react-query';
import { Download, Pause, TriangleAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation } from 'react-router';
import type { QueueSummary } from '../../api/bindings/QueueSummary';
import { Tooltip } from '../../components/ui/Tooltip';
import { count } from '../units';
import { downloadsQuery } from './queries';

const ICONS = { active: Download, paused: Pause, failed: TriangleAlert, stopped: TriangleAlert };

function standing({ paused, paused_by, waiting, active, paused_jobs, failed }: QueueSummary) {
  const running = waiting + active;
  const unfinished = running + paused_jobs + failed;
  if (unfinished === 0) return null;
  if (paused_by) return { state: 'stopped', jobs: unfinished } as const;
  if (running > 0) return { state: paused ? 'paused' : 'active', jobs: running } as const;
  return failed > 0 ? ({ state: 'failed', jobs: failed } as const) : ({ state: 'paused', jobs: paused_jobs } as const);
}

export function DownloadIndicator() {
  const { t } = useTranslation(['a11y']);
  const { pathname } = useLocation();
  const { data: queue } = useQuery({ ...downloadsQuery, select: (list) => list.queue });
  const now = queue && standing(queue);
  if (!now) return null;

  const Icon = ICONS[now.state];
  // Written out, so that the check of the strings finds them.
  const name = {
    active: () => t('downloads_indicator.active', { count: now.jobs }),
    paused: () => t('downloads_indicator.paused', { count: now.jobs }),
    failed: () => t('downloads_indicator.failed', { count: now.jobs }),
    stopped: () => t('downloads_indicator.stopped', { count: now.jobs }),
  }[now.state]();

  return (
    <Tooltip label={name}>
      <Link
        to="/downloads/queue"
        // At the screen it is open already: going there again would add to the history.
        replace={pathname.startsWith('/downloads/')}
        aria-label={name}
        className="ms-auto flex h-9 shrink-0 items-center gap-2 rounded-md px-3 text-label text-text-secondary hover:bg-surface-3 hover:text-text controller:h-12"
      >
        <Icon className="size-5" />
        {count(now.jobs)}
      </Link>
    </Tooltip>
  );
}
