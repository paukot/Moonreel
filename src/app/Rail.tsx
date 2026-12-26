// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { NavLink, useLocation } from 'react-router';
import { cn } from '../components/ui/cn';
import { RAIL } from './rail';

export function Rail() {
  const { t } = useTranslation(['nav', 'a11y']);
  const { pathname } = useLocation();
  return (
    <nav aria-label={t('a11y:main_navigation')} className="flex w-18 shrink-0 flex-col bg-surface-1 py-2">
      <ul className="flex flex-1 flex-col items-center gap-2">
        {RAIL.map(({ path, label, Icon }) => (
          <li key={path} className="last:mt-auto">
            <NavLink
              to={path}
              // Every address begins with that of Home.
              end={path === '/'}
              // At a page of the screen it is open already: going to it would add to the history,
              // and Back would seem dead.
              onClick={(event) => {
                if (pathname.startsWith(`${path}/`)) event.preventDefault();
              }}
              className={({ isActive }) =>
                cn(
                  'flex min-h-14 w-16 flex-col items-center justify-center gap-1 rounded-md py-1 text-center text-caption wrap-anywhere',
                  isActive ? 'bg-accent-subtle text-accent' : 'text-text-muted hover:bg-surface-3 hover:text-text',
                )
              }
            >
              <Icon className="size-6" />
              {t(label)}
            </NavLink>
          </li>
        ))}
      </ul>
    </nav>
  );
}
