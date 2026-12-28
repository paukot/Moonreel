// SPDX-License-Identifier: GPL-3.0-or-later
// The switches that stand beside the tools they are about, on the Tools page and in step 2.
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ToolStatus } from '../../api/bindings/ToolStatus';
import { Switch } from '../../components/ui/Switch';
import { useSetting } from './useSetting';

function ToolSwitch(props: {
  label: string;
  help: string;
  error: string | undefined;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <p id={`${id}-label`} className="text-label">
          {props.label}
        </p>
        <p id={`${id}-help`} className="text-caption text-text-secondary">
          {props.help}
        </p>
        {props.error && (
          <p role="alert" className="text-caption">
            {props.error}
          </p>
        )}
      </div>
      <Switch
        aria-labelledby={`${id}-label`}
        aria-describedby={`${id}-help`}
        checked={props.checked}
        onChange={props.onChange}
      />
    </div>
  );
}

/** "Site protection help" (docs/09). Only where there is something to switch. */
export function HelperSwitch({ tool }: { tool: ToolStatus }) {
  const { t } = useTranslation('setup');
  const { value, write, error } = useSetting('engine.use_curl_impersonate');
  const hasCopy = tool.place !== 'missing' || tool.managed !== null || tool.user_path !== null;
  if (!hasCopy && value === 'auto') return null;
  return (
    <ToolSwitch
      label={t('tools.use.label')}
      help={t('tools.use.help')}
      error={error}
      checked={value === 'auto'}
      onChange={(on) => write(on ? 'auto' : 'off')}
    />
  );
}

/** "Use the Flatpak of mpv" (docs/09), where it is what keeps mpv from being found. */
export function FlatpakSwitch({ mpv }: { mpv: ToolStatus }) {
  const { t } = useTranslation('settings');
  const { value, write, error } = useSetting('players.mpv_flatpak');
  // It stays once it was in the way, so that it can be turned back.
  const [isShown, setShown] = useState(false);
  if (!isShown && value && mpv.place !== 'found') setShown(true);
  if (!isShown) return null;
  return (
    <ToolSwitch
      label={t('players.flatpak.label')}
      help={t('players.flatpak.also')}
      error={error}
      checked={value}
      onChange={write}
    />
  );
}
