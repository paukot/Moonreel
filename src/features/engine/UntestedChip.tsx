// SPDX-License-Identifier: GPL-3.0-or-later
// In the top bar for as long as a script that nobody has checked is in use.
import { useQuery } from '@tanstack/react-query';
import { TriangleAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation } from 'react-router';
import { engineStatusQuery } from '../../app/queries';
import { Tooltip } from '../../components/ui/Tooltip';
import { ENGINE_PAGE } from './useEngineMirror';

/** `iconOnly` where the bar has no room for the words. */
export function UntestedChip({ iconOnly }: { iconOnly?: boolean }) {
  const { t } = useTranslation('notices');
  const { pathname } = useLocation();
  const { data: untested } = useQuery({ ...engineStatusQuery, select: (status) => status.origin === 'untested' });
  if (!untested) return null;

  return (
    <Tooltip label={t('untested.chip')} disabled={!iconOnly}>
      <Link
        to={ENGINE_PAGE}
        replace={pathname.startsWith('/settings/')}
        className="flex h-9 shrink-0 items-center gap-2 rounded-full px-3 text-label whitespace-nowrap text-text-secondary group-data-[form=icons]/bar:px-2 group-data-[form=short]/bar:px-2 hover:bg-surface-3 hover:text-text controller:h-12"
      >
        <TriangleAlert className="size-5 text-warning" />
        <span className="group-data-[form=icons]/bar:sr-only group-data-[form=short]/bar:sr-only">
          {t('untested.chip')}
        </span>
      </Link>
    </Tooltip>
  );
}
