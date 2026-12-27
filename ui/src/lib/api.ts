/** Commands of `crates/app/src/commands.rs`. Amounts, quantities and dates are text. */
import { invoke } from "@tauri-apps/api/core";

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

export interface AppInfo {
  name: string;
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
};
