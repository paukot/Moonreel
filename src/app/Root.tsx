// SPDX-License-Identifier: GPL-3.0-or-later
// What holds for the whole app, whatever the screen.
import { Suspense } from 'react';
import { Toaster } from '../components/ui/Toast';
import { CloseQuestion } from '../features/downloads/CloseQuestion';
import { DownloadAnnouncer } from '../features/downloads/DownloadAnnouncer';
import { useDownloadsMirror } from '../features/downloads/useDownloadsMirror';
import { useEngineMirror } from '../features/engine/useEngineMirror';
import { useSessionMirror } from '../features/player/useSessionMirror';
import { useSetupMirror } from '../features/setup/useSetupMirror';
import { useHostConnection } from './connection';
import { useBootstrap, useSettings } from './queries';
import { isSetupDue, SetupGate } from './SetupGate';
import { useAppearance } from './useAppearance';
import { useHeadingFocus } from './useHeadingFocus';
import { useHostNavigation } from './useHostNavigation';
import { useHostToasts } from './useHostToasts';
import { useLanguage } from './useLanguage';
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
  const hearsEngine = useEngineMirror();
  // After the appearance, so that the first frame seen has it. And with this the host starts to
  // hand on what it has to tell.
  useShowWindow(!settings.isPending && bootstrap.isFetched && hearsToasts && hearsEngine);
  useHostConnection();
  useHostNavigation();
  useSessionMirror();
  useDownloadsMirror();
  useSetupMirror();
  useShortcuts();
  useHeadingFocus();

  return (
    <>
      <SetupGate />
      {/* On every screen: the window can be closed from any of them. */}
      <Suspense>
        <CloseQuestion />
      </Suspense>
      <Toaster />
      <DownloadAnnouncer />
    </>
  );
}
