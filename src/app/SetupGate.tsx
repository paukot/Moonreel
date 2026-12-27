// SPDX-License-Identifier: GPL-3.0-or-later
// Who sees which: until the first-run setup is finished, the app is that setup, and after it
// the setup is gone (docs/02, First-run setup).
import { Navigate, Outlet, useLocation } from 'react-router';
import type { Bootstrap } from '../api/bindings/Bootstrap';
import { useBootstrap } from './queries';
import { storageFailure, StorageScreen } from './StorageScreen';

export const SETUP_PAGE = '/setup';

/**
 * Whether the app is the setup now. Without an answer, or with data that cannot be read, nothing
 * can be recorded, and whoever is sent to the setup could never leave it.
 */
export const isSetupDue = (data: Bootstrap | undefined) =>
  Boolean(data && !data.storage_error && !data.setup.completed);

export function SetupGate() {
  // The first answer only. One that failed is asked for again by whoever reads it next, and
  // waiting for that too would take the reader away and put it back without end.
  const { data, isFetched } = useBootstrap();
  const { pathname } = useLocation();
  // Nothing is drawn until it is known which it is: a screen of the app would start to load.
  if (!isFetched) return null;
  // Before the setup: without a database there is nothing that could be set up.
  const failure = storageFailure(data);
  if (failure) return <StorageScreen error={failure} backupDate={data?.backup_date} />;
  const due = isSetupDue(data);
  // A redirect navigates once for each time it is mounted. Keyed by the address, one that
  // another navigation has superseded is made again.
  const to = (path: string) => <Navigate key={pathname} to={path} replace />;
  if (pathname === SETUP_PAGE) return due ? <Outlet /> : to('/');
  // The gallery of development builds is no part of the app.
  return !due || pathname.startsWith('/dev/') ? <Outlet /> : to(SETUP_PAGE);
}
