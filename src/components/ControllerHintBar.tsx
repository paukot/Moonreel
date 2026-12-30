// SPDX-License-Identifier: GPL-3.0-or-later
// What the buttons of the controller do where the focus is now (docs/14, Controller mapping).
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation } from 'react-router';
import { SETUP_PAGE } from '../app/setupState';
import { PAGES } from '../app/pages';
import { useBootstrap, useSettings } from '../app/queries';
import { layerIsOpen } from '../app/useShortcuts';
import { usePlayerStore } from '../features/player/store';
import { actionsOf } from '../nav/actions';
import { useInputModeStore } from '../nav/inputMode';
import { hasPlayer } from '../nav/spatial';
import { PadGlyph, type PadButton } from './PadGlyph';
import { useHeightVariable } from './useHeightVariable';

export function ControllerHintBar() {
  const mode = useInputModeStore((s) => s.mode);
  const visible = useInputModeStore((s) => s.hintBarVisible);
  const oskOpen = useInputModeStore((s) => s.oskTarget !== null);

  return mode === 'controller' && visible && !oskOpen ? <Hints /> : null;
}

const readFocus = () => ({ ...actionsOf(document.activeElement), layered: layerIsOpen(), plays: hasPlayer() });

/** What the focused element can do. A layer that opens or closes moves the focus too. */
function useFocusedActions() {
  const [actions, setActions] = useState(readFocus);
  useEffect(() => {
    let frame = 0;
    // A layer is marked open or closed around the move of the focus, not always before it.
    const read = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setActions(readFocus()));
    };
    document.addEventListener('focusin', read);
    document.addEventListener('focusout', read);
    read();
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener('focusin', read);
      document.removeEventListener('focusout', read);
    };
  }, []);
  return actions;
}

interface Hint {
  buttons: readonly PadButton[];
  label: string;
}

function useHints(): Hint[] {
  const { t } = useTranslation('common');
  const { pathname } = useLocation();
  const { types, show, menu, layered, plays } = useFocusedActions();
  const player = useInputModeStore((s) => s.player);
  const skips = usePlayerStore((s) => !!s.snapshot?.skip_offer);

  if (player === 'steers' && !layered) {
    return [
      { buttons: ['a'], label: t('controller.pause') },
      { buttons: ['b'], label: t('controller.back') },
      { buttons: ['x'], label: skips ? t('controller.skip') : t('controller.subtitles') },
      { buttons: ['y'], label: t('controller.controls') },
      { buttons: ['lt', 'rt'], label: t('controller.seek') },
    ];
  }
  const select = { buttons: ['a'], label: types ? t('controller.type') : t('controller.select') } as const;
  if (layered) return [select, { buttons: ['b'], label: t('close') }];
  const back = { buttons: ['b'], label: t('controller.back') } as const;
  // The setup has no search, and the settings are behind it.
  if (pathname === SETUP_PAGE) return [select, back];
  return [
    select,
    back,
    ...(show === undefined ? [] : [{ buttons: ['x'], label: t('controller.edit') } as const]),
    { buttons: ['y'], label: t('controller.search') },
    ...(PAGES.some(({ path }) => path === pathname)
      ? [{ buttons: ['lb', 'rb'], label: t('controller.tabs') } as const]
      : []),
    ...(plays ? [{ buttons: ['left_stick_click'], label: t('controller.player') } as const] : []),
    { buttons: ['start'], label: menu ? t('controller.menu_of') : t('controller.settings') },
  ];
}

function Hints() {
  const { t } = useTranslation('common');
  const bar = useRef<HTMLDivElement>(null);
  // The shell and the toasts end above it.
  useHeightVariable(bar, '--hint-bar-height');
  const hints = useHints();
  const chosen = useSettings().data?.['ui.gamepad_glyphs'] ?? 'auto';
  const onDeck = useBootstrap().data?.steam_gaming_mode;
  const used = useInputModeStore((s) => s.make);
  const make = chosen === 'auto' ? (used ?? (onDeck ? 'steamdeck' : 'xbox')) : chosen;

  return (
    <div
      ref={bar}
      role="group"
      aria-label={t('controller.hints_label')}
      className="pointer-events-none fixed inset-x-0 bottom-0 z-(--z-video) flex flex-wrap items-center justify-center gap-x-6 gap-y-1 border-t border-border bg-surface-1 px-4 py-2 text-caption text-text-secondary"
    >
      {hints.map(({ buttons, label }) => (
        <span key={buttons[0]} className="flex items-center gap-2 whitespace-nowrap">
          <span className="flex gap-1">
            {buttons.map((button) => (
              <PadGlyph key={button} button={button} make={make} />
            ))}
          </span>
          <span>{label}</span>
        </span>
      ))}
    </div>
  );
}
