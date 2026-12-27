// SPDX-License-Identifier: GPL-3.0-or-later
// The three steps of a test of the engine, as the Engine page and the setup draw them.
import { CircleCheck, CircleMinus, CircleX } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { SelfTest } from '../../api/bindings/SelfTest';
import { errorText } from '../../app/errorText';
import { Spinner } from '../../components/ui/Spinner';
import { OpenTools } from '../setup/OpenTools';
import { secondsLong } from '../units';
import { stepName, STEPS } from './steps';

/** Without a `test` it is one that runs: the host answers for all three at once. */
export function TestResult({ test }: { test?: SelfTest }) {
  const { t } = useTranslation(['engine', 'common', 'errors']);
  const failed = test?.steps.find((step) => step.error)?.error;
  return (
    <div className="flex flex-col gap-2">
      {test && <p className="text-label">{failed ? t('test.failed') : t('test.passed')}</p>}
      <ul className="flex flex-col gap-1">
        {STEPS.map((name) => {
          const step = test?.steps.find((one) => one.operation === name);
          const Icon = !step ? CircleMinus : step.error ? CircleX : CircleCheck;
          return (
            <li key={name} className="flex flex-wrap items-center gap-x-3 gap-y-1">
              {test ? (
                <Icon
                  className={
                    !step ? 'size-5 text-text-secondary' : step.error ? 'size-5 text-danger' : 'size-5 text-success'
                  }
                />
              ) : (
                <Spinner />
              )}
              <span>{stepName(t, name)}</span>
              <span className="text-text-secondary">
                {!test
                  ? t('test.step_running')
                  : !step
                    ? t('test.step_skipped')
                    : step.error
                      ? t('test.step_failed')
                      : t('test.step_passed')}
              </span>
              {step && <span className="text-numeric text-text-secondary">{secondsLong(step.duration_ms / 1000)}</span>}
              {step?.error && <span className="w-full ps-8 text-text-secondary">{errorText(step.error).body}</span>}
            </li>
          );
        })}
      </ul>
      {failed && (
        <div className="empty:hidden">
          <OpenTools error={failed} />
        </div>
      )}
    </div>
  );
}
