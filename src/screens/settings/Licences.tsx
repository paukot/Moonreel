// SPDX-License-Identifier: GPL-3.0-or-later
// Moonreel's own licence dialog (docs/13).
import { queryOptions, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';

// The licence text is fixed for a run of the app.
const licencesQuery = queryOptions({
  queryKey: ['app_licences'],
  queryFn: () => commands.app_licences(),
  staleTime: Infinity,
});

/** The button that shows Moonreel's own GPL-3.0 licence text. */
export function OwnLicence() {
  const { t } = useTranslation(['settings', 'common']);
  const { data } = useQuery(licencesQuery);
  if (!data?.licence) return null;
  return (
    <Dialog
      long
      trigger={<Button variant="ghost">{t('about.licence.read')}</Button>}
      title={t('about.licence.title')}
      actions={<DialogClose render={<Button />}>{t('common:close')}</DialogClose>}
    >
      <div lang="en" className="flex flex-col gap-6">
        <pre className="font-sans whitespace-pre-wrap">{data.licence}</pre>
      </div>
    </Dialog>
  );
}
