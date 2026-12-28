// SPDX-License-Identifier: GPL-3.0-or-later
// First-run setup (docs/02): three steps (Welcome → Players → Library Folders).
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useState } from 'react';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBootstrap, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { Waiting } from '../../components/Waiting';
import { FoldersStep } from './FoldersStep';
import { keepRecord } from './record';
import { ToolsStep } from './ToolsStep';
import { WelcomeStep } from './WelcomeStep';

type Step = 'welcome' | 'tools' | 'folders';

export function SetupScreen() {
  const client = useQueryClient();
  const settings = useSettings();
  const bootstrap = useBootstrap();
  const [step, setStep] = useState<Step>('welcome');
  const record = bootstrap.data?.setup;

  const finish = useMutation({
    mutationFn: () => commands.setup_finish(false),
    onSuccess: (done) => keepRecord(client, done),
  });

  return (
    <main className="relative h-dvh overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-2xl flex-col justify-center gap-4 p-6">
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
        ) : (
          <FoldersStep
            onBack={() => setStep('tools')}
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
