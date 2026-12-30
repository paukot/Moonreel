// SPDX-License-Identifier: GPL-3.0-or-later
// The preview of a card (DESIGN.md, Preview card): one for a whole list, and one at a time in the
// app. It lies over the page, so the row under it does not move.
import { Popover } from '@base-ui/react/popover';
import {
  useEffect,
  useEffectEvent,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
} from 'react';
import { hasPreviews, Preview, usePreviewStore, type OpenPreview } from './previewStore';
import { SharedTooltip } from './Tooltip';

const rootStyle = () => getComputedStyle(document.documentElement);
const token = (name: string) => rootStyle().getPropertyValue(name).trim();

function milliseconds(time: string): number {
  const value = parseFloat(time) || 0;
  return time.endsWith('ms') ? value : value * 1000;
}

/** What the preview is as wide as, and how large it begins: at the size of its card. */
function sizeFor(card: HTMLElement) {
  const { width } = card.getBoundingClientRect();
  const least = parseFloat(token('--preview-min')) * parseFloat(rootStyle().fontSize);
  const full = Math.max(width * (parseFloat(token('--scale-preview')) || 1), least || 0);
  const still = document.documentElement.dataset.motion === 'reduced';
  return { width: full, from: still || !full ? 1 : width / full };
}

const itemOf = (target: EventTarget) => (target as Element).closest('[aria-posinset]');

export function ListPreview<T>({
  items,
  keyOf,
  preview,
  onQuickView,
  children,
}: {
  items: readonly T[];
  keyOf: (item: T) => string;
  preview: (item: T) => ReactNode;
  /** Asked for by the key where there is no room for a preview. */
  onQuickView?: (item: T) => void;
  /** The items stand in it with their place in `aria-posinset`. */
  children: ReactNode;
}) {
  const list = useId();
  const open = usePreviewStore((state) => (state.open?.list === list ? state.open : undefined));
  // Kept while it fades out, and until another opens.
  const [shown, setShown] = useState<OpenPreview>();
  if (open && open !== shown) setShown(open);
  const item = shown && items.find((one) => keyOf(one) === shown.key);
  const popup = useRef<HTMLDivElement>(null);
  /** The item under the pointer, for which the preview has been waited for or shown. */
  const over = useRef<Element>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** The last event of the pointer from within the preview, or from a menu opened in it. */
  const within = useRef<Event>(null);

  const named = (element: Element | null) => items[Number(element?.getAttribute('aria-posinset')) - 1];

  function show(element: Element, byKey: boolean) {
    const of = named(element);
    const card = element.querySelector<HTMLElement>('a, button');
    if (of === undefined || !card) return;
    usePreviewStore.setState({ open: { list, key: keyOf(of), item: element, card, byKey, ...sizeFor(card) } });
  }

  const wait = () => clearTimeout(timer.current);
  const close = () => {
    if (usePreviewStore.getState().open?.list === list) usePreviewStore.setState({ open: undefined });
  };
  /** After a press in it, so that what the press opens gives the focus back to the card. */
  const closeToCard = () => {
    close();
    shown?.card.focus({ preventScroll: true });
  };

  // A list that goes, or an item that does, takes its preview along.
  const gone = open !== undefined && item === undefined;
  useEffect(() => {
    if (gone) usePreviewStore.setState({ open: undefined });
  }, [gone]);
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      if (usePreviewStore.getState().open?.list === list) usePreviewStore.setState({ open: undefined });
    },
    [list],
  );

  const scrolled = useEffectEvent((event: Event) => {
    wait();
    over.current = null;
    // Not a scroll in a menu of the preview, or of a row further down.
    if (open && event.target instanceof Node && event.target.contains(open.item)) close();
  });
  const left = useEffectEvent((event?: Event) => {
    if (!open || open.byKey) return;
    if (event && (event === within.current || open.item.contains(event.target as Node))) return;
    close();
  });
  const pressed = useEffectEvent((event: globalThis.KeyboardEvent) => {
    // The page has the keys while the pointer only rests on a card. Escape closes the preview by itself.
    if (open && !open.byKey && event.key !== 'Escape' && !popup.current?.contains(event.target as Node)) close();
  });
  useEffect(() => {
    const events = new AbortController();
    const { signal } = events;
    window.addEventListener('scroll', (event) => scrolled(event), { capture: true, passive: true, signal });
    // After React has told the preview of it.
    window.addEventListener('pointerover', (event) => left(event), { signal });
    document.documentElement.addEventListener('pointerleave', () => left(), { signal });
    window.addEventListener('keydown', (event) => pressed(event), { capture: true, signal });
    return () => events.abort();
  }, []);

  const elsewhere = (event: { currentTarget: Element; target: EventTarget }) =>
    !event.currentTarget.contains(event.target as Node);

  function onPointerMove(event: PointerEvent) {
    if (event.pointerType === 'touch' || elsewhere(event)) return;
    // The page moved and not the pointer: nobody rests it here.
    if (event.movementX === 0 && event.movementY === 0) return;
    const element = itemOf(event.target);
    if (element === over.current) return;
    over.current = element;
    wait();
    if (!element || !hasPreviews()) return;
    timer.current = setTimeout(() => show(element, false), milliseconds(token('--delay-preview')));
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key.toLowerCase() !== 'i' || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.repeat || elsewhere(event)) return;
    const element = itemOf(event.target);
    const of = named(element);
    if (!element || of === undefined) return;
    event.preventDefault();
    wait();
    if (hasPreviews()) show(element, true);
    else onQuickView?.(of);
  }

  /** A right click is meant for the card, which the preview covers. */
  function onContextMenu(event: MouseEvent) {
    if (elsewhere(event)) return;
    event.preventDefault();
    event.stopPropagation();
    const { clientX, clientY } = event;
    closeToCard();
    shown?.card.dispatchEvent(
      new globalThis.MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX, clientY }),
    );
  }

  return (
    <div
      onPointerMove={onPointerMove}
      onPointerDown={wait}
      onPointerLeave={() => {
        wait();
        over.current = null;
      }}
      onKeyDown={onKeyDown}
    >
      {children}
      {shown && item !== undefined && (
        <Popover.Root key={shown.key} open={open !== undefined} onOpenChange={(next) => !next && close()}>
          <Popover.Portal>
            <Popover.Positioner
              anchor={shown.card}
              positionMethod="fixed"
              // Its middle on the middle of the card, and all of it in the window.
              sideOffset={({ anchor, positioner }) => -(anchor.height + positioner.height) / 2}
              collisionAvoidance={{ side: 'shift', align: 'shift' }}
              collisionPadding={8}
            >
              <Popover.Popup
                ref={popup}
                aria-labelledby={`${list}title`}
                initialFocus={shown.byKey}
                finalFocus={() => {
                  const focused = document.activeElement;
                  // What a press in it opened may have the focus by then.
                  if (focused !== document.body && !popup.current?.contains(focused)) return false;
                  return shown.byKey && shown.card.isConnected ? shown.card : false;
                }}
                onPointerOver={(event) => {
                  within.current = event.nativeEvent;
                }}
                // The page under it does not get the wheel, so it makes way.
                onWheel={close}
                onContextMenu={onContextMenu}
                className="origin-center overflow-hidden rounded-md bg-surface-4 text-body text-text shadow-raised transition-[opacity,scale] duration-(--duration-preview) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:scale-(--from) data-starting-style:opacity-0 light:border light:border-border"
                style={{ width: shown.width, '--from': shown.from } as React.CSSProperties}
              >
                <Preview value={{ titleId: `${list}title`, close: closeToCard }}>
                  {/* Its own: that of the list is drawn before the preview, and so under it. */}
                  <SharedTooltip>{preview(item)}</SharedTooltip>
                </Preview>
              </Popover.Popup>
            </Popover.Positioner>
          </Popover.Portal>
        </Popover.Root>
      )}
    </div>
  );
}
