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
import { PAGES } from '../app/pages';
import { openSearch } from '../app/search';
import { layerIsOpen } from '../app/useShortcuts';
import { usePlayerStore } from '../features/player/store';
import { editEntry } from '../features/library/listStore';
import { actionsOf } from './actions';
import { useInputModeStore } from './inputMode';
import { press, sendKey } from './keys';
import { activeNavScope, scrollerOf, scrollView, switchToPlayer } from './spatial';

const NON_TEXT_TYPES = new Set(['button', 'checkbox', 'radio', 'range', 'reset', 'submit', 'file', 'hidden']);

function isEditableField(el: Element | null): el is HTMLInputElement | HTMLTextAreaElement {
  if (el instanceof HTMLTextAreaElement) return !el.readOnly && !el.disabled;
  if (el instanceof HTMLInputElement) return !el.readOnly && !el.disabled && !NON_TEXT_TYPES.has(el.type);
  return false;
}

const scrollPage = (by: number) => scrollView(scrollerOf(document.activeElement, activeNavScope()), by);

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
      if (store.make !== event.make) useInputModeStore.setState({ make: event.make });

      const layered = layerIsOpen();
      if (store.player === 'browses' && event.action === 'b' && !layered && !store.oskTarget) {
        useInputModeStore.setState({ player: 'steers' });
        return;
      }
      if (store.player === 'steers' && !layered && !store.oskTarget) {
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
          case 'y':
            useInputModeStore.setState({ player: 'browses' });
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
          press(event.action, event.repeat);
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
          // Back means the same everywhere: src/app/useShortcuts.ts has the rules of Escape.
          if (store.oskTarget) store.closeOsk();
          else sendKey('Escape');
          break;
        }
        case 'x': {
          const focused = document.activeElement;
          const { show } = actionsOf(focused);
          if (show === undefined || layered || !(focused instanceof HTMLElement)) break;
          // What had the focus may be gone by the time the editor closes.
          editEntry(show, () => (focused.isConnected ? focused : null));
          break;
        }
        case 'y':
          if (!store.oskTarget && !layered) openSearch();
          break;
        case 'start':
          if (store.oskTarget) {
            store.closeOsk();
          } else if (layered) {
            break;
          } else if (actionsOf(document.activeElement).menu) {
            sendKey('ContextMenu');
          } else {
            void navigate('/settings');
          }
          break;
        case 'left_stick_click':
          if (!layered && !store.oskTarget) switchToPlayer();
          break;
        case 'select':
          store.toggleHintBar();
          break;
        case 'lb':
        case 'rb': {
          if (layered || store.oskTarget) break;
          const idx = PAGES.findIndex(({ path }) => path === pathnameRef.current);
          if (idx >= 0) {
            const delta = event.action === 'rb' ? 1 : -1;
            const next = PAGES[(idx + delta + PAGES.length) % PAGES.length];
            if (next) void navigate(next.path);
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
