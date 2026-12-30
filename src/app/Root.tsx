// SPDX-License-Identifier: GPL-3.0-or-later
// What holds for the whole app, whatever the screen.
import { lazy, Suspense } from 'react';
import { ControllerHintBar } from '../components/ControllerHintBar';
import { OnScreenKeyboard } from '../components/OnScreenKeyboard';
import { Toaster } from '../components/ui/Toast';
import { useListStore } from '../features/library/listStore';
import { useOfferToRate } from '../features/library/useOfferToRate';
import { useScanProgressListener } from '../features/local/scanStore';
import { useSessionMirror } from '../features/player/useSessionMirror';
import { useNotificationsMirror } from '../features/notifications/useNotificationsMirror';
import { useTrackersMirror } from '../features/trackers/useTrackersMirror';
import { useAppUpdateMirror } from '../features/updates/useAppUpdateMirror';
import { useArrowKeys } from '../nav/keys';
import { useGamepad } from '../nav/useGamepad';
import { useHostConnection } from './connection';
import { loadWords } from './i18n';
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

/** With its words. A page that waited for them would be gone for a moment. */
const ListDialogs = lazy(async () => {
  const [dialogs] = await Promise.all([import('../features/library/ListDialogs'), loadWords(['library'])]);
  return { default: dialogs.ListDialogs };
});

export function Root() {
  const settings = useSettings();
  const asksOfList = useListStore(({ editing, again }) => editing !== null || again !== null);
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
  useOfferToRate();
  useNotificationsMirror();
  useScanProgressListener();
  useTrackersMirror();
  useShortcuts();
  useArrowKeys();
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
      {asksOfList && (
        <Suspense fallback={null}>
          <ListDialogs />
        </Suspense>
      )}
      <Toaster />
      <ControllerHintBar />
      <OnScreenKeyboard />
    </>
  );
}
