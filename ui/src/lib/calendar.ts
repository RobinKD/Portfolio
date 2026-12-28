/**
 * Days and months of the calendar, as YYYY-MM-DD and YYYY-MM text: no time zone can move them, and
 * their order is that of the text.
 */
import type { Language } from "./format";

/** What a day can hold, each with a mark of its own. */
export const OPERATIONS = [
  "buy",
  "sell",
  "short_sell",
  "buy_back",
  "dividend",
  "interest",
  "borrow_fee",
  "owed_dividend",
] as const;
export type Operation = (typeof OPERATIONS)[number];

/** How many operations of each kind a day has. */
export type DayCounts = Partial<Record<Operation, number>>;

const DAYS_IN_WEEK = 7;
const MONTHS_IN_YEAR = 12;
/** Sunday is 0. */
const FIRST_WEEKDAY = { en: 0, fr: 1 } as const;
/** A Sunday, to name the days of the week. */
const ANY_SUNDAY = "2024-01-07";

const toDate = (day: string) => new Date(`${day}T00:00:00Z`);

/** The day as text, or `or` outside the years 0000 to 9999, which text of this form can't hold. */
function toDay(date: Date, or: string): string {
  const day = date.toISOString().slice(0, 10);
  return /^\d{4}-/.test(day) ? day : or;
}

export const monthOf = (day: string) => day.slice(0, 7);

export function addDays(day: string, count: number): string {
  const date = toDate(day);
  date.setUTCDate(date.getUTCDate() + count);
  return toDay(date, day);
}

/** The same day in another month, or the last one of that month if it is shorter. */
export function addMonths(day: string, count: number): string {
  const date = toDate(`${monthOf(day)}-01`);
  date.setUTCMonth(date.getUTCMonth() + count);
  return inMonth(day, monthOf(toDay(date, day)));
}

/** The same day in this month, or the last one of the month if it is shorter. */
export function inMonth(day: string, month: string): string {
  const last = daysOf(month).at(-1) ?? day;
  const moved = month + day.slice(7);
  return moved < last ? moved : last;
}

function daysOf(month: string): string[] {
  const date = toDate(`${month}-01`);
  const days: string[] = [];
  const index = date.getUTCMonth();
  while (date.getUTCMonth() === index) {
    days.push(`${month}-${String(date.getUTCDate()).padStart(2, "0")}`);
    date.setUTCDate(date.getUTCDate() + 1);
  }
  return days;
}

/** The weeks of a month, each of seven days: `null` for those of another month. */
export function weeksOf(
  month: string,
  language: Language,
): (string | null)[][] {
  const days = daysOf(month);
  const weekday = toDate(`${month}-01`).getUTCDay();
  const before =
    (weekday - FIRST_WEEKDAY[language] + DAYS_IN_WEEK) % DAYS_IN_WEEK;
  const count = Math.ceil((before + days.length) / DAYS_IN_WEEK);
  return Array.from({ length: count }, (_, week) =>
    Array.from(
      { length: DAYS_IN_WEEK },
      (_, index) => days[week * DAYS_IN_WEEK + index - before] ?? null,
    ),
  );
}

/** The day a key leads to in the grid, or `null` for a key it does not use. */
export function dayAfterKey(
  day: string,
  { key, shiftKey }: Pick<KeyboardEvent, "key" | "shiftKey">,
  language: Language,
): string | null {
  const months = shiftKey ? MONTHS_IN_YEAR : 1;
  const week = () =>
    weeksOf(monthOf(day), language)
      .find((days) => days.includes(day))
      ?.filter((other) => other !== null);
  switch (key) {
    case "ArrowLeft":
      return addDays(day, -1);
    case "ArrowRight":
      return addDays(day, 1);
    case "ArrowUp":
      return addDays(day, -DAYS_IN_WEEK);
    case "ArrowDown":
      return addDays(day, DAYS_IN_WEEK);
    case "Home":
      return week()?.[0] ?? day;
    case "End":
      return week()?.at(-1) ?? day;
    case "PageUp":
      return addMonths(day, -months);
    case "PageDown":
      return addMonths(day, months);
    default:
      return null;
  }
}

/** Counts the operations of each day. */
export function countByDay(
  entries: readonly { date: string; operation: Operation }[],
): Map<string, DayCounts> {
  const days = new Map<string, DayCounts>();
  for (const { date, operation } of entries) {
    const counts = days.get(date) ?? {};
    counts[operation] = (counts[operation] ?? 0) + 1;
    days.set(date, counts);
  }
  return days;
}

/** The latest of these sorted days in a month. */
const latestIn = (days: readonly string[], month: string) =>
  days.findLast((day) => monthOf(day) === month);

/** The day to show for a month: its latest one with operations, or else the same day as now. */
export function dayIn(
  days: readonly string[],
  month: string,
  day: string,
): string {
  return latestIn(days, month) ?? inMonth(day, month);
}

/** The latest day of the closest earlier month that has operations. */
export function busyBefore(
  days: readonly string[],
  month: string,
): string | undefined {
  return days.findLast((day) => monthOf(day) < month);
}

/** The latest day of the closest later month that has operations. */
export function busyAfter(
  days: readonly string[],
  month: string,
): string | undefined {
  const next = days.find((day) => monthOf(day) > month);
  return next && latestIn(days, monthOf(next));
}

/**
 * The day to open on: the latest one with operations in the current month, or else in the last
 * month that has some. Operations that are all to come are better than an empty month.
 */
export function openingDay(days: readonly string[], today: string): string {
  const month = monthOf(today);
  return (
    latestIn(days, month) ??
    busyBefore(days, month) ??
    busyAfter(days, month) ??
    today
  );
}

/** Years before the current one that can always be chosen, to enter older operations. */
const PAST_YEARS = 10;

/** The years to choose from: those with operations, and those around today and the one shown. */
export function yearsToChoose(
  days: readonly string[],
  day: string,
  today: string,
): string[] {
  const current = Number(today.slice(0, 4));
  const recent = Array.from({ length: PAST_YEARS + 1 }, (_, index) =>
    String(current - index).padStart(4, "0"),
  );
  const years = [...days, day].map((other) => other.slice(0, 4));
  return [...new Set([...recent, ...years])].sort();
}

const formatter = (language: Language, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(language, { ...options, timeZone: "UTC" });

/** A day in full, with its day of the week. */
export function formatDay(day: string, language: Language): string {
  return formatter(language, { dateStyle: "full" }).format(toDate(day));
}

/** A month with its year. */
export function formatMonth(month: string, language: Language): string {
  const options = { month: "long", year: "numeric" } as const;
  return formatter(language, options).format(toDate(`${month}-01`));
}

/** The names of the twelve months, with their number as in a date. */
export function monthNames(
  language: Language,
): { value: string; label: string }[] {
  const long = formatter(language, { month: "long" });
  return Array.from({ length: MONTHS_IN_YEAR }, (_, index) => {
    const value = String(index + 1).padStart(2, "0");
    return { value, label: long.format(toDate(`2024-${value}-01`)) };
  });
}

/** The names of the days, from the first one of the week. */
export function weekdayNames(
  language: Language,
): { short: string; long: string }[] {
  const short = formatter(language, { weekday: "short" });
  const long = formatter(language, { weekday: "long" });
  return Array.from({ length: DAYS_IN_WEEK }, (_, index) => {
    const date = toDate(addDays(ANY_SUNDAY, FIRST_WEEKDAY[language] + index));
    // French adds a dot, which only takes room here.
    return {
      short: short.format(date).replace(".", ""),
      long: long.format(date),
    };
  });
}
