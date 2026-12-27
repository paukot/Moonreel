// SPDX-License-Identifier: GPL-3.0-or-later
// Who sees which: until the first-run setup is finished, the app is that setup, and after it
// the setup is gone (docs/02, First-run setup).
import { Navigate, Outlet, useLocation } from 'react-router';
import { useBootstrap } from './queries';

export const SETUP_PAGE = '/setup';

export function SetupGate() {
  // The first answer only. One that failed is asked for again by whoever reads it next, and
  // waiting for that too would take the reader away and put it back without end.
  const { data, isFetched } = useBootstrap();
  const { pathname } = useLocation();
  // Nothing is drawn until it is known which it is: a screen of the app would start to load.
  if (!isFetched) return null;
  // Without an answer, or with data that cannot be read, nothing can be recorded, and whoever
  // is sent to the setup could never leave it.
  const unrecorded = !data || Boolean(data.storage_error);
  const done = unrecorded || data.setup.completed;
  if (pathname === SETUP_PAGE) return done ? <Navigate to="/" replace /> : <Outlet />;
  // The gallery of development builds is no part of the app.
  return done || pathname.startsWith('/dev/') ? <Outlet /> : <Navigate to={SETUP_PAGE} replace />;
}
