// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { focusSearch } from '../../app/search';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';

export function LibraryTab() {
  const { t } = useTranslation(['downloads', 'common']);
  return (
    <EmptyState
      message={t('library_empty')}
      action={
        <Button variant="primary" onClick={() => focusSearch()}>
          {t('common:search_for_show')}
        </Button>
      }
    />
  );
}
