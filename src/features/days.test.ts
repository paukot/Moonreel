// SPDX-License-Identifier: GPL-3.0-or-later
import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import { dayBefore, dayOf, daysAfter, mondayOf } from './days';

// A zone whose clocks change, so that two of its days a year are not 24 hours long.
beforeAll(() => {
  vi.stubEnv('TZ', 'Europe/Warsaw');
});
afterAll(() => {
  vi.unstubAllEnvs();
});

it.each([
  // The clocks go forward on 29 March 2026 and back on 25 October 2026.
  [new Date(Date.UTC(2026, 2, 29, 22, 30)), '2026-2-29'],
  [new Date(Date.UTC(2026, 9, 25, 23, 30)), '2026-9-25'],
])('takes the day before by the calendar, also after a day of another length', (justAfterMidnight, yesterday) => {
  expect(justAfterMidnight.getHours()).toBeLessThan(2);
  expect(dayOf(dayBefore(justAfterMidnight))).toBe(yesterday);
});

it('begins a week on Monday, a week with a day of another length too', () => {
  const sunday = new Date(2026, 2, 29, 12);

  expect(dayOf(mondayOf(sunday))).toBe('2026-2-23');
  expect(daysAfter(mondayOf(sunday), 7).getHours()).toBe(0);
  expect(dayOf(mondayOf(new Date(2026, 2, 30)))).toBe('2026-2-30');
});
