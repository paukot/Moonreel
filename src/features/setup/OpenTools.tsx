// SPDX-License-Identifier: GPL-3.0-or-later
// The way from an error to the settings page of the players, where it can be mended.
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate } from 'react-router';
import type { CommandError } from '../../api/bindings/CommandError';
import { SETUP_PAGE } from '../../app/setupState';
import { Button } from '../../components/ui/Button';

const TOOLS_PAGE = '/settings/players';

/** The errors that a missing or broken player is the matter of (docs/10, Catalogue). */
const ABOUT_TOOLS = new Set(['player.no_backend']);

interface Props {
  error: Pick<CommandError, 'code'>;
  /** Closes what the error is shown in, where that would stay over the page. */
  onLeave?: () => void;
}

/** Nothing for an error that no tool is the matter of. */
export function OpenTools({ error, onLeave }: Props) {
  return ABOUT_TOOLS.has(error.code) ? <Way onLeave={onLeave} /> : null;
}

function Way({ onLeave }: Pick<Props, 'onLeave'>) {
  const { t } = useTranslation('common');
  const navigate = useNavigate();
  const { pathname } = useLocation();
  // There is nowhere to go from the page itself, and no way out of the setup.
  if (pathname === TOOLS_PAGE || pathname === SETUP_PAGE) return null;

  return (
    <Button
      onClick={() => {
        onLeave?.();
        void navigate(TOOLS_PAGE);
      }}
    >
      {t('open_tools')}
    </Button>
  );
}
