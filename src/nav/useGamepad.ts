// SPDX-License-Identifier: GPL-3.0-or-later
// Subscribes to host `moonreel://input/gamepad` events and maps them to spatial navigation,
// player controls, and the on-screen keyboard (docs/14-i18n-and-accessibility.md).
import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { AutoOnOff } from '../api/bindings/AutoOnOff';
import type { GamepadEvent } from '../api/bindings/GamepadEvent';
import { commands } from '../api/commands';
import { onHostEvent } from '../api/events';
import { isFullscreen, setFullscreen, toggleFullscreen } from '../api/window';
import { focusSearch } from '../app/search';
import { layerIsOpen } from '../app/useShortcuts';
import { usePlayerStore } from '../features/player/store';
import { useInputModeStore } from './inputMode';
import { moveSpatialFocus } from './spatial';

const TOP_BAR_ROUTES = ['/', '/library', '/discover', '/schedule', '/watchlist', '/history'] as const;
const NON_TEXT_TYPES = new Set(['button', 'checkbox', 'radio', 'range', 'reset', 'submit', 'file', 'hidden']);

function isEditableField(el: Element | null): el is HTMLInputElement | HTMLTextAreaElement {
  if (el instanceof HTMLTextAreaElement) return !el.readOnly && !el.disabled;
  if (el instanceof HTMLInputElement) return !el.readOnly && !el.disabled && !NON_TEXT_TYPES.has(el.type);
  return false;
}

function scrollPage(deltaY: number): void {
  const main = document.querySelector('main');
  if (main && main.scrollHeight > main.clientHeight) {
    main.scrollBy({ top: deltaY, behavior: 'smooth' });
  } else {
    window.scrollBy({ top: deltaY, behavior: 'smooth' });
  }
}

export function useGamepad(
  controllerMode: AutoOnOff | undefined,
  steamGamingMode: boolean | undefined,
  seekSmall = 10,
  seekLarge = 85,
): void {
  const navigate = useNavigate();
  const { pathname } = useLocation();

  // Apply pinned controller mode (`on`) or auto-enable in SteamOS Gaming Mode.
  useEffect(() => {
    const store = useInputModeStore.getState();
    if (controllerMode === 'on') {
      store.setPinnedController(true);
    } else {
      store.setPinnedController(false);
      if (controllerMode === 'auto' && steamGamingMode) {
        store.setMode('controller');
      }
    }
  }, [controllerMode, steamGamingMode]);

  const pathnameRef = useRef(pathname);
  useEffect(() => {
    pathnameRef.current = pathname;
  }, [pathname]);

  useEffect(() => {
    if (controllerMode === 'off') return;

    const handle = (event: GamepadEvent) => {
      if (!event.pressed) return;
      const store = useInputModeStore.getState();
      store.setMode('controller');

      const onWatch = pathnameRef.current.startsWith('/watch');
      if (onWatch && !layerIsOpen() && !store.oskTarget) {
        const snapshot = usePlayerStore.getState().snapshot;
        switch (event.action) {
          case 'a':
            void commands.player_command('toggle_pause').catch(() => undefined);
            return;
          case 'b':
            void isFullscreen()
              .then((fs) => {
                if (fs) {
                  return setFullscreen(false);
                }
                void navigate(-1);
                return undefined;
              })
              .catch(() => {
                void navigate(-1);
              });
            return;
          case 'left':
            void commands.player_command({ seek_by: -seekSmall }).catch(() => undefined);
            return;
          case 'right':
            void commands.player_command({ seek_by: seekSmall }).catch(() => undefined);
            return;
          case 'lt':
            void commands.player_command({ seek_by: -seekLarge }).catch(() => undefined);
            return;
          case 'rt':
            void commands.player_command({ seek_by: seekLarge }).catch(() => undefined);
            return;
          case 'up':
            if (snapshot) {
              if (snapshot.muted) {
                void commands.player_command({ set_muted: false }).catch(() => undefined);
              }
              void commands.player_command({ set_volume: Math.min(100, snapshot.volume + 5) }).catch(() => undefined);
            }
            return;
          case 'down':
            if (snapshot) {
              if (snapshot.muted) {
                void commands.player_command({ set_muted: false }).catch(() => undefined);
              }
              void commands.player_command({ set_volume: Math.max(0, snapshot.volume - 5) }).catch(() => undefined);
            }
            return;
          case 'x':
            if (snapshot?.skip_offer) {
              void commands.player_command('skip_segment').catch(() => undefined);
            } else if (snapshot) {
              void commands
                .player_command({ set_subtitles_visible: !snapshot.subtitles_visible })
                .catch(() => undefined);
            }
            return;
          case 'left_stick_click':
            if (snapshot) {
              void commands.player_command({ set_muted: !snapshot.muted }).catch(() => undefined);
            }
            return;
          case 'start':
            void commands.player_command('pause').catch(() => undefined);
            return;
          case 'select':
            void toggleFullscreen().catch(() => undefined);
            return;
          default:
            break;
        }
      }

      switch (event.action) {
        case 'up':
        case 'down':
        case 'left':
        case 'right':
          moveSpatialFocus(event.action);
          break;
        case 'a': {
          const el = document.activeElement;
          if (!store.oskTarget && isEditableField(el)) {
            store.openOsk(el);
          } else if (el instanceof HTMLElement) {
            el.click();
          }
          break;
        }
        case 'b': {
          if (store.oskTarget) {
            store.closeOsk();
          } else if (layerIsOpen()) {
            (document.activeElement ?? document.body).dispatchEvent(
              new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
            );
          } else {
            void navigate(-1);
          }
          break;
        }
        case 'y':
          if (!store.oskTarget) focusSearch();
          break;
        case 'start':
          if (store.oskTarget) {
            store.closeOsk();
          } else {
            void navigate('/settings');
          }
          break;
        case 'select':
          store.toggleHintBar();
          break;
        case 'lb':
        case 'rb': {
          if (layerIsOpen() || store.oskTarget) break;
          const idx = TOP_BAR_ROUTES.indexOf(pathnameRef.current as (typeof TOP_BAR_ROUTES)[number]);
          if (idx >= 0) {
            const delta = event.action === 'rb' ? 1 : -1;
            const next = TOP_BAR_ROUTES[(idx + delta + TOP_BAR_ROUTES.length) % TOP_BAR_ROUTES.length];
            if (next) void navigate(next);
          }
          break;
        }
        case 'lt':
          scrollPage(-360);
          break;
        case 'rt':
          scrollPage(360);
          break;
        case 'scroll_up':
          scrollPage(-180);
          break;
        case 'scroll_down':
          scrollPage(180);
          break;
        default:
          break;
      }
    };

    const listening = onHostEvent('moonreel://input/gamepad', handle);
    listening.catch(() => undefined);

    return () => {
      void listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [controllerMode, navigate, seekLarge, seekSmall]);
}
