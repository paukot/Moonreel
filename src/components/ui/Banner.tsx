// SPDX-License-Identifier: GPL-3.0-or-later
import { CircleAlert, Info, TriangleAlert, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { IconButton } from './IconButton';

const levels = {
  info: { Icon: Info, colour: 'text-info', role: 'status' },
  warning: { Icon: TriangleAlert, colour: 'text-warning', role: 'status' },
  blocking: { Icon: CircleAlert, colour: 'text-danger', role: 'alert' },
};

export function Banner({
  level,
  children,
  action,
  onDismiss,
}: {
  level: keyof typeof levels;
  children: ReactNode;
  /** One primary action, with at most one text link beside it. */
  action?: ReactNode;
  /** Left out for a banner that blocks use. */
  onDismiss?: () => void;
}) {
  const { t } = useTranslation('a11y');
  const { Icon, colour, role } = levels[level];
  return (
    <div
      role={role}
      className="flex min-h-10 items-center gap-3 rounded-lg bg-surface-2 px-4 py-2 text-body text-text shadow-raised light:border light:border-border"
    >
      <Icon className={colour} />
      {/* What it offers goes below the words where both do not fit beside each other. */}
      <div className="flex min-w-0 flex-1 flex-wrap items-center justify-end gap-x-3 gap-y-2">
        <p className="max-w-full grow wrap-anywhere">{children}</p>
        {action && <div className="flex flex-wrap items-center gap-3">{action}</div>}
      </div>
      {onDismiss && <IconButton label={t('dismiss')} icon={<X />} onClick={onDismiss} className="-my-2" />}
    </div>
  );
}
