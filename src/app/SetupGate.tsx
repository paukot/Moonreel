// SPDX-License-Identifier: GPL-3.0-or-later
// Who sees which: until the first-run setup is finished, the app is that setup, and after it
// the setup is gone (docs/02, First-run setup).
import { Navigate, Outlet, useLocation } from 'react-router';
import type { Bootstrap } from '../api/bindings/Bootstrap';
import { useBootstrap } from './queries';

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
  const due = isSetupDue(data);
  if (pathname === SETUP_PAGE) return due ? <Outlet /> : <Navigate to="/" replace />;
  // The gallery of development builds is no part of the app.
  return !due || pathname.startsWith('/dev/') ? <Outlet /> : <Navigate to={SETUP_PAGE} replace />;
}
