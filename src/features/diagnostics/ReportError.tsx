// SPDX-License-Identifier: GPL-3.0-or-later
// What can be done about a failure inside Moonreel itself: hand on what it knows (docs/10).
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import { ExportDiagnosticsDialog } from './ExportDiagnosticsDialog';

const INTERNAL = ['app.internal', 'engine.internal'];

/** Nothing for an error that has another cause. */
export function ReportError({ code }: { code: string }) {
  const { t } = useTranslation('common');
  if (!INTERNAL.includes(code)) return null;
  return <ExportDiagnosticsDialog trigger={<Button>{t('diagnostics.open')}</Button>} />;
}
