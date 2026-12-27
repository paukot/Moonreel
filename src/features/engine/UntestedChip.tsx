// SPDX-License-Identifier: GPL-3.0-or-later
// In the top bar for as long as a script that nobody has checked is in use.
import { useQuery } from '@tanstack/react-query';
import { TriangleAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation } from 'react-router';
import { engineStatusQuery } from '../../app/queries';
import { ENGINE_PAGE } from './useEngineMirror';

export function UntestedChip() {
  const { t } = useTranslation('notices');
  const { pathname } = useLocation();
  const { data: untested } = useQuery({ ...engineStatusQuery, select: (status) => status.origin === 'untested' });
  if (!untested) return null;

  return (
    <Link
      to={ENGINE_PAGE}
      replace={pathname.startsWith('/settings/')}
      className="flex min-h-9 items-center gap-2 rounded-full px-3 text-label text-text-secondary hover:bg-surface-3 hover:text-text controller:min-h-12"
    >
      <TriangleAlert className="size-5 text-warning" />
      {t('untested.chip')}
    </Link>
  );
}
