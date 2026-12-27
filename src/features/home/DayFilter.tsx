// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '../../components/ui/Tabs';
import { ALL_DAYS, DAYS, weekday } from './days';

/** Narrows the season to the shows of one day. `children` are what is left of it. */
export function DayFilter({
  day,
  onChange,
  children,
}: {
  day: string;
  onChange: (day: string) => void;
  children: ReactNode;
}) {
  const { t, i18n } = useTranslation('home');
  return (
    <Tabs
      label={t('day')}
      variant="segment"
      tabs={[
        { value: ALL_DAYS, label: t('all_days') },
        ...DAYS.map((one) => ({ value: one, label: weekday(one, 'short', i18n.language) })),
      ]}
      value={day}
      onChange={onChange}
    >
      <div className="pt-2">{children}</div>
    </Tabs>
  );
}
