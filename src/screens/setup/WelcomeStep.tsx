// SPDX-License-Identifier: GPL-3.0-or-later
// Step 1: the language and the notice about where the streams come from (docs/13, In-app
// notices).
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Crescent } from '../../components/ui/EmptyState';
import { Select } from '../../components/ui/Select';
import languages from '../../locales/languages.json';
import { useContactedRows } from '../settings/contacted';
import { useSetting } from '../settings/useSetting';
import { keepRecord } from './record';
import { StepFrame } from './StepFrame';

export function WelcomeStep({ accepted, onNext }: { accepted: boolean; onNext: () => void }) {
  const { t } = useTranslation(['setup', 'settings', 'common', 'errors']);
  const client = useQueryClient();
  const [checked, setChecked] = useState(accepted);
  const accept = useMutation({
    mutationFn: commands.setup_accept_notice,
    onSuccess: (record) => {
      keepRecord(client, record);
      onNext();
    },
  });

  return (
    <StepFrame
      title={t('welcome.title')}
      mark={<Crescent className="size-10 text-accent" />}
      actions={
        <Button variant="primary" disabled={!checked} loading={accept.isPending} onClick={() => accept.mutate()}>
          {t('continue')}
        </Button>
      }
    >
      <div className="flex max-w-prose flex-col gap-2 text-body-lg">
        <p>{t('welcome.lead')}</p>
        <p className="text-text-secondary">{t('welcome.source')}</p>
      </div>
      <Language />
      <div className="flex flex-col items-start gap-1">
        <Checkbox label={t('welcome.accept')} checked={checked} onChange={setChecked} />
        <Notice />
      </div>
      {accept.error && (
        <p role="alert" className="flex items-start justify-end gap-2">
          <CircleAlert className="text-danger" />
          {errorText(toIpcError(accept.error)).body}
        </p>
      )}
    </StepFrame>
  );
}

/** The same setting as on the General page. */
function Language() {
  const { t } = useTranslation('settings');
  const { value, write, error } = useSetting('ui.language');
  const id = useId();
  return (
    <div className="flex flex-wrap items-center gap-4">
      <span id={id} className="text-label">
        {t('general.language.label')}
      </span>
      <Select
        aria-labelledby={id}
        value={value}
        options={[
          { value: 'system', label: t('general.language.system') },
          ...languages.map((language) => ({ value: language.tag, label: language.name })),
          // Made up to show text that is not translated, and longer than English (docs/14).
          ...(import.meta.env.DEV ? [{ value: 'en-XA', label: t('general.language.pseudo') }] : []),
        ]}
        onChange={write}
      />
      {error && (
        <p role="alert" className="w-full">
          {error}
        </p>
      )}
    </div>
  );
}

/** "What does this mean?": the disclaimer, and where Moonreel goes online. */
function Notice() {
  const { t } = useTranslation(['setup', 'common']);
  const rows = useContactedRows();
  return (
    <Dialog
      trigger={<Button variant="ghost">{t('welcome.what')}</Button>}
      title={t('notice.title')}
      actions={<DialogClose render={<Button variant="primary">{t('common:close')}</Button>} />}
    >
      <div className="flex flex-col gap-3">
        <p>{t('notice.disclaimer')}</p>
        <p>{t('notice.downloads')}</p>
        <h3 className="text-label">{t('notice.contacts')}</h3>
        <ul className="flex flex-col gap-3">
          {rows.map((row) => (
            <li key={row.name ?? row.hosts?.[0]}>
              <p className="text-label">{[row.name, row.hosts?.join(', ')].filter(Boolean).join(': ')}</p>
              <p className="text-text-secondary">{row.when}</p>
            </li>
          ))}
        </ul>
      </div>
    </Dialog>
  );
}
