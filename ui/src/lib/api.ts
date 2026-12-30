/** Commands of `crates/app/src/commands.rs`. Amounts, quantities and dates are text. */
import { Channel, invoke } from "@tauri-apps/api/core";

import type { Allocation, Base } from "./allocation";
import type { AppError } from "./errors";
import type { Language } from "./format";
import type { Ranking } from "./ranking";
import type { RiskEntries, Risks } from "./risks.svelte";
import type { Streaks } from "./streaks";

export const CURRENCIES = ["EUR", "USD"] as const;
export type Currency = (typeof CURRENCIES)[number];

export const ASSET_KINDS = ["stock", "etf", "crypto", "other"] as const;
export type AssetKind = (typeof ASSET_KINDS)[number];

export const TRANSACTION_KINDS = [
  "buy",
  "sell",
  "short_sell",
  "buy_back",
] as const;
export type TransactionKind = (typeof TRANSACTION_KINDS)[number];

export const EXPORT_FORMATS = ["csv", "csv_fr", "json"] as const;
export type ExportFormat = (typeof EXPORT_FORMATS)[number];

/** Identifier of a new entry. Chosen here, so that saving it again can't create a second one. */
export const newId = () => crypto.randomUUID();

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
  /** HH:MM, where the user was. */
  time: string | null;
  quantity: string;
  unitPrice: string;
  priceCurrency: Currency;
  fee: string;
  feeCurrency: Currency;
  note: string | null;
  /** Quantity times price, only told by the list. `null` if it is too large. */
  total?: string | null;
}

export const INCOME_KINDS = [
  "dividend",
  "interest",
  "borrow_fee",
  "owed_dividend",
] as const;
export type IncomeKind = (typeof INCOME_KINDS)[number];

/** A dividend or interest received, or a cost of units sold short, which is paid. */
export interface Income {
  id: string;
  account: string;
  /** Always, except for interest, for which it is possible. */
  asset: string | null;
  kind: IncomeKind;
  date: string;
  gross: string;
  /** Part of the gross amount. */
  tax: string;
  /** Of both amounts. */
  currency: Currency;
  note: string | null;
}

export const CASH_KINDS = ["balance", "deposit", "withdrawal"] as const;
export type CashKind = (typeof CASH_KINDS)[number];

/** What the user knows of the cash of an account. */
export interface CashEntry {
  id: string;
  account: string;
  kind: CashKind;
  date: string;
  /** Above zero, except for a balance. */
  amount: string;
  currency: Currency;
  note: string | null;
}

/** Cash of an account in one currency, at the close of a day. */
export interface CashBalance {
  account: string;
  currency: Currency;
  /** `null` if an exchange rate is missing, an amount is too large or two balances are known. */
  amount: string | null;
  tooLarge: boolean;
  /** Day for which two different balances are known. */
  disputed: string | null;
  negative: boolean;
  /** Whether amounts in the other currency were converted since the known balance. */
  estimated: boolean;
  /** Day of the known balance it starts from. */
  known: string;
}

/** A known balance compared with the computed one. */
export interface CashGap {
  computed: string;
  /** Known balance - computed balance. */
  difference: string;
  estimated: boolean;
}

/** Things without a market price, then debts. */
export const ITEM_KINDS = [
  "real_estate",
  "savings",
  "vehicle",
  "other_asset",
  "mortgage",
  "loan",
  "other_debt",
] as const;
export type ItemKind = (typeof ITEM_KINDS)[number];

export interface ManualItem {
  id: string;
  name: string;
  kind: ItemKind;
  /** Of all its values. */
  currency: Currency;
  note: string | null;
}

/** What an item is worth, or what is still owed, at the close of a day. Never below zero. */
export interface ManualValue {
  date: string;
  amount: string;
}

export interface KnownItem extends ManualItem {
  /** Follows from the kind. */
  debt: boolean;
  /** The value that applies today, or `null` before the first one. */
  current:
    | (ManualValue & {
        /** Zero: sold or repaid. */
        ended: boolean;
        /** More than a year old. */
        old: boolean;
      })
    | null;
}

/** Price of an asset at a moment, to check before it is saved. */
export interface Proposal {
  price: string;
  currency: Currency;
  /** Day and time of the price. Without a time, it is the close of the day. */
  date: string;
  time: string | null;
  precision: "latest" | "minute" | "five_minutes" | "hour" | "day";
  /** Whether the effect of a later split was undone. */
  beforeSplit: boolean;
  /** The price before its conversion, if it needed one. */
  converted: {
    price: string;
    currency: Currency;
    usdPerEur: string;
    rateDate: string;
  } | null;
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
  /** Whether it comes from a source. Not read when saving. */
  fetched?: boolean;
  /** Last day it is not old. Not read either. */
  recentUntil?: string;
}

export interface ExchangeRate {
  date: string;
  usdPerEur: string;
  fetched?: boolean;
}

export interface Listing {
  source: "yahoo" | "coingecko";
  symbol: string;
}

/** What a source calls each linked asset. */
export type Links = Partial<Record<string, Listing>>;

export interface Found {
  listing: Listing;
  ticker: string;
  name: string;
  kind: AssetKind;
  exchange: string | null;
  currency: string | null;
  /** The source gives its current price and no other. */
  onlyCurrent: boolean;
}

/** A split its source reports and the portfolio does not have. */
export interface PendingSplit extends Split {
  heldBefore: string;
  heldAfter: string;
  /** Sold short, and still to buy back. */
  owedBefore: string;
  owedAfter: string;
}

/** A dividend of one account that the source of an asset reports. */
export interface DividendKey {
  account: string;
  asset: string;
  /** First day on which a purchase no longer gives it. The payment comes later. */
  exDate: string;
}

export interface ProposedDividend extends DividendKey {
  /** Id of the income it becomes once confirmed. */
  incomeId: string;
  /** Units held or owed the day before, counted in the units of today. */
  quantity: string;
  /** The units were sold short: the user owes it to their lender. */
  owed: boolean;
  /** Whether a later split changed this number. */
  adjusted: boolean;
  /** For one of these units. */
  amount: string;
  gross: string;
  currency: Currency;
  /** At the rate of the last dividend of the holding. */
  usualTax: string | null;
  /** Date of a dividend entered by hand that may be the same. */
  entered: string | null;
}

/** A proposed dividend as the user confirms it. */
export interface ReceivedDividend extends DividendKey {
  owed: boolean;
  date: string;
  gross: string;
  tax: string;
  currency: Currency;
  note: string | null;
}

export type UpdateStep =
  { kind: "prices"; asset: string } | { kind: "coins" | "rates" };

export interface UpdateFailure {
  /** `null` for the exchange rates. */
  asset: string | null;
  error: AppError;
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

/** An exchange rate from more than a week before the day `on` that it converts. */
export interface OldRate {
  on: string;
  /** Day of the rate. */
  rate: string;
}

/** Amounts in the currency of the request, not rounded. */
export interface Performance {
  marketValue: string;
  investedCapital: string;
  netGain: string;
  returnPercent: string | null;
  realisedGain: string;
  unrealisedGain: string;
  /** Since the purchase, whatever the period. */
  unrealisedPercent: string | null;
  fees: string;
  /** Dividends and interest net of tax, part of the net gain. */
  income: string;
  incomeTax: string;
  averageUnitCost: string | null;
  short: Short;
  oldRates: OldRate[];
}

/** Units sold short, all zero without any. */
export interface Short {
  /** What the units still owed were sold for. */
  sold: string;
  averagePrice: string | null;
  buyBackCost: string;
  /** Borrowing fees and dividends owed, part of the net gain. */
  costs: string;
}

export type Outcome = { performance: Performance } | { error: AppError };

/** Holdings, cash and manual items at the end of the period. */
export type NetWorth =
  | {
      worth: {
        total: string;
        holdings: string;
        cash: string;
        /** Whether some of the cash is an estimate. */
        estimated: boolean;
        manualAssets: string;
        /** Zero or below: the parts add up to the total. */
        debts: string;
        /** What the exchange rate changed to the money held back for short sales. */
        shortExchange: string;
        oldRates: OldRate[];
      };
    }
  | { error: AppError };

export interface Holding {
  account: string;
  asset: string;
  /** Units held or owed. `null` if its transactions cannot have happened. */
  quantity: string | null;
  /** The units are owed: they were sold short. */
  short: boolean;
  /** Last price of the period. `old` is more than a week before its end. */
  price: { date: string; old: boolean } | null;
  /** Day of the price that values it when the period starts, if this price is old. */
  oldOpening: string | null;
  outcome: Outcome;
  /** `null` without a result, without units, or for an asset in the displayed currency. */
  parts: GainParts | null;
}

/** The unrealised gain in two parts, in cents, or why they cannot be told apart. */
export type GainParts =
  | { parts: { asset: string; exchangeRate: string; oldRates: OldRate[] } }
  | { error: AppError };

export interface AccountResult {
  account: string;
  outcome: Outcome;
  /** At the end of the period, in the currencies with a known balance by then. */
  cash: CashBalance[];
  netWorth: NetWorth | null;
}

/** One asset over all the accounts that hold it. */
export interface AssetTotal {
  asset: string;
  outcome: Outcome;
  /** Units held, and units owed in other accounts. `null` without a result. */
  held: string | null;
  owed: string | null;
}

export interface Overview {
  start: string;
  end: string;
  portfolio: Outcome;
  /** `null` if there is nothing else than holdings. */
  netWorth: NetWorth | null;
  accounts: AccountResult[];
  holdings: Holding[];
  /** Those with holdings in several accounts. */
  assets: AssetTotal[];
  /** Manual items that count with a value of more than a year before the end, from the oldest. */
  oldItems: { item: string; date: string }[];
  splits: PendingSplit[];
  /** Of any date. No result counts them. */
  dividends: ProposedDividend[];
}

/** The figures of the overview for the period from its first day to one day. */
export interface Result {
  /** `null` for one asset without a recent price, like the gain. */
  marketValue: string | null;
  investedCapital: string;
  /** What the units owed were sold for. */
  soldShort: string;
  netGain: string | null;
  returnPercent: string | null;
}

/** Holdings, cash and manual items on one day. */
export interface Worth {
  netWorth: string;
  estimated: boolean;
}

export interface Point<T> {
  date: string;
  /** `null` if a price or an exchange rate is missing. */
  value: T | null;
  /** Assets whose price is from more than a week before this day, if any. */
  old?: string[];
}

/** Days of a chart: the first one, then one every `step` days, and the last one. */
export interface Series<T> {
  step: number;
  points: Point<T>[];
  uncertain: boolean;
  /** Assets whose last value uses a price of more than a week before, from the oldest. */
  old: { asset: string; date: string }[];
  /** Used for the last day. */
  oldRates: OldRate[];
  /** Those that gains and returns count from, like `old`. */
  oldOpening: { asset: string; date: string }[];
}

/** What the portfolio is worth today, and what makes it less certain, like in the overview. */
export interface FireStart {
  withoutGoods: string;
  withGoods: string;
  goods: string;
  /** Zero or below, and counted in both. */
  debts: string;
  estimated: boolean;
  uncertain: boolean;
  old: Series<unknown>["old"];
  oldRates: OldRate[];
  oldItems: Overview["oldItems"];
}

/** Percentages are those of a year. `null` is what the user did not enter. */
export interface FireEntries {
  start: string | null;
  saving: string | null;
  expenses: string | null;
  /** Used without the expenses of a year. */
  monthlyExpenses?: string;
  withdrawalRate: string;
  annualReturn: string;
  inflation: string;
}

/** When the target is reached with a return: `null` if it is not within a hundred years. */
export interface Reached {
  annualReturn: string;
  months: number | null;
  date: string | null;
}

/** The wealth with each return. `null` once the target is reached, or nothing is left. */
export interface FirePoint {
  date: string;
  lower: string | null;
  entered: string | null;
  higher: string | null;
}

/** In the money of today. `null` as long as an entry is missing. */
export interface FireResult {
  /** The expenses of a year, if they come from those of a month. */
  fromMonthly?: string;
  /** What the wealth pays for each month. */
  monthly: string | null;
  target: string | null;
  outlook: {
    lower: Reached;
    entered: Reached;
    higher: Reached;
    points: FirePoint[];
  } | null;
}

/** A purchase or sale counted in the units of today, like the prices. */
export interface Trade {
  date: string;
  time: string | null;
  kind: TransactionKind;
  quantity: string;
  /** In the currency of the asset. `null` without the exchange rate that converts it. */
  unitPrice: string | null;
  /** What the user entered, if it was in the other currency. */
  entered: { price: string; currency: Currency } | null;
}

export interface PriceEvolution {
  prices: Series<string>;
  trades: Trade[];
  /** Whether a split changed the quantity and price of one of them. */
  adjusted: boolean;
  /** Days of the first purchase and of the first price, if the source starts too late. */
  late: { needed: string; first: string } | null;
}

/** When the source can be asked: `when_due` is at most every 6 hours. */
export type MoodRequest = "never" | "when_due" | "now";

/** What is known since the application opened, and why the last request gave nothing. */
export interface MoodAnswer<T> {
  mood: T | null;
  failure: AppError | null;
}

/** The Fear & Greed index of cryptocurrencies, from 0 to 100. */
export interface CoinMood {
  time: string;
  value: number;
  /** `null` if the class the source gives is not known. */
  sentiment:
    "extreme_fear" | "fear" | "neutral" | "greed" | "extreme_greed" | null;
}

/** The last close of the VIX. */
export interface StockMood {
  date: string;
  close: string;
  /** Number of other closes in the past year. */
  others: number;
  /** Whole percentage of them that are lower. `null` if there are none. */
  higherThan: string | null;
}

/** Figures of one side of a comparison. */
export interface ComparedSide {
  marketValue: string;
  netGain: string;
  /** In percentage points for a difference. */
  returnPercent: string | null;
}

/** The holdings next to the same money in an index. */
export interface IndexComparison extends Series<{
  portfolio: string;
  twin: string;
}> {
  /** On the last day. `null` without the data of `failure`. */
  figures: Record<"portfolio" | "twin" | "difference", ComparedSide> | null;
  failure: AppError | null;
  /** Day of the first price of the index, if the comparison had to wait for it. */
  late: string | null;
  /** Trades with an old price of the index: the first one, and the day of its price. */
  oldTrades: { count: number; date: string; price: string } | null;
  /** What exists and neither side counts. */
  leftOut: Record<"short" | "cash" | "items" | "interest", boolean>;
  isEmpty: boolean;
}

/** The part of the period that a chart shows. */
export interface Visible {
  start: string;
  end: string;
}

/** The whole portfolio, an account, or one of its holdings. */
export interface Scope {
  account?: string;
  asset?: string;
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
  incomes: number;
  cashEntries: number;
  manualItems: number;
  alerts: number;
  /** Assets the user follows. */
  watched: number;
  /** UTC time. */
  lastChange: string | null;
}

/** What a restore would replace, by what. */
export interface Comparison {
  /** Number of the backup, to restore this one and no other. */
  id: number;
  backup: Summary;
  /** `null` if the current portfolio cannot be read. */
  current: Summary | null;
}

export const ALERT_KINDS = ["price", "day_change", "gain", "value"] as const;
export type AlertKind = (typeof ALERT_KINDS)[number];
/** A change of the day or a gain below is a fall or a loss. */
export const ALERT_SIDES = ["above", "below"] as const;
export type AlertSide = (typeof ALERT_SIDES)[number];

export interface AlertRule {
  kind: AlertKind;
  side: AlertSide;
  /** `null` for the value of the portfolio. */
  asset: string | null;
  /** A price, a percentage above zero or a value. */
  threshold: string;
  /** `null` for a percentage. */
  currency: Currency | null;
}

export interface Alert extends AlertRule {
  id: string;
  paused: boolean;
  note: string | null;
}

export type UncheckedReason =
  | "nothing_held"
  | "no_cost"
  | "no_price"
  | "no_earlier_price"
  | "old_price"
  | "no_rate"
  | "pending_split"
  | "split"
  | "other_currency"
  | "oversold"
  | "overflow";

/** What an alert looks at now, or why it cannot be checked. */
export type AlertRead =
  { reading: { value: string; reached: boolean } } | Unchecked;

export interface Unchecked {
  unchecked: {
    reason: UncheckedReason;
    asset: string | null;
    date: string | null;
  };
}

/** An asset the user follows, held or not, with its latest price even if it is old. */
export interface Watched {
  asset: string;
  price: Price | null;
  /** In percent with its sign, as the alerts read it, or why they could not. */
  dayChange: { percent: string } | Unchecked;
}

export interface FiredAlert {
  /** Local day. */
  on: string;
  value: string;
}

/** An alert as it is now on this device. */
export interface AlertStatus {
  alert: Alert;
  /** The price in units of today, if splits changed them since it was entered. */
  adjusted: string | null;
  now: AlertRead;
  reachedOn: string | null;
  /** What it told, until the user dismisses it. */
  unseen: FiredAlert | null;
}

export const MERGE_KINDS = [
  "account",
  "asset",
  "transaction",
  "income",
  "cash",
  "item",
  "item_value",
  "split",
  "price",
  "rate",
  "link",
  "answer",
  "alert",
  "watched",
  "tag",
  "tagged",
  "note",
  "fetched",
] as const;
export type MergeKind = (typeof MERGE_KINDS)[number];
export type MergeEffect = "added" | "replaced" | "deleted" | "brought_back";

/** What the user must correct after a merge. */
export type MergeProblem =
  | {
      kind: "oversell" | "over_buy_back" | "held_and_short";
      account: string;
      asset: string;
      date: string;
    }
  | { kind: "two_balances"; account: string; date: string; currency: Currency }
  | { kind: "two_splits"; asset: string; dates: [string, string] }
  | { kind: "two_currencies"; asset: string }
  | {
      /** Entered on each side, exactly alike. */
      kind: "twice";
      entries: "transaction" | "income" | "cash";
      account: string;
      count: number;
    };

/** Everything that can have tags. */
export type Tagged = "asset" | "transaction" | "income";
/** Whose note has commands of its own. The others have theirs among their fields. */
export type Noted = "account" | "asset";

export interface Tag {
  id: string;
  name: string;
}

/** A tag with the number of records that have it. */
export interface TagUse extends Tag {
  assets: number;
  transactions: number;
  incomes: number;
}

/** The tags of each record that has some, by name. */
export type RecordTags = Record<`${Tagged}s`, Record<string, string[]>>;
export type Notes = Record<`${Noted}s`, Record<string, string>>;

/** What merging a backup would change, or changed. */
export interface Merge {
  counts: { kind: MergeKind; effect: MergeEffect; count: number }[];
  /** Number of changes to list, and how many are read at once. */
  changes: number;
  page: number;
  problems: MergeProblem[];
  /** What both sides have under the same name or listing, as different entries. */
  lookalikes: { kind: MergeKind; name: string }[];
  /** Last change of the backup, if it is still to come here. */
  ahead: string | null;
}

/** A device of the user that is paired with this one. */
export interface PairedDevice {
  id: string;
  name: string;
  /** Time of the last synchronisation that succeeded. */
  synchronised: string | null;
}

/** What pairing and synchronising are doing. */
export interface SyncState {
  devices: PairedDevice[];
  /** Why the other devices can't reach this one. */
  unreachable: AppError | null;
  /** While its dialog is open. */
  pairing: {
    /** One for each address of this device, the best first. Empty without a valid code. */
    codes: { address: string; written: string }[];
    /** The QR code, for all addresses: its dark squares as an SVG path, in a square of this size. */
    qr: { size: number; path: string } | null;
    error: AppError | null;
    /** Another device asked with a version that does not match. */
    isOtherVersion: boolean;
  } | null;
  /** Identifier of the device just paired. */
  paired: string | null;
  activity: {
    device: string;
    /** Whether the other device started it. */
    isIncoming: boolean;
    step: "connecting" | "searching" | "preparing" | "exchanging" | "merging";
    percent: number | null;
  } | null;
  last: {
    number: number;
    /** Identifier and name of the device. */
    id: string;
    device: string;
    isIncoming: boolean;
    /** Number of the merge, if it succeeded. */
    merge: number | null;
    error: AppError | null;
  } | null;
}

interface Changed<Kind extends MergeKind, Entity, Unit = null> {
  kind: Kind;
  effect: MergeEffect;
  old: Entity | null;
  new: Entity | null;
  /** The account, asset or item it belongs to. */
  names: string[];
  currency: Unit;
}

/** One entry that a merge replaces, deletes or brings back. */
export type MergeChange =
  | Changed<"account", Account>
  | Changed<"asset", Asset>
  | Changed<"transaction", Transaction>
  | Changed<"income", Income>
  | Changed<"cash", CashEntry>
  | Changed<"item", ManualItem>
  | Changed<"item_value", ManualValue, Currency>
  | Changed<"split", Split, Currency>
  | Changed<"price", Price, Currency>
  | Changed<"rate", ExchangeRate>
  | Changed<"link", Listing, Currency>
  | Changed<"alert", Alert>
  | Changed<"tag", { name: string }>
  | Changed<"note", { note: string }>;

export interface AutomaticBackup {
  /** File name, unique. */
  name: string;
  /** UTC time. */
  time: string;
  reason: "before-restore" | "before-update" | "before-merge" | "before-import";
}

/** What a column of a file can hold, from the most to the least common. */
export const IMPORT_FIELDS = [
  "date",
  "type",
  "asset",
  "symbol",
  "isin",
  "quantity",
  "price",
  "amount",
  "currency",
  "fee",
  "tax",
  "account",
  "note",
  "time",
  "fee_currency",
  "split_from",
  "split_to",
  "account_currency",
  "asset_kind",
  "asset_currency",
  "id",
  "account_id",
  "asset_id",
  "tags",
  "asset_tags",
] as const;
export type ImportField = (typeof IMPORT_FIELDS)[number];

export const MEANINGS = [
  "buy",
  "sell",
  "trade",
  "short_sell",
  "buy_back",
  "dividend",
  "interest",
  "borrow_fee",
  "owed_dividend",
  "deposit",
  "withdrawal",
  "transfer",
  "balance",
  "value",
  "split",
  "leave_out",
] as const;
/** What the rows of a kind are. A `trade` or a `transfer` is told by its sign. */
export type Meaning = (typeof MEANINGS)[number];

/** How to understand a file. */
export interface ImportChoices {
  /** Position of the column of each field. */
  columns: Partial<Record<ImportField, number>>;
  dates: "day_first" | "month_first" | null;
  numbers: "point" | "comma" | null;
  /** By the key of the kind in the file. */
  kinds: Record<string, Meaning>;
  /** The next ones are for the rows without one. */
  defaultKind: Meaning | null;
  account: string | null;
  /** For a new account. */
  accountName: string | null;
  currency: Currency | null;
  /** Whether a total includes the fee. */
  totalWithFee: boolean;
  /** By key in the file: an identifier, `new` or `leave_out`. */
  accounts: Record<string, string>;
  assets: Record<string, string>;
  assetKinds: Record<string, AssetKind>;
  defaultAssetKind: AssetKind | null;
  /** Whether to add the doubtful rows. */
  doubtful: boolean;
  /** Rows to add or to leave out, by number. */
  rows: Record<number, boolean>;
}

export interface ImportTable {
  separator: string;
  hasHeader: boolean;
  encoding: string;
  rows: number;
  columns: { name: string; examples: string[] }[];
}

export interface ImportFile {
  /** `null` for an export of this application in JSON. */
  table: ImportTable | null;
  /** What the file suggests. */
  choices: ImportChoices;
}

/** An account or asset of a file. */
export interface ImportParty {
  key: string;
  name: string;
  symbol: string | null;
  isin: string | null;
  rows: number;
  /** An identifier, `new` or `leave_out`. */
  target: string;
  /** The identifier it gets if it is created. */
  created: string | null;
  /** Of a new asset. */
  kind: AssetKind | null;
}

export const ROW_STATUSES = [
  "add",
  "doubtful",
  "refused",
  "duplicate",
  "present",
  "different",
  "left_out",
] as const;
export type RowStatus = (typeof ROW_STATUSES)[number];

export interface ImportPlan {
  /** Number of the plan, to import this one and no other. */
  id: number;
  counts: Partial<Record<RowStatus, number>>;
  dates: "sure" | "ambiguous" | "irrelevant";
  numbers: "sure" | "ambiguous" | "irrelevant";
  /** What the choices have to tell for some rows. */
  untold: ImportField[];
  kinds: { key: string; text: string; rows: number; meaning: Meaning | null }[];
  accounts: ImportParty[];
  assets: ImportParty[];
  newAccounts: number;
  newAssets: number;
}

export interface Refusal {
  cause:
    | "missing"
    | "invalid"
    | "ambiguous"
    | "sign"
    | "tax_above_gross"
    | "too_large"
    | "too_many_cells"
    | "repeated_id"
    | "day_taken"
    | "oversell"
    | "over_buy_back"
    | "held_and_short"
    | "mismatch"
    | "unused"
    | "future"
    | "similar";
  field: ImportField | null;
}

export interface ImportRow {
  /** Line in the file, or rank in an export in JSON. */
  number: number;
  status: RowStatus;
  /** Also of a doubtful row. */
  refusal: Refusal | null;
  /** Whether the texts are dates, decimals and codes, or else those of the file. */
  isRead: boolean;
  /** Whether the user can add it or leave it out. */
  isOptional: boolean;
  texts: Partial<Record<ImportField, string>>;
}

/** What the user saves or deletes, for the sales or buy backs that block it. */
export type Change =
  | { kind: "save"; transaction: Transaction; isNew: boolean }
  | { kind: "delete"; id: string }
  | { kind: "save_split"; split: Split; oldDate: string | null }
  | { kind: "delete_split"; asset: string; date: string }
  /** Only the sales of a holding that sells more than it has. */
  | { kind: "correct"; account: string; asset: string };

/** A sale of more than what is held at that moment, or a buy back of more than what is owed. */
export interface BlockedSale {
  sale: Transaction;
  /** The most it can sell; zero if nothing is left for it. */
  held: string;
}

export interface Blockers {
  /** What is held, if the entered sale itself is of more than that. The others are then left out. */
  own: string | null;
  sales: BlockedSale[];
}

/** The new quantity of a sale; zero deletes it. */
export interface NewQuantity {
  id: string;
  quantity: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  accounts: () => invoke<Account[]>("accounts"),
  saveAccount: (account: Account, isNew: boolean) =>
    invoke<null>("save_account", { account, isNew }),
  deleteAccount: (id: string) => invoke<null>("delete_account", { id }),
  assets: () => invoke<Asset[]>("assets"),
  saveAsset: (asset: Asset, isNew: boolean, currencyConfirmed: boolean) =>
    invoke<null>("save_asset", { asset, isNew, currencyConfirmed }),
  deleteAsset: (id: string) => invoke<null>("delete_asset", { id }),
  transactions: () => invoke<Transaction[]>("transactions"),
  saveTransaction: (transaction: Transaction, isNew: boolean) =>
    invoke<null>("save_transaction", { transaction, isNew }),
  deleteTransaction: (id: string) => invoke<null>("delete_transaction", { id }),
  /** The sales that block the change once others have these new quantities. Changes nothing. */
  blockers: (change: Change, quantities: NewQuantity[]) =>
    invoke<Blockers>("blockers", { change, quantities }),
  /** Everything or nothing. Refused if other sales than those shown first block the change. */
  saveWithSales: (
    change: Change,
    shown: BlockedSale[],
    quantities: NewQuantity[],
  ) => invoke<null>("save_with_sales", { change, shown, quantities }),
  incomes: () => invoke<Income[]>("incomes"),
  saveIncome: (income: Income, isNew: boolean) =>
    invoke<null>("save_income", { income, isNew }),
  deleteIncome: (id: string) => invoke<null>("delete_income", { id }),
  /** By name. */
  tags: () => invoke<TagUse[]>("tags"),
  saveTag: (tag: Tag, isNew: boolean) =>
    invoke<null>("save_tag", { tag, isNew }),
  /** Gives `into` to what has `from`, which is then deleted. */
  joinTags: (from: string, into: string) =>
    invoke<null>("join_tags", { from, into }),
  deleteTag: (id: string) => invoke<null>("delete_tag", { id }),
  recordTags: () => invoke<RecordTags>("record_tags"),
  /** What changed from the `known` tags to these. Those that something else changed meanwhile stay. */
  setTags: (kind: Tagged, id: string, known: string[], tags: string[]) =>
    invoke<null>("set_tags", { kind, id, known, tags }),
  notes: () => invoke<Notes>("notes"),
  /** An empty one removes it. */
  setNote: (kind: Noted, id: string, note: string) =>
    invoke<null>("set_note", { kind, id, note }),
  cashEntries: () => invoke<CashEntry[]>("cash_entries"),
  /** All of them or none. */
  saveCash: (entries: CashEntry[], isNew: boolean) =>
    invoke<null>("save_cash", { entries, isNew }),
  deleteCash: (id: string) => invoke<null>("delete_cash", { id }),
  /** Today. */
  cashBalances: () => invoke<CashBalance[]>("cash_balances"),
  /** `null` for the first known balance, or without an exchange rate. */
  cashGap: (entry: CashEntry) => invoke<CashGap | null>("cash_gap", { entry }),
  /** With `check`, those that fire are recorded first. */
  alerts: (check: boolean) => invoke<AlertStatus[]>("alerts", { check }),
  /** What an alert with this rule would look at now. */
  readAlert: (rule: AlertRule) => invoke<AlertRead>("read_alert", { rule }),
  saveAlert: (alert: Alert, isNew: boolean) =>
    invoke<null>("save_alert", { alert, isNew }),
  deleteAlert: (id: string) => invoke<null>("delete_alert", { id }),
  /** The user saw what it told on this day. */
  dismissAlert: (id: string, firedOn: string) =>
    invoke<null>("dismiss_alert", { id, firedOn }),
  /** Whether the application can start checks without a window itself, on Linux. */
  canScheduleChecks: () => invoke<boolean>("can_schedule_checks"),
  /**
   * On Linux, the core checks the alerts every hour while the window is open, if the updates are
   * automatic or the checks without a window are on. Calls this when it has something new, with
   * whether it fetched prices.
   */
  followChecks: (automatic: boolean, follow: (prices: boolean) => void) =>
    invoke<null>("follow_checks", {
      automatic,
      interface: new Channel(follow),
    }),
  /** Holds these checks during an update of the prices. */
  beginUpdate: () => invoke<null>("begin_update"),
  endUpdate: (whole: boolean) => invoke<null>("end_update", { whole }),
  /** What the checks of the alerts without a window cannot read from the page. */
  setBackgroundChecks: (on: boolean, language: Language) =>
    invoke<null>("set_background_checks", { on, language }),
  /** The wealth of the whole portfolio today, to start from. */
  fireStart: (currency: Currency) =>
    invoke<FireStart>("fire_start", { currency }),
  simulateFire: (entries: FireEntries) =>
    invoke<FireResult>("simulate_fire", { entries }),
  risks: ({ account }: Scope, currency: Currency, entries: RiskEntries) =>
    invoke<Risks>("risks", { account, currency, entries }),
  /** Refuses what the risk analysis could not use. */
  checkRiskEntries: (entries: RiskEntries) =>
    invoke<null>("check_risk_entries", { entries }),
  manualItems: () => invoke<KnownItem[]>("manual_items"),
  /** Both or none. */
  addManualItem: (item: ManualItem, value: ManualValue) =>
    invoke<null>("add_manual_item", { item, value }),
  updateManualItem: (item: ManualItem) =>
    invoke<null>("update_manual_item", { item }),
  /** With all its values. */
  deleteManualItem: (id: string) => invoke<null>("delete_manual_item", { id }),
  /** By date. */
  manualValues: (item: string) =>
    invoke<ManualValue[]>("manual_values", { item }),
  /** Replaces the value of the same day. */
  setManualValue: (item: string, value: ManualValue) =>
    invoke<null>("set_manual_value", { item, value }),
  deleteManualValue: (item: string, date: string) =>
    invoke<null>("delete_manual_value", { item, date }),
  manualEvolution: (item: string, period: PeriodChoice, visible?: Visible) =>
    invoke<Series<string>>("manual_evolution", { item, period, visible }),
  /** All of them or none. */
  confirmDividends: (dividends: ReceivedDividend[]) =>
    invoke<null>("confirm_dividends", { dividends }),
  ignoreDividends: (dividends: DividendKey[]) =>
    invoke<null>("ignore_dividends", {
      dividends: dividends.map(({ account, asset, exDate }) => ({
        account,
        asset,
        exDate,
      })),
    }),
  heldUnits: (account: string, asset: string, date: string) =>
    invoke<{ quantity: string; short: boolean }>("held_units", {
      account,
      asset,
      date,
    }),
  splits: (asset: string) => invoke<Split[]>("splits", { asset }),
  saveSplit: (split: Split, oldDate: string | null) =>
    invoke<null>("save_split", { split, oldDate }),
  deleteSplit: (asset: string, date: string) =>
    invoke<null>("delete_split", { asset, date }),
  prices: (asset: string) => invoke<Price[]>("prices", { asset }),
  setPrice: (price: Price) => invoke<null>("set_price", { price }),
  deletePrice: (asset: string, date: string) =>
    invoke<null>("delete_price", { asset, date }),
  /** The next update fetches the price of this day, entered or deleted by hand until now. */
  restorePrice: (asset: string, date: string) =>
    invoke<null>("restore_price", { asset, date }),
  /** Days whose price was deleted by hand. */
  deletedPrices: (asset: string) =>
    invoke<string[]>("deleted_prices", { asset }),
  exchangeRates: () => invoke<ExchangeRate[]>("exchange_rates"),
  setExchangeRate: (rate: ExchangeRate) =>
    invoke<null>("set_exchange_rate", { rate }),
  deleteExchangeRate: (date: string) =>
    invoke<null>("delete_exchange_rate", { date }),
  search: (source: Listing["source"], text: string) =>
    invoke<Found[]>("search_listings", { source, text }),
  links: () => invoke<Links>("links"),
  /** Asks the source first: refused if its prices are in another currency. */
  linkAsset: (asset: string, listing: Listing) =>
    invoke<null>("link_asset", { asset, listing }),
  watched: () => invoke<Watched[]>("watched"),
  watchAsset: (asset: string, watched: boolean) =>
    invoke<null>("watch_asset", { asset, watched }),
  /**
   * Follows a listing with a new asset, unless one already has it. Asks the source first, like
   * `linkAsset`. Returns the asset followed.
   */
  watchListing: (asset: Asset, listing: Listing) =>
    invoke<string>("watch_listing", { asset, listing }),
  unlinkAsset: (asset: string) => invoke<null>("unlink_asset", { asset }),
  answerSplit: ({ asset, date }: Split, apply: boolean) =>
    invoke<null>("answer_reported_split", { asset, date, apply }),
  /** The last price known at this moment on the clock of the device. Nothing is stored. */
  proposePrice: (
    asset: string,
    date: string,
    at: string | null,
    currency: Currency,
  ) => invoke<Proposal>("propose_price", { asset, date, at, currency }),
  /** With `index`, also what the comparison with this asset needs. */
  updateSteps: (currency: Currency, index?: string) =>
    invoke<UpdateStep[]>("update_steps", { currency, index }),
  runUpdateStep: (step: UpdateStep, currency: Currency, index?: string) =>
    invoke<UpdateFailure[]>("run_update_step", { step, currency, index }),
  overview: (period: PeriodChoice, currency: Currency) =>
    invoke<Overview>("overview", { period, currency }),
  stockMood: (ask: MoodRequest) =>
    invoke<MoodAnswer<StockMood>>("stock_mood", { ask }),
  coinMood: (ask: MoodRequest) =>
    invoke<MoodAnswer<CoinMood>>("coin_mood", { ask }),
  /** Opens the page of CNN in the browser of the user, except on Android. */
  openFearAndGreed: () => invoke<null>("open_fear_and_greed"),
  /** What the portfolio or an account is made of today. */
  allocation: ({ account }: Scope, base: Base, currency: Currency) =>
    invoke<Allocation>("allocation", { account, base, currency }),
  /** The best and worst assets of the portfolio or of an account over a period. */
  ranking: ({ account }: Scope, period: PeriodChoice, currency: Currency) =>
    invoke<Ranking>("ranking", { account, period, currency }),
  /** The goal is what the purchases of a month must reach. Without one, any purchase counts. */
  streaks: ({ account }: Scope, goal: string | null, currency: Currency) =>
    invoke<Streaks>("streaks", { account, goal, currency }),
  /** With `visible`, only for these days, whose figures still are those of the period. */
  evolution: (
    scope: Scope,
    period: PeriodChoice,
    currency: Currency,
    visible?: Visible,
  ) =>
    invoke<Series<Result>>("evolution", {
      ...scope,
      period,
      currency,
      visible,
    }),
  /** Like `evolution`, for the portfolio or an account next to an index. */
  comparison: (
    { account }: Scope,
    index: string,
    period: PeriodChoice,
    currency: Currency,
    visible?: Visible,
  ) =>
    invoke<IndexComparison>("comparison", {
      account,
      index,
      period,
      currency,
      visible,
    }),
  /** Like `evolution`, for the portfolio or an account. */
  netWorthEvolution: (
    { account }: Scope,
    period: PeriodChoice,
    currency: Currency,
    visible?: Visible,
  ) =>
    invoke<Series<Worth>>("net_worth_evolution", {
      account,
      period,
      currency,
      visible,
    }),
  priceEvolution: (asset: string, period: PeriodChoice, visible?: Visible) =>
    invoke<PriceEvolution>("price_evolution", { asset, period, visible }),
  /** Asks where to write the file. `false` if the user cancelled. */
  exportData: (title: string, format: ExportFormat) =>
    invoke<boolean>("export_data", { title, format }),
  /** Asks for a file and reads it. `null` if the user cancelled. */
  openImport: (title: string) =>
    invoke<ImportFile | null>("open_import", { title }),
  /** Reads the same file again. */
  readImport: (separator: string, hasHeader: boolean) =>
    invoke<ImportFile>("read_import", { separator, hasHeader }),
  /** What the import would do. Replaces the plan before. */
  planImport: (choices: ImportChoices) =>
    invoke<ImportPlan>("plan_import", { choices }),
  /** At most 200 rows of a plan, of one status or of all. */
  importRows: (
    id: number,
    status: RowStatus | null,
    start: number,
    count: number,
  ) => invoke<ImportRow[]>("import_rows", { id, status, start, count }),
  /** Records what the plan with this number adds, all of it or nothing. */
  runImport: (id: number) => invoke<null>("run_import", { id }),
  forgetImport: () => invoke<null>("forget_import"),
  /** Asks where to write the file. `false` if the user cancelled. */
  exportBackup: (title: string, password: string | null) =>
    invoke<boolean>("export_backup", { title, password }),
  /**
   * Asks for a file and reads it. `null` if the user cancelled. After the error `password_needed`,
   * `unlockBackup` reads the same file.
   */
  importBackup: (title: string) =>
    invoke<Comparison | null>("import_backup", { title }),
  unlockBackup: (password: string) =>
    invoke<Comparison>("unlock_backup", { password }),
  /** Name of the other installation whose data can be copied. */
  otherInstallation: () => invoke<string | null>("other_installation"),
  openOtherInstallation: () => invoke<Comparison>("open_other_installation"),
  automaticBackups: () => invoke<AutomaticBackup[]>("automatic_backups"),
  openAutomaticBackup: (name: string) =>
    invoke<Comparison>("open_automatic_backup", { name }),
  /** Replaces the portfolio by the backup of the comparison with this number. */
  restoreBackup: (id: number) => invoke<null>("restore_backup", { id }),
  /** What merging the backup of the comparison with this number would change. */
  previewMerge: (id: number) => invoke<Merge>("preview_merge", { id }),
  /** Some of the changes of the preview or of the merge, from this one. */
  mergeChanges: (id: number, start: number) =>
    invoke<MergeChange[]>("merge_changes", { id, start }),
  /** Merges the backup of the preview. */
  mergeBackup: (id: number) => invoke<Merge>("merge_backup", { id }),
  /** Calls this with the state of the synchronisation, now and after each change. */
  watchSync: (follow: (state: SyncState) => void) =>
    invoke<null>("watch_sync", { interface: new Channel(follow) }),
  /** Shows a new code to pair with, until `closePairing`. */
  openPairing: () => invoke<null>("open_pairing"),
  closePairing: () => invoke<null>("close_pairing"),
  /** Pairs with the device that shows this code, typed or scanned. */
  enterPairingCode: (code: string) =>
    invoke<null>("enter_pairing_code", { code }),
  renameDevice: (id: string, name: string) =>
    invoke<null>("rename_device", { id, name }),
  forgetDevice: (id: string) => invoke<null>("forget_device", { id }),
  startSync: (id: string) => invoke<null>("start_sync", { id }),
  cancelSync: () => invoke<null>("cancel_sync"),
  /** What the last synchronisation changed on this device. */
  receivedMerge: (id: number) => invoke<Merge>("received_merge", { id }),
  /** Gives up the backup read last. */
  forgetBackup: () => invoke<null>("forget_backup"),
};
