/** Commands of `crates/app/src/commands.rs`. Amounts, quantities and dates are text. */
import { invoke } from "@tauri-apps/api/core";

import type { AppError } from "./errors";

export const CURRENCIES = ["EUR", "USD"] as const;
export type Currency = (typeof CURRENCIES)[number];

export const ASSET_KINDS = ["stock", "etf", "crypto", "other"] as const;
export type AssetKind = (typeof ASSET_KINDS)[number];

export const TRANSACTION_KINDS = ["buy", "sell"] as const;
export type TransactionKind = (typeof TRANSACTION_KINDS)[number];

/** Entity to save: without `id`, it is a new one. */
export type Draft<T extends { id: string }> = Omit<T, "id"> & {
  id: string | null;
};

export interface Account {
  id: string;
  name: string;
  currency: Currency;
}

export interface Asset {
  id: string;
  name: string;
  symbol: string | null;
  kind: AssetKind;
  currency: Currency;
}

export interface Transaction {
  id: string;
  account: string;
  asset: string;
  kind: TransactionKind;
  /** YYYY-MM-DD */
  date: string;
  quantity: string;
  unitPrice: string;
  fee: string;
  note: string | null;
}

/** `denominator` units become `numerator` units. */
export interface Split {
  asset: string;
  date: string;
  numerator: string;
  denominator: string;
}

export interface Price {
  asset: string;
  date: string;
  price: string;
}

export interface ExchangeRate {
  date: string;
  usdPerEur: string;
}

export const PERIODS = [
  "month",
  "year_to_date",
  "year",
  "five_years",
  "all",
  "custom",
] as const;
export type PeriodKind = (typeof PERIODS)[number];

export interface PeriodChoice {
  kind: PeriodKind;
  /** Read for a custom period only. */
  start: string;
  end: string;
}

/** Amounts in the currency of the request, not rounded. */
export interface Performance {
  marketValue: string;
  investedCapital: string;
  netGain: string;
  returnPercent: string | null;
  realisedGain: string;
  unrealisedGain: string;
  fees: string;
  averageUnitCost: string | null;
}

export type Outcome = { performance: Performance } | { error: AppError };

export interface Holding {
  account: string;
  asset: string;
  quantity: string;
  outcome: Outcome;
}

export interface Overview {
  start: string;
  end: string;
  portfolio: Outcome;
  accounts: { account: string; outcome: Outcome }[];
  holdings: Holding[];
}

export interface AppInfo {
  name: string;
  demo: boolean;
}

/** What a portfolio contains, to recognise it. */
export interface Summary {
  accounts: number;
  assets: number;
  transactions: number;
  /** UTC time. */
  lastChange: string | null;
}

/** What a restore would replace, by what. */
export interface Comparison {
  backup: Summary;
  /** `null` if the current portfolio cannot be read. */
  current: Summary | null;
}

export interface AutomaticBackup {
  /** File name, unique. */
  name: string;
  /** UTC time. */
  time: string;
  reason: "before-restore" | "before-update";
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  accounts: () => invoke<Account[]>("accounts"),
  saveAccount: (account: Draft<Account>) =>
    invoke<null>("save_account", { account }),
  deleteAccount: (id: string) => invoke<null>("delete_account", { id }),
  assets: () => invoke<Asset[]>("assets"),
  saveAsset: (asset: Draft<Asset>, currencyConfirmed: boolean) =>
    invoke<null>("save_asset", { asset, currencyConfirmed }),
  deleteAsset: (id: string) => invoke<null>("delete_asset", { id }),
  transactions: () => invoke<Transaction[]>("transactions"),
  saveTransaction: (transaction: Draft<Transaction>) =>
    invoke<null>("save_transaction", { transaction }),
  deleteTransaction: (id: string) => invoke<null>("delete_transaction", { id }),
  heldQuantity: (account: string, asset: string, date: string) =>
    invoke<string>("held_quantity", { account, asset, date }),
  splits: (asset: string) => invoke<Split[]>("splits", { asset }),
  saveSplit: (split: Split, oldDate: string | null) =>
    invoke<null>("save_split", { split, oldDate }),
  deleteSplit: (asset: string, date: string) =>
    invoke<null>("delete_split", { asset, date }),
  prices: (asset: string) => invoke<Price[]>("prices", { asset }),
  setPrice: (price: Price) => invoke<null>("set_price", { price }),
  deletePrice: (asset: string, date: string) =>
    invoke<null>("delete_price", { asset, date }),
  exchangeRates: () => invoke<ExchangeRate[]>("exchange_rates"),
  setExchangeRate: (rate: ExchangeRate) =>
    invoke<null>("set_exchange_rate", { rate }),
  deleteExchangeRate: (date: string) =>
    invoke<null>("delete_exchange_rate", { date }),
  overview: (period: PeriodChoice, currency: Currency) =>
    invoke<Overview>("overview", { period, currency }),
  /** Asks where to write the file. `false` if the user cancelled. */
  exportBackup: (title: string) => invoke<boolean>("export_backup", { title }),
  /** Asks for a file and reads it. `null` if the user cancelled. */
  importBackup: (title: string) =>
    invoke<Comparison | null>("import_backup", { title }),
  automaticBackups: () => invoke<AutomaticBackup[]>("automatic_backups"),
  openAutomaticBackup: (name: string) =>
    invoke<Comparison>("open_automatic_backup", { name }),
  /** Replaces the portfolio by the backup read last. */
  restoreBackup: () => invoke<null>("restore_backup"),
  /** Gives up the backup read last. */
  forgetBackup: () => invoke<null>("forget_backup"),
};
