/** Entities on screen, and texts and formats in the current language. */
import { checkAlerts } from "./alerts.svelte";
import {
  type Account,
  api,
  type Asset,
  type CashEntry,
  type Income,
  type IncomeKind,
  type KnownItem,
  type Links,
  type Listing,
  type Notes,
  type RecordTags,
  type TagUse,
  type Transaction,
  type Watched,
} from "./api";
import { describeError, type Field, FieldError } from "./errors";
import { formatDate, formatTime, parseDecimal } from "./format";
import { en, type Messages } from "./messages/en";
import { fr } from "./messages/fr";
import { language, saveSettings, settings } from "./settings.svelte";

interface Entities {
  accounts: Account[];
  assets: Asset[];
  transactions: Transaction[];
  incomes: Income[];
  cash: CashEntry[];
  /** Things without a market price, and debts. */
  items: KnownItem[];
  /** By asset. */
  links: Links;
  watched: Watched[];
  /** By name. */
  tags: TagUse[];
  tagged: RecordTags;
  /** Of the accounts and assets. */
  notes: Notes;
}

export const entities: Entities = $state({
  accounts: [],
  assets: [],
  transactions: [],
  incomes: [],
  cash: [],
  items: [],
  links: {},
  watched: [],
  tags: [],
  tagged: { assets: {}, transactions: {}, incomes: {} },
  notes: { accounts: {}, assets: {} },
});

/** Whether anything was sold short: without, nothing about it is shown before it is chosen. */
export const hasShortSales = () =>
  entities.transactions.some(({ kind }) => kind === "short_sell");

/** Whether it is paid for units sold short, unlike a dividend or interest, which is received. */
export const isCost = (kind: IncomeKind) =>
  kind === "borrow_fee" || kind === "owed_dividend";

/** Reads everything again, after a change, and checks the alerts. */
export async function reload(): Promise<void> {
  const [
    accounts,
    assets,
    transactions,
    incomes,
    cash,
    items,
    links,
    watched,
    tags,
    tagged,
    notes,
  ] = await Promise.all([
    api.accounts(),
    api.assets(),
    api.transactions(),
    api.incomes(),
    api.cashEntries(),
    api.manualItems(),
    api.links(),
    api.watched(),
    api.tags(),
    api.recordTags(),
    api.notes(),
  ]);
  Object.assign(entities, {
    accounts,
    assets,
    transactions,
    incomes,
    cash,
    items,
    links,
    watched,
    tags,
  });
  Object.assign(entities.tagged, tagged);
  Object.assign(entities.notes, notes);
  // An account that is gone would otherwise be shown again by itself if it came back.
  const account = chosenAccount();
  if (settings.account !== account) chooseAccount(account);
  await checkAlerts();
}

/** After a change of prices alone, or on another day. */
export async function readWatched(): Promise<void> {
  entities.watched = await api.watched();
}

export const isWatched = (id: string) =>
  entities.watched.some(({ asset }) => asset === id);

/**
 * The assets to choose from for what counts in the portfolio, by name: those that are only followed
 * come last, so that none of them is proposed before one of the portfolio.
 */
export function assetsToEnter(): Asset[] {
  const { assets, transactions } = entities;
  const last = assets.filter(
    ({ id }) =>
      isWatched(id) && !transactions.some(({ asset }) => asset === id),
  );
  return [...assets.filter((asset) => !last.includes(asset)), ...last];
}

const messages = { en, fr };

export function t(): Messages {
  return messages[language()];
}

export function accountName(id: string): string {
  return entities.accounts.find((account) => account.id === id)?.name ?? "?";
}

/** With a single account, there is nothing to choose. */
export const canChooseAccount = () => entities.accounts.length > 1;

/**
 * The account the overview and the transactions show, or an empty text for all of them, also once
 * the chosen one is gone.
 */
export function chosenAccount(): string {
  const { account } = settings;
  return canChooseAccount() &&
    entities.accounts.some(({ id }) => id === account)
    ? account
    : "";
}

/** The index of the comparison, if the user chose one that still exists. Watching it no longer is not needed. */
export const chosenIndex = () =>
  entities.assets.find(({ id }) => id === settings.index);

export function chooseAccount(id: string): void {
  settings.account = id;
  saveSettings();
}

/** What can be chosen: all the accounts together, then each one. */
export const accountChoices = () => [
  { id: "", name: t().accounts.all },
  ...entities.accounts,
];

/** Where a new entry goes, unless the user chooses another account in its form. */
export const accountOfNew = () =>
  chosenAccount() || (entities.accounts[0]?.id ?? "");

/** A title that says which account it is about, if one is chosen. */
export function titleOf(title: string, account: string): string {
  return account ? t().accounts.titleOf(title, accountName(account)) : title;
}

/** A page of a list asks for hundreds of names: looking through all the assets each time is slow. */
const assetNames = $derived(
  new Map(entities.assets.map(({ id, name }) => [id, name])),
);

export function assetName(id: string): string {
  return assetNames.get(id) ?? "?";
}

export function listingText({ source, symbol }: Listing): string {
  return `${t().search.sources[source]}, ${symbol}`;
}

/** A value with where it comes from. */
export function originText(value: string, fetched = false): string {
  const { origins } = t().market;
  return `${value} · ${fetched ? origins.fetched : origins.manual}`;
}

export function errorText(error: unknown): string {
  const names = { account: accountName, asset: assetName };
  return describeError(error, t(), language(), names);
}

export function dateText(date: string): string {
  return formatDate(date, language());
}

/** A date with the time, if there is one. */
export function momentText(date: string, time: string | null): string {
  return time === null ? dateText(date) : `${dateText(date)}, ${time}`;
}

export function timeText(time: string): string {
  return formatTime(time, language());
}

/** Reads a decimal typed in a field, or throws the error to show. */
export function readDecimal(text: string, field: Field): string {
  const parsed = parseDecimal(text, language());
  if (!parsed.ok) throw new FieldError(parsed.code, field);
  return parsed.value;
}
