// SPDX-License-Identifier: GPL-3.0-or-later
// First-run setup (docs/02): Welcome → Players → Library Folders, and Accounts where there is one to offer.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBootstrap, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Waiting } from '../../components/Waiting';
import { localRootsQuery, useScanLocalLibrary } from '../../features/local/queries';
import { trackerClientsQuery } from '../../features/trackers/queries';
import { AccountsStep } from './AccountsStep';
import { FoldersStep } from './FoldersStep';
import { keepRecord } from './record';
import { ToolsStep } from './ToolsStep';
import { WelcomeStep } from './WelcomeStep';

type Step = 'welcome' | 'tools' | 'folders' | 'accounts';

export function SetupScreen() {
  const { t } = useTranslation('setup');
  const client = useQueryClient();
  const settings = useSettings();
  const bootstrap = useBootstrap();
  const [step, setStep] = useState<Step>('welcome');
  const record = bootstrap.data?.setup;
  const hasAccounts = useQuery(trackerClientsQuery).data?.some((one) => one.built_in) ?? false;
  const roots = useQuery(localRootsQuery).data;
  const scan = useScanLocalLibrary();

  const finish = useMutation({
    mutationFn: () => commands.setup_finish(),
    onSuccess: (done) => {
      if (roots?.length) scan.mutate();
      keepRecord(client, done);
    },
  });

  return (
    <main className="relative h-dvh overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-168 flex-col justify-center gap-4 p-6">
        {!settings.data || !record ? (
          settings.error || bootstrap.error ? (
            <LoadError error={settings.error ?? bootstrap.error} />
          ) : (
            <Waiting on="computer">{null}</Waiting>
          )
        ) : step === 'welcome' ? (
          <WelcomeStep accepted={record.notice_accepted} onNext={() => setStep('tools')} />
        ) : step === 'tools' ? (
          <ToolsStep onBack={() => setStep('welcome')} onNext={() => setStep('folders')} />
        ) : step === 'folders' ? (
          <FoldersStep
            onBack={() => setStep('tools')}
            action={
              <Button
                variant="primary"
                loading={finish.isPending}
                onClick={() => (hasAccounts ? setStep('accounts') : finish.mutate())}
              >
                {t(hasAccounts ? 'continue' : 'finish')}
              </Button>
            }
          />
        ) : (
          <AccountsStep
            onBack={() => setStep('folders')}
            onFinish={() => finish.mutate()}
            isFinishing={finish.isPending}
          />
        )}
        {finish.error && (
          <p role="alert" className="flex items-start justify-end gap-2">
            <CircleAlert className="text-danger" />
            {errorText(toIpcError(finish.error)).body}
          </p>
        )}
      </div>
    </main>
  );
}
