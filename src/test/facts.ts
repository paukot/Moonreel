// SPDX-License-Identifier: GPL-3.0-or-later

/** Finds a line of facts, each an element of its own, by all of its words. */
export const facts = (line: string) => (_: string, element: Element | null) =>
  element?.textContent === line && [...element.children].every((child) => child.textContent !== line);
