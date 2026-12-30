// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import { TRACKER_NAMES } from '../../features/trackers/names';
import { trackerAccountsQuery, trackerClientsQuery } from '../../features/trackers/queries';
import { SignIn } from '../../features/trackers/SignIn';
import { StepFrame } from './StepFrame';

/** Offers the trackers that Moonreel itself is registered with. The setup ends without any too. */
export function AccountsStep({
  onBack,
  onFinish,
  isFinishing,
}: {
  onBack: () => void;
  onFinish: () => void;
  isFinishing: boolean;
}) {
  const { t } = useTranslation(['setup', 'nav', 'settings']);
  const offered = (useQuery(trackerClientsQuery).data ?? []).filter((one) => one.built_in);
  const accounts = useQuery(trackerAccountsQuery).data ?? [];

  return (
    <StepFrame
      title={t('accounts.title')}
      onBack={onBack}
      actions={
        <Button variant="primary" loading={isFinishing} onClick={onFinish}>
          {t('finish')}
        </Button>
      }
    >
      <p className="text-body text-text-secondary">{t('accounts.body')}</p>
      {offered.map(({ tracker }) => {
        const service = t(TRACKER_NAMES[tracker]);
        const account = accounts.find((one) => one.tracker === tracker);
        return (
          <section
            key={tracker}
            className="flex flex-col gap-3 rounded-md bg-surface-2 p-4 light:border light:border-border"
          >
            <h2 className="text-title">{service}</h2>
            {account ? (
              <>
                <p className="text-body-lg wrap-anywhere">
                  {t('settings:trackers.connected_as', { username: account.username })}
                </p>
                <p className="text-body text-text-secondary">{t('accounts.later')}</p>
              </>
            ) : (
              <SignIn tracker={tracker} service={service} />
            )}
          </section>
        );
      })}
    </StepFrame>
  );
}
