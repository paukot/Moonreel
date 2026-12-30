// SPDX-License-Identifier: GPL-3.0-or-later
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import { useCallback, useRef, useState, type ReactElement, type ReactNode } from 'react';
import { backdrop } from './backdrop';
import { cn } from './cn';
import { Tooltip } from './Tooltip';

/** Wraps the button that closes the dialog it is in: `<DialogClose render={<Button />} />`. */
export const DialogClose = BaseDialog.Close;

export interface DialogProps {
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** The button that opens it. Focus returns there. */
  trigger?: ReactElement;
  title: string;
  /**
   * Cuts the title at two lines, with the whole of it in a tooltip. For one that ends in a name,
   * which may be long enough to leave no room for what the dialog holds. It is still read out
   * whole.
   */
  clampTitle?: boolean;
  /** The language of a title that is a name in another script than the page's. */
  titleLang?: string;
  /** A picture that fills the top of the dialog. The title stands on its wash. */
  art?: ReactNode;
  children: ReactNode;
  /** Buttons, the primary one last. */
  actions: ReactNode;
  /** While destructive work is in flight, neither Escape nor a click outside closes it. */
  busy?: boolean;
  /** A click outside does not close it. Escape does. */
  staysOnOutsideClick?: boolean;
  /** Focus starts on the last button, where the first one is not the safe one. */
  focusPrimary?: boolean;
  /** Where the focus goes on closing, for a dialog whose opener may be gone by then. */
  returnFocus?: () => HTMLElement | null;
  /** Text to read through, such as a log: wider, and not read out as what the dialog is about. */
  long?: boolean;
}

export function Dialog(props: DialogProps) {
  const { open, onOpenChange, trigger, title, children, actions, busy } = props;
  const { staysOnOutsideClick, focusPrimary, returnFocus, long, clampTitle, titleLang, art } = props;
  const buttons = useRef<HTMLDivElement>(null);
  const [scrolls, setScrolls] = useState(false);
  // WebKit does not focus a box because it scrolls, so the keyboard could not scroll the text.
  const watchOverflow = useCallback((text: HTMLDivElement | null) => {
    if (!text) return undefined;
    const observer = new ResizeObserver(() => setScrolls(text.scrollHeight > text.clientHeight));
    observer.observe(text);
    return () => observer.disconnect();
  }, []);
  const words = (
    <BaseDialog.Title
      lang={titleLang}
      className={cn(art ? 'text-title-lg' : 'text-title', clampTitle && 'line-clamp-2 shrink-0')}
    >
      {title}
    </BaseDialog.Title>
  );
  const heading = clampTitle ? <Tooltip label={title}>{words}</Tooltip> : words;
  const body = {
    ref: watchOverflow,
    tabIndex: scrolls ? 0 : undefined,
    // The margin is the room a focus ring needs, which a scrolling box would cut.
    className: '-m-1 min-h-0 max-w-prose overflow-y-auto fade-edges p-1',
  };

  return (
    <BaseDialog.Root
      open={open}
      disablePointerDismissal={busy || staysOnOutsideClick}
      onOpenChange={(next, details) => {
        if (!next && busy) details.cancel();
        else onOpenChange?.(next);
      }}
    >
      {trigger && <BaseDialog.Trigger render={trigger} />}
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={backdrop} />
        <BaseDialog.Popup
          // A button, also when the text above them can take the focus.
          initialFocus={() => {
            const all = buttons.current?.querySelectorAll('button');
            return all?.[focusPrimary ? all.length - 1 : 0] ?? true;
          }}
          finalFocus={returnFocus && (() => returnFocus() ?? true)}
          className={cn(
            'fixed top-1/2 left-1/2 flex max-h-4/5 max-w-[calc(100%-(--spacing(4)))] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-lg bg-surface-4 p-6 wrap-anywhere text-text shadow-dialog transition-opacity duration-(--duration-slow) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border',
            long ? 'w-160' : 'w-120',
          )}
        >
          {art ? (
            // The padding of the dialog is taken back, and is given to the wash.
            <div className="relative -mx-6 -mt-6 flex h-1/3 max-h-56 min-h-32 shrink-0 items-end overflow-hidden rounded-t-lg">
              {art}
              <div className="relative w-full bg-linear-to-t from-wash from-60% to-transparent px-6 pt-12 pb-4 text-on-video">
                {heading}
              </div>
            </div>
          ) : (
            heading
          )}
          {long ? (
            <div {...body}>{children}</div>
          ) : (
            <BaseDialog.Description {...body} render={<div />}>
              {children}
            </BaseDialog.Description>
          )}
          <div ref={buttons} className="flex flex-wrap justify-end gap-2">
            {actions}
          </div>
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
