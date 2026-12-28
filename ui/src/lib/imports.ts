/** Choices of past imports, so that the next file of the same origin needs none. */
import type { ImportChoices, ImportTable } from "./api";

const KEY = "imports";
/** Origins to remember. */
const MAX = 20;

interface Remembered {
  /** Names of the columns: they tell where a file comes from. */
  header: string;
  choices: ImportChoices;
}

/** The choices made for the last file with the same columns, or else those that this one suggests. */
export function recall(
  table: ImportTable,
  suggested: ImportChoices,
): ImportChoices {
  const header = headerOf(table);
  const known = load().find((other) => other.header === header);
  return known ? { ...suggested, ...known.choices } : suggested;
}

/** Without a header, nothing tells where a file comes from: its choices are not remembered. */
export function remember(table: ImportTable, choices: ImportChoices): void {
  const header = headerOf(table);
  if (header === null) return;
  // Rows are those of this file only.
  const latest: Remembered = {
    header,
    choices: { ...choices, doubtful: false, rows: {} },
  };
  const others = load().filter((other) => other.header !== header);
  const all = [latest, ...others].slice(0, MAX);
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    // Too large to remember: the choices are made again next time.
  }
}

function headerOf({ hasHeader, columns }: ImportTable): string | null {
  return hasHeader ? JSON.stringify(columns.map(({ name }) => name)) : null;
}

function load(): Remembered[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(stored) ? (stored as Remembered[]) : [];
  } catch {
    return [];
  }
}
