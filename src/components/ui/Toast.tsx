// SPDX-License-Identifier: GPL-3.0-or-later
import { Toast as BaseToast } from '@base-ui/react/toast';
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ToastLevel } from '../../api/bindings/ToastLevel';
import { cn } from './cn';
import { IconButton } from './IconButton';
import { toastManager } from './toasts';

const levels: Record<ToastLevel, { Icon: typeof Info; colour: string }> = {
  info: { Icon: Info, colour: 'text-info' },
  success: { Icon: CircleCheck, colour: 'text-success' },
  warning: { Icon: TriangleAlert, colour: 'text-warning' },
  danger: { Icon: CircleAlert, colour: 'text-danger' },
};

const LIMIT = 3;

const BOX =
  'pointer-events-auto absolute inset-x-0 bottom-0 z-[calc(10-var(--toast-index))] origin-bottom rounded-md bg-surface-4 px-4 py-3 text-body text-text shadow-raised transition-[opacity,translate,scale] duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-limited:hidden data-starting-style:opacity-0 light:border light:border-border';
/** The newest in front. Of those behind it an edge is seen, and they are no taller than it is. */
const STACKED =
  'h-(--toast-frontmost-height) translate-y-[calc(var(--toast-index)*--spacing(-3))] scale-[calc(1-var(--toast-index)*0.05)] data-starting-style:translate-y-4';
/** One above the other, while the pointer or the focus is on them, and always for a controller. The
 * gap between two belongs to the upper one, or the pointer would leave them on its way. */
const SPREAD = [
  'after:absolute after:inset-x-0 after:top-full after:h-2',
  'data-expanded:h-(--toast-height) data-expanded:translate-y-[calc(var(--toast-offset-y)*-1-var(--toast-index)*--spacing(2))] data-expanded:scale-100',
  'controller:h-(--toast-height) controller:translate-y-[calc(var(--toast-offset-y)*-1-var(--toast-index)*--spacing(2))] controller:scale-100',
];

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
        className={cn(BOX, STACKED, SPREAD)}
      >
        <BaseToast.Content className="flex items-start gap-3 transition-opacity duration-(--duration-base) ease-standard data-behind:opacity-0 data-expanded:opacity-100 controller:data-behind:opacity-100">
          <Icon className={colour} />
          <div className="min-w-0 flex-1 wrap-anywhere">
            <BaseToast.Title className="text-label" />
            <BaseToast.Description />
            {/* Under the text: beside it, a long label leaves the text a narrow column. */}
            <BaseToast.Action className="-ms-2 mt-1 rounded-md px-2 py-1 text-label text-accent hover:bg-surface-3 controller:py-3" />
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
          className="pointer-events-none fixed inset-x-0 bottom-[calc(var(--now-playing-height,0px)+var(--hint-bar-height,0px)+--spacing(6))] mx-auto w-96 max-w-11/12"
        >
          <ToastList />
        </BaseToast.Viewport>
      </BaseToast.Portal>
    </BaseToast.Provider>
  );
}
