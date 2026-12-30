// SPDX-License-Identifier: GPL-3.0-or-later
// Who sees which: until the first-run setup is finished, the app is that setup, and after it
// the setup is gone (docs/02, First-run setup).
import { Navigate, Outlet, useLocation } from 'react-router';
import { LocalAvailability } from '../features/local/LocalAvailability';
import { useBootstrap } from './queries';
import { isSetupDue, SETUP_PAGE } from './setupState';
import { storageFailure } from './storageFailure';
import { StorageScreen } from './StorageScreen';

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
  if (due && !pathname.startsWith('/dev/')) return to(SETUP_PAGE);
  return (
    <LocalAvailability>
      <Outlet />
    </LocalAvailability>
  );
}
