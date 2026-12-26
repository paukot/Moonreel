// SPDX-License-Identifier: GPL-3.0-or-later
import { commands } from '../api/commands';

/** A release build has no dev tools: its log is where a blocked style or script shows up. */
export function reportCspViolations(): void {
  // Once per cause, so that a violation the report itself raises cannot start a loop.
  const seen = new Set<string>();
  document.addEventListener('securitypolicyviolation', (event) => {
    const blocked = event.blockedURI || 'inline content';
    const message = `content security policy blocked ${blocked} (${event.effectiveDirective})`;
    if (seen.has(message)) return;
    seen.add(message);
    // There is nowhere left to report a report that failed.
    commands.app_log('warn', message).catch(() => undefined);
  });
}
