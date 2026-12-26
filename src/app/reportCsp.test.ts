// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { reportCspViolations } from './reportCsp';

afterEach(clearMocks);

function violation(blockedURI: string) {
  // jsdom has no SecurityPolicyViolationEvent.
  return Object.assign(new Event('securitypolicyviolation'), { blockedURI, effectiveDirective: 'img-src' });
}

it('writes each blocked thing to the host log once', () => {
  const logged: unknown[] = [];
  mockIPC((command, args) => {
    logged.push([command, args]);
    return null;
  });
  reportCspViolations();

  document.dispatchEvent(violation('https://example.invalid/a.png'));
  document.dispatchEvent(violation('https://example.invalid/a.png'));
  document.dispatchEvent(violation(''));

  expect(logged).toEqual([
    ['app_log', { level: 'warn', message: 'content security policy blocked https://example.invalid/a.png (img-src)' }],
    ['app_log', { level: 'warn', message: 'content security policy blocked inline content (img-src)' }],
  ]);
});
