// SPDX-License-Identifier: GPL-3.0-or-later
// The entries of CHANGELOG.md, made by the plugin in vite.config.ts.
declare module 'virtual:changelog' {
  const entries: import('../scripts/changelog.mjs').ChangelogEntry[];
  export default entries;
}
