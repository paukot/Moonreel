// SPDX-License-Identifier: GPL-3.0-or-later
// What holds for the whole app, whatever the screen.
import { ControllerHintBar } from '../components/ControllerHintBar';
import { OnScreenKeyboard } from '../components/OnScreenKeyboard';
import { Toaster } from '../components/ui/Toast';
import { useSessionMirror } from '../features/player/useSessionMirror';
import { useNotificationsMirror } from '../features/notifications/useNotificationsMirror';
import { useTrackersMirror } from '../features/trackers/useTrackersMirror';
import { useAppUpdateMirror } from '../features/updates/useAppUpdateMirror';
import { useGamepad } from '../nav/useGamepad';
import { useHostConnection } from './connection';
import { useBootstrap, useSettings } from './queries';
import { SetupGate } from './SetupGate';
import { isSetupDue } from './setupState';
import { useAppearance } from './useAppearance';
import { useHeadingFocus } from './useHeadingFocus';
import { useHostToasts } from './useHostToasts';
import { useLanguage } from './useLanguage';
import { useScreenPreload } from './useScreenPreload';
import { useShortcuts } from './useShortcuts';
import { useShowWindow } from './useShowWindow';
import { useStartScreen } from './useStartScreen';

export function Root() {
  const settings = useSettings();
  useLanguage(settings.data?.['ui.language']);
  useAppearance(settings.data?.['ui.theme'], settings.data?.['ui.reduce_motion'], settings.data?.['ui.text_scale']);
  // What says whether the setup or the app is drawn.
  const bootstrap = useBootstrap();
  useStartScreen(settings.data?.['ui.start_screen'], bootstrap.isFetched ? isSetupDue(bootstrap.data) : undefined);
  const hearsToasts = useHostToasts();
  const hearsUpdates = useAppUpdateMirror();
  // After the appearance, so that the first frame seen has it. And with this the host starts to
  // hand on what it has to tell.
  useShowWindow(!settings.isPending && bootstrap.isFetched && hearsToasts && hearsUpdates);
  useHostConnection();
  useSessionMirror();
  useNotificationsMirror();
  useTrackersMirror();
  useShortcuts();
  useHeadingFocus();
  useScreenPreload();
  useGamepad(
    settings.data?.['ui.controller_mode'],
    bootstrap.data?.steam_gaming_mode,
    settings.data?.['playback.seek_small'],
    settings.data?.['playback.seek_large'],
  );

  return (
    <>
      <SetupGate />
      <Toaster />
      <ControllerHintBar />
      <OnScreenKeyboard />
    </>
  );
}
