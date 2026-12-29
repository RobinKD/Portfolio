/** Risk analysis: the answers of the core, and what the user chose, remembered on this device. */
import { CURRENCIES, type Currency, type OldRate, type Series } from "./api";
import type { AppError } from "./errors";
import { readStored, settings } from "./settings.svelte";

export const RISK_CHECKS = [
  "largest_asset",
  "largest_account",
  "other_currency",
  "crypto",
  "fees",
  "reserve",
  "short_sales",
] as const;
export type RiskCheck = (typeof RISK_CHECKS)[number];

/** Why there is no measure. */
export type RiskGap =
  | "nothing_held"
  | "nothing_owned"
  | "nothing_invested"
  | "all_excluded"
  | "only_shorts"
  | "no_balance"
  | "no_expenses"
  | "incomplete"
  | "failed";

export interface RiskFinding {
  check: RiskCheck;
  limit: string;
  defaultLimit: string;
  /** The limit is the least there should be. */
  minimum: boolean;
  outcome:
    | { state: "off" }
    | {
        state: "measured";
        value: string;
        side: "below" | "at" | "above";
        respected: boolean;
      }
    | { state: "unknown"; reason: RiskGap; error: AppError | null };
  /** Those the measure is about, or that it lacks a value for. */
  assets: string[];
  accounts: string[];
}

export interface Risks {
  findings: RiskFinding[];
  /** Why something has no known value. */
  problems: AppError[];
  old: Series<unknown>["old"];
  /** Twelve months ago, for the fees. */
  oldOpening: Series<unknown>["old"];
  oldRates: OldRate[];
  estimated: boolean;
  uncertain: boolean;
}

/** What the core reads. It takes its default for whatever it cannot read. */
export interface RiskEntries {
  limits: Partial<Record<RiskCheck, string>>;
  off: RiskCheck[];
  excluded: string[];
  monthlyExpenses: string | null;
}

const KEY = "risks";
/** For the demo: a month of the expenses that its FIRE simulator starts with. */
const EXAMPLE = "2000";

export const risks = $state(readRisks());

export function saveRisks(changed: Partial<typeof risks>): void {
  Object.assign(risks, changed);
  localStorage.setItem(KEY, JSON.stringify(risks));
}

/** What the user chose, with the expenses of the displayed currency. */
export function riskEntries(): RiskEntries {
  const { limits, off, excluded, expenses } = risks;
  return {
    limits: { ...limits },
    off: [...off],
    excluded: [...excluded],
    monthlyExpenses: expenses[settings.currency] || null,
  };
}

/** Fills in the expenses, unless the user already entered something in this demo. */
export function showExampleExpenses(): void {
  if (localStorage.getItem(KEY) !== null) return;
  for (const currency of CURRENCIES) risks.expenses[currency] = EXAMPLE;
}

/** Reads the stored choices, without any that has the wrong type. */
export function readRisks() {
  const stored = readStored(KEY);
  const field = (name: string) => ({ ...(stored[name] as object) });
  const texts = (value: unknown) =>
    [value].flat().filter((one) => typeof one === "string");
  const known = Object.entries(field("limits")).filter(
    ([check, limit]) =>
      RISK_CHECKS.some((one) => one === check) && typeof limit === "string",
  );
  const expenses = field("expenses") as Record<string, unknown>;
  const off = texts(stored["off"]);
  // An amount is not converted when another currency is displayed: each one has its own.
  const expensesIn = (currency: Currency) =>
    texts(expenses[currency]).join("").trim();
  return {
    /** Those that are not the default. */
    limits: Object.fromEntries(known) as Partial<Record<RiskCheck, string>>,
    off: RISK_CHECKS.filter((check) => off.includes(check)),
    /** Assets that cannot be the largest one. */
    excluded: texts(stored["excluded"]),
    /** Per month. */
    expenses: { EUR: expensesIn("EUR"), USD: expensesIn("USD") },
  };
}
