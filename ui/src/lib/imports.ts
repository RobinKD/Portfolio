/** Choices of past imports, so that the next file of the same origin needs none. */
import type {
  ImportChoices,
  ImportParty,
  ImportPlan,
  ImportTable,
} from "./api";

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

/**
 * Remembers the choices of the import that this plan made. Without a header, nothing tells where a
 * file comes from: they are not remembered.
 */
export function remember(
  table: ImportTable,
  choices: ImportChoices,
  { accounts, assets }: Pick<ImportPlan, "accounts" | "assets">,
): void {
  const header = headerOf(table);
  if (header === null) return;
  // Rows are those of this file only.
  const latest: Remembered = {
    header,
    choices: {
      ...choices,
      accounts: created(choices.accounts, accounts),
      assets: created(choices.assets, assets),
      doubtful: false,
      rows: {},
    },
  };
  const others = load().filter((other) => other.header !== header);
  const all = [latest, ...others].slice(0, MAX);
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    // Too large to remember: the choices are made again next time.
  }
}

/**
 * What the import created is what the same name means next time, even if it was renamed meanwhile:
 * creating it again would add all its rows a second time.
 */
function created(
  chosen: Record<string, string>,
  parties: ImportParty[],
): Record<string, string> {
  const all = { ...chosen };
  for (const { key, created } of parties) {
    if (created !== null) all[key] = created;
  }
  return all;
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
