/** Translation of the errors of `crates/app/src/error.rs`, and of the checks on typed text. */
import { formatDate, type Language } from "./format";
import type { Messages } from "./messages/en";

export type Field = keyof Messages["fields"];

export type MissingData =
  | { kind: "price"; asset: string; date: string }
  | { kind: "exchange_rate"; date: string };

export type AppError =
  | { code: "invalid" | "ambiguous_number"; field: Field }
  | { code: "not_positive" | "negative"; field: Field }
  | {
      code: ImpossibleHolding;
      account: string;
      asset: string;
      date: string;
    }
  | { code: "missing_data"; missing: MissingData[] }
  | {
      code: "not_found" | "in_use";
      entity:
        | "account"
        | "alert"
        | "asset"
        | "backup"
        | "income"
        | "cash_entry"
        | "manual_item"
        | "device"
        | "tag"
        | "other";
    }
  | { code: "date_taken" | "balance_taken" | "two_balances"; date: string }
  | { code: "listing_currency"; currency: string }
  | { code: "only_current_price"; name: string }
  | { code: "malformed_table"; line: number }
  | { code: "clocks_differ"; minutes: number }
  | {
      code: "partly_saved";
      record: keyof Messages["errors"]["partlySaved"]["records"];
      missing: (keyof Messages["errors"]["partlySaved"]["parts"])[];
      reason: unknown;
    }
  | { code: SimpleCode };

/** Why the transactions of an account cannot have happened. */
type ImpossibleHolding =
  "oversell" | "over_buy_back" | "buy_while_short" | "short_while_held";

type SimpleCode = keyof Messages["errors"]["simple"];

/** Thrown by a form when a field cannot be read. It is an `AppError` like those of the commands. */
export class FieldError extends Error {
  constructor(
    readonly code: "invalid" | "ambiguous_number",
    readonly field: Field,
  ) {
    super(code);
  }
}

/** Thrown by a form for a mistake that is not in a single field. */
export class FormError extends Error {
  constructor(readonly code: SimpleCode) {
    super(code);
  }
}

/** Thrown by a form for a sale of more than what is held, or a buy back of more than what is owed. */
export class ExcessError extends Error {
  constructor(
    readonly code: "oversell" | "over_buy_back",
    readonly account: string,
    readonly asset: string,
    readonly date: string,
  ) {
    super(code);
  }
}

export interface Names {
  account: (id: string) => string;
  asset: (id: string) => string;
}

const UNOPENED: unknown[] = ["newer_schema", "corrupt", "store_unavailable"];

/** Whether the database could not be opened, so that nothing in the application can work. */
export function isUnopened(error: unknown): boolean {
  return isAppError(error) && UNOPENED.includes(error.code);
}

export function isAppError(error: unknown): error is AppError {
  return typeof error === "object" && error !== null && "code" in error;
}

export function describeError(
  error: unknown,
  messages: Messages,
  language: Language,
  names: Names,
): string {
  const { errors, fields } = messages;
  if (!isAppError(error)) return errors.unexpected;
  switch (error.code) {
    case "invalid":
    case "ambiguous_number":
    case "not_positive":
    case "negative":
      return errors.field[error.code](fields[error.field]);
    case "oversell":
    case "over_buy_back":
    case "buy_while_short":
    case "short_while_held":
      return errors[error.code](
        names.asset(error.asset),
        names.account(error.account),
        formatDate(error.date, language),
      );
    case "missing_data":
      return errors.missingData;
    case "not_found":
      return errors.notFound;
    case "in_use":
      return error.entity === "account"
        ? errors.accountInUse
        : errors.assetInUse;
    case "date_taken":
      return errors.dateTaken(formatDate(error.date, language));
    case "balance_taken":
      return errors.balanceTaken(formatDate(error.date, language));
    case "two_balances":
      return errors.twoBalances(formatDate(error.date, language));
    case "malformed_table":
      return errors.malformedTable(String(error.line));
    // The update tells it apart from the failures.
    case "only_current_price":
      return messages.link.onlyCurrent;
    case "listing_currency":
      return errors.listingCurrency(error.currency);
    case "clocks_differ":
      return errors.clocksDiffer(Math.abs(error.minutes), error.minutes > 0);
    case "partly_saved": {
      const { records, parts, tagGone, text } = errors.partlySaved;
      const { record, missing, reason } = error;
      const saved = text(
        records[record],
        missing.map((part) => parts[part]),
      );
      if (reason === null) return saved;
      const isTagGone =
        isAppError(reason) &&
        reason.code === "not_found" &&
        reason.entity === "tag";
      const why = isTagGone
        ? tagGone
        : describeError(reason, messages, language, names);
      return `${saved} ${why}`;
    }
    default:
      return errors.simple[error.code] || errors.unexpected;
  }
}
