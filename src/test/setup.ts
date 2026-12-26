// SPDX-License-Identifier: GPL-3.0-or-later
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';
import { startI18n } from '../app/i18n';

// The tests of scripts/ run without a page, and have nothing to translate.
if (typeof document !== 'undefined') await startI18n('en');

// Testing Library only unmounts by itself when Vitest exposes its globals.
afterEach(cleanup);
