// SPDX-License-Identifier: GPL-3.0-or-later
import { useSettings } from '../../app/queries';

/** "Site protection help" is off: what Moonreel has of the helper is not used (docs/09). */
export const useHelperOff = () => useSettings().data?.['engine.use_curl_impersonate'] === 'off';
