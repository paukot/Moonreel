// SPDX-License-Identifier: GPL-3.0-or-later
// The way from an error to the row of the Tools page that can mend it.
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate } from 'react-router';
import type { CommandError } from '../../api/bindings/CommandError';
import { SETUP_PAGE } from '../../app/setupState';
import { Button } from '../../components/ui/Button';
import { rowOfError, TOOLS_PAGE } from './errorTool';
import type { RowId } from './tools';

interface Props {
  error: Pick<CommandError, 'code' | 'params'>;
  /** Closes what the error is shown in, where that would stay over the page. */
  onLeave?: () => void;
}

/** Nothing for an error that no tool is the matter of. */
export function OpenTools({ error, onLeave }: Props) {
  const row = rowOfError(error);
  return row ? <Way code={error.code} row={row} onLeave={onLeave} /> : null;
}

function Way({ code, row, onLeave }: { code: string; row: RowId; onLeave?: () => void }) {
  const { t } = useTranslation(['common', 'errors']);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  // There is nowhere to go from the page itself, and no way out of the setup.
  if (pathname === TOOLS_PAGE || pathname === SETUP_PAGE) return null;

  const label = code === 'downloads.tool_missing' ? t('errors:downloads.tool_missing.action') : t('common:open_tools');
  return (
    <Button
      onClick={() => {
        onLeave?.();
        void navigate(TOOLS_PAGE, { state: { focus: `tool-${row}` } });
      }}
    >
      {label}
    </Button>
  );
}
