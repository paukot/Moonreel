// SPDX-License-Identifier: GPL-3.0-or-later
import { Toast as BaseToast } from '@base-ui/react/toast';
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ToastLevel } from '../../api/bindings/ToastLevel';
import { IconButton } from './IconButton';
import { toastManager } from './toasts';

const levels: Record<ToastLevel, { Icon: typeof Info; colour: string }> = {
  info: { Icon: Info, colour: 'text-info' },
  success: { Icon: CircleCheck, colour: 'text-success' },
  warning: { Icon: TriangleAlert, colour: 'text-warning' },
  danger: { Icon: CircleAlert, colour: 'text-danger' },
};

const LIMIT = 3;

function ToastList() {
  const { t } = useTranslation('a11y');
  const { toasts } = BaseToast.useToastManager();
  return toasts.map((toast) => {
    const { Icon, colour } = levels[toast.type as ToastLevel];
    return (
      <BaseToast.Root
        key={toast.id}
        toast={toast}
        // Base UI closes the toast and lets the key go on, to Back.
        onKeyDown={(event) => {
          if (event.key === 'Escape') event.preventDefault();
        }}
        // A toast is a dialog, and a dialog needs a name: without a title, its text is one.
        aria-label={toast.title === undefined && typeof toast.description === 'string' ? toast.description : undefined}
        className="pointer-events-auto w-full rounded-lg bg-surface-4 px-4 py-3 text-body text-text shadow-raised transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-limited:hidden data-starting-style:opacity-0 light:border light:border-border"
      >
        <BaseToast.Content className="flex items-start gap-3">
          <Icon className={colour} />
          <div className="min-w-0 flex-1 wrap-anywhere">
            <BaseToast.Title className="text-label" />
            <BaseToast.Description />
            {/* Under the text: beside it, a long label leaves the text a narrow column. */}
            <BaseToast.Action className="-ms-2 mt-1 rounded-full px-2 py-1 text-label text-accent hover:bg-surface-3 controller:py-3" />
          </div>
          <BaseToast.Close render={<IconButton label={t('dismiss')} icon={<X />} className="-my-2 -me-2" />} />
        </BaseToast.Content>
      </BaseToast.Root>
    );
  });
}

/** Where toasts appear. One in the app. */
export function Toaster() {
  const { t } = useTranslation('a11y');
  return (
    <BaseToast.Provider toastManager={toastManager} limit={LIMIT}>
      <BaseToast.Portal>
        <BaseToast.Viewport
          aria-label={t('notifications')}
          // Above the now-playing bar while there is one, which says how tall it is.
          className="pointer-events-none fixed inset-x-0 bottom-[calc(var(--now-playing-height,0px)+var(--hint-bar-height,0px)+--spacing(6))] mx-auto flex w-96 max-w-11/12 flex-col-reverse gap-2"
        >
          <ToastList />
        </BaseToast.Viewport>
      </BaseToast.Portal>
    </BaseToast.Provider>
  );
}
