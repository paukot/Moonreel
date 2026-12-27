// SPDX-License-Identifier: GPL-3.0-or-later
// First-run setup (docs/02): four steps, one screen each. A step is not an address: the only
// ways between them are its buttons, and Back.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useState } from 'react';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBootstrap, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { Waiting } from '../../components/Waiting';
import { CheckStep } from './CheckStep';
import { LibraryStep } from './LibraryStep';
import { historyPreviewQuery, passed, setupTestQuery } from './queries';
import { keepRecord } from './record';
import { ToolsStep } from './ToolsStep';
import { WelcomeStep } from './WelcomeStep';

type Step = 'welcome' | 'tools' | 'check' | 'library';

export function SetupScreen() {
  const client = useQueryClient();
  const settings = useSettings();
  const bootstrap = useBootstrap();
  const [step, setStep] = useState<Step>('welcome');
  // The row of the tools that step 2 was gone back to for.
  const [row, setRow] = useState<string>();
  // Read ahead, so that step 3 knows whether it is the last. A file on this computer.
  const preview = useQuery(historyPreviewQuery);
  const record = bootstrap.data?.setup;
  const read = preview.data;
  // One that cannot be read is said, and not dropped in silence.
  const offersImport =
    !record?.anicli_import_offered && (preview.isError || Boolean(read?.found && read.added + read.updated > 0));

  const finish = useMutation({
    mutationFn: () => commands.setup_finish(step === 'library'),
    // The gate of the app leads on to Home once it reads that the setup is finished.
    onSuccess: (done) => keepRecord(client, done),
  });

  const toTools = (asked?: 'protection') => {
    setRow(asked && `tool-${asked}`);
    setStep('tools');
  };
  const toCheck = () => {
    // One that did not pass says nothing about the tools as they are now.
    const last = client.getQueryState(setupTestQuery.queryKey);
    if (last && last.fetchStatus === 'idle' && !passed(last.data)) {
      client.removeQueries({ queryKey: setupTestQuery.queryKey });
    }
    setStep('check');
  };

  return (
    // `relative`, so that what is placed for screen readers alone scrolls with it and not the
    // document under it.
    <main className="relative h-dvh overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-2xl flex-col justify-center gap-4 p-6">
        {!settings.data || !record ? (
          settings.error || bootstrap.error ? (
            <LoadError error={settings.error ?? bootstrap.error} />
          ) : (
            <Waiting on="computer">{null}</Waiting>
          )
        ) : step === 'welcome' ? (
          <WelcomeStep accepted={record.notice_accepted} onNext={() => toTools()} />
        ) : step === 'tools' ? (
          <ToolsStep focus={row} onBack={() => setStep('welcome')} onNext={toCheck} />
        ) : step === 'check' ? (
          <CheckStep
            onBack={() => toTools()}
            onTools={toTools}
            onNext={() => (offersImport ? setStep('library') : finish.mutate())}
            isLast={!offersImport && !preview.isPending}
            isFinishing={finish.isPending || preview.isPending}
          />
        ) : (
          <LibraryStep
            onBack={() => setStep('check')}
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
