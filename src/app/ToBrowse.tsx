// SPDX-License-Identifier: GPL-3.0-or-later
import { Navigate, useLocation } from 'react-router';

/** For the screens that Browse has taken the place of. Their parameters mean the same there. */
export function ToBrowse() {
  return <Navigate to={{ pathname: '/browse', search: useLocation().search }} replace />;
}
