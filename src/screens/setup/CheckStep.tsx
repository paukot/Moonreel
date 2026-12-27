// SPDX-License-Identifier: GPL-3.0-or-later
// Step 3: the engine's test, which asks the source for one show. It starts on the way here,
// which the step before says, and runs once: only "Check again" asks a second time.
import { useQuery } from '@tanstack/react-query';
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { useFocusAfter } from '../../components/useHeldFocus';
import { TestResult } from '../../features/engine/TestResult';
import { setupStatusQuery } from '../../features/setup/queries';
import { passed, setupTestQuery } from './queries';
import { StepFrame } from './StepFrame';

/** What the tools step can mend. */
const OF_THE_TOOLS = new Set(['engine.runtime_missing', 'engine.dependency_missing']);

export function CheckStep({
  onBack,
  onTools,
  onNext,
  isLast,
  isFinishing,
}: {
  onBack: () => void;
  /** Back to the tools, at the row that is the matter. */
  onTools: (row?: 'protection') => void;
  onNext: () => void;
  /** No step comes after this one, so that the way on ends the setup. */
  isLast: boolean;
  isFinishing: boolean;
}) {
  const { t } = useTranslation(['setup', 'engine', 'common', 'errors']);
  const test = useQuery(setupTestQuery);
  const running = test.isFetching;
  const result = running ? undefined : test.data;
  const ok = passed(result);
  const code = result?.steps.find((step) => step.error)?.error?.code;
  const blocked = code === 'engine.cloudflare_blocked';
  // Only for this failure: whether there is a helper to install.
  const tools = useQuery({ ...setupStatusQuery, enabled: blocked, refetchOnMount: false });
  const helper = tools.data?.tools.find((tool) => tool.id === 'curl_impersonate');
  const helperMissing = blocked && helper !== undefined && helper.place !== 'found';
  // There once a run has ended without passing, and it stays while the next one runs, so that it
  // does not turn into "Skip" under the pointer.
  const asksAgain = test.isFetched && !ok;
  const onward = useRef<HTMLButtonElement>(null);
  const holding = useFocusAfter(() => onward.current);

  return (
    <StepFrame
      title={t('check.title')}
      onBack={onBack}
      actions={
        <div className="contents" {...holding}>
          <Button ref={onward} variant={ok ? 'primary' : 'secondary'} loading={isFinishing} onClick={onNext}>
            {running ? t('check.skip') : !ok ? t('check.anyway') : isLast ? t('finish') : t('continue')}
          </Button>
          {asksAgain && (
            <Button variant="primary" loading={running} onClick={() => void test.refetch()}>
              {t('tools.check_again')}
            </Button>
          )}
        </div>
      }
    >
      <p className="max-w-prose">{t('check.what')}</p>
      {running ? (
        <TestResult />
      ) : test.error ? (
        <LoadError error={test.error} />
      ) : (
        result && <TestResult test={result} />
      )}
      {/* There from the start, so that what comes into it is announced. */}
      <div role="status" className="flex flex-col gap-1">
        {/* The result says it to the eye. */}
        {running && <p className="sr-only">{t('check.running')}</p>}
        {ok && <p className="sr-only">{t('check.works')}</p>}
        {result && !ok && <p className="sr-only">{t('engine:test.failed')}</p>}
        {ok && result?.mode === 'fallback' && <p>{t('check.limited')}</p>}
      </div>
      <div className="flex flex-wrap gap-2 empty:hidden">
        {code && OF_THE_TOOLS.has(code) && <Button onClick={() => onTools()}>{t('check.to_tools')}</Button>}
        {helperMissing && (
          <Button onClick={() => onTools('protection')}>
            {helper.download ? t('check.helper') : t('check.to_tools')}
          </Button>
        )}
      </div>
    </StepFrame>
  );
}
