// SPDX-License-Identifier: GPL-3.0-or-later
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import type { ToolStatus } from '../../api/bindings/ToolStatus';
import { Switch } from '../../components/ui/Switch';
import { useSetting } from './useSetting';

/** "Site protection help" (docs/09). Only where there is something to switch. */
export function HelperSwitch({ tool }: { tool: ToolStatus }) {
  const { t } = useTranslation('setup');
  const { value, write, error } = useSetting('engine.use_curl_impersonate');
  const id = useId();
  const hasCopy = tool.place !== 'missing' || tool.managed !== null || tool.user_path !== null;
  if (!hasCopy && value === 'auto') return null;
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <p id={`${id}-label`} className="text-label">
          {t('tools.use.label')}
        </p>
        <p id={`${id}-help`} className="text-caption text-text-secondary">
          {t('tools.use.help')}
        </p>
        {error && (
          <p role="alert" className="text-caption">
            {error}
          </p>
        )}
      </div>
      <Switch
        aria-labelledby={`${id}-label`}
        aria-describedby={`${id}-help`}
        checked={value === 'auto'}
        onChange={(on) => write(on ? 'auto' : 'off')}
      />
    </div>
  );
}
