/** Decimal numbers as text. They are never converted to a JavaScript number, which would round. */
import type { Currency } from "./api";
import { privacy } from "./privacy.svelte";

export type Language = "en" | "fr";

export type ParsedDecimal =
  | { ok: true; value: string }
  | { ok: false; code: "invalid" | "ambiguous_number" };

const SEPARATOR = { en: ".", fr: "," } as const;
/** Between thousands: an ordinary space, or one that keeps the number on one line. */
const SPACES = /[ \u00a0\u202f]/g;
const DECIMAL =
  /^(-?)(\d*|[1-9]\d{0,2}(?:[ \u00a0\u202f]\d{3})+)(?:([.,])(\d+))?$/;

/**
 * Reads a number typed with a decimal comma or dot, and maybe with spaces between thousands.
 *
 * No other thousands separator is accepted. The separator of the other language is refused when it
 * could be one: in English, "1,234" may mean 1234 or 1.234.
 */
export function parseDecimal(text: string, language: Language): ParsedDecimal {
  const match = DECIMAL.exec(text.trim());
  const [, sign = "", typed = "", separator, fraction] = match ?? [];
  const whole = typed.replace(SPACES, "");
  if (!match || (whole === "" && fraction === undefined)) {
    const grouped = /^-?\d+([.,\s']\d+)+$/.test(text.trim());
    return { ok: false, code: grouped ? "ambiguous_number" : "invalid" };
  }
  if (fraction === undefined) return { ok: true, value: sign + whole };
  // The last thousands after a space can be followed by others after a comma or a dot.
  const looksGrouped =
    (whole !== typed || /^[1-9]\d{0,2}$/.test(whole)) && fraction.length === 3;
  if (separator !== SEPARATOR[language] && looksGrouped) {
    return { ok: false, code: "ambiguous_number" };
  }
  return { ok: true, value: `${sign}${whole || "0"}.${fraction}` };
}

/** Text for an input field: every digit, no thousands separator. */
export function editDecimal(value: string, language: Language): string {
  return value.replace(".", SEPARATOR[language]);
}

/**
 * Making a formatter takes far longer than using it, and a page of a list needs hundreds. There are
 * only as many as there are ways to format.
 */
function reused<Options, Formatter>(
  create: (language: Language, options: Options) => Formatter,
): (language: Language, options: Options) => Formatter {
  const known = new Map<string, Formatter>();
  return (language, options) => {
    const key = language + JSON.stringify(options);
    const formatter = known.get(key) ?? create(language, options);
    known.set(key, formatter);
    return formatter;
  };
}

const numberFormat = reused(
  (language, options: Intl.NumberFormatOptions) =>
    new Intl.NumberFormat(language, options),
);
const dateFormat = reused(
  (language, options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(language, options),
);

/** Formats decimal text. Given text, `Intl` keeps every digit instead of rounding to a double. */
function format(
  value: string,
  language: Language,
  options: Intl.NumberFormatOptions,
): string {
  return numberFormat(language, options).format(
    value as Intl.StringNumericLiteral,
  );
}

/** Instead of an amount of the user. As many for each, or their number would tell how large it is. */
export const HIDDEN = "••••";
let isRevealed = false;

/**
 * Writes amounts even if they are hidden, for what is being entered or confirmed. Only around texts
 * written on the spot: a derived one would keep them.
 */
export function revealed<T>(write: () => T): T {
  const before = isRevealed;
  isRevealed = true;
  try {
    return write();
  } finally {
    isRevealed = before;
  }
}

/** An amount of money or a quantity of the user, which can be hidden: no logic may read the text. */
const formatOwn: typeof format = (...values) =>
  privacy.hidden && !isRevealed ? HIDDEN : format(...values);

const ALL_DIGITS = 28;
/** Enough for any real holding, and short when a split left an endless fraction. */
const RESULT_DIGITS = 8;
/** Enough for the cost of a unit, unless it is worth less than 1. */
const COST_DIGITS = 4;

/** A number that is neither an amount nor a quantity of the user, such as an exchange rate. */
export function formatNumber(value: string, language: Language): string {
  return format(value, language, { maximumFractionDigits: ALL_DIGITS });
}

export function formatQuantity(value: string, language: Language): string {
  return formatOwn(value, language, { maximumFractionDigits: ALL_DIGITS });
}

/** Quantity that results from a calculation. */
export function formatHeld(value: string, language: Language): string {
  return formatOwn(value, language, { maximumFractionDigits: RESULT_DIGITS });
}

/** Average cost of one unit, which results from a calculation. */
export function formatUnitCost(
  value: string,
  currency: Currency,
  language: Language,
): string {
  return formatOwn(value, language, {
    ...money(currency),
    maximumFractionDigits: /^-?0*(\.|$)/.test(value)
      ? RESULT_DIGITS
      : COST_DIGITS,
  });
}

/** Amount rounded to cents. */
export function formatMoney(
  value: string,
  currency: Currency,
  language: Language,
): string {
  return formatOwn(value, language, money(currency));
}

/** An estimate, in whole units: cents would promise too much. */
export function formatWhole(
  value: string,
  currency: Currency,
  language: Language,
): string {
  return formatOwn(value, language, {
    ...money(currency),
    maximumFractionDigits: 0,
  });
}

/** Gain with its sign, so that it does not depend on a colour. */
export function formatGain(
  value: string,
  currency: Currency,
  language: Language,
): string {
  return formatOwn(value, language, {
    ...money(currency),
    signDisplay: "exceptZero",
  });
}

/** Percentage with its sign, unless it never has one: "12.5" is 12.5 %. */
export function formatPercent(
  value: string,
  language: Language,
  signDisplay: "exceptZero" | "never" = "exceptZero",
): string {
  return format(value, language, {
    style: "unit",
    unit: "percent",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
    signDisplay,
  });
}

/** The threshold of an alert, on the side where it is reached. */
export interface Compared {
  side: "above" | "below";
  threshold: string;
  /** `null` for a percentage. */
  currency: Currency | null;
}

/**
 * A value compared with a threshold: an amount, or a percentage with its sign. It has as many digits
 * as the threshold, and rounding never makes it reach it: 2499.996 is not shown as 2500.00.
 */
export function formatCompared(
  value: string,
  { side, threshold, currency }: Compared,
  language: Language,
): string {
  const digits = Math.max(2, threshold.split(".")[1]?.length ?? 0);
  const write = currency === null ? format : formatOwn;
  return write(value, language, {
    ...(currency === null
      ? { style: "unit", unit: "percent", signDisplay: "exceptZero" }
      : money(currency)),
    minimumFractionDigits: 2,
    maximumFractionDigits: digits,
    roundingMode: side === "above" ? "floor" : "ceil",
  });
}

/** Percentage without a sign, with every digit entered. */
export function formatShare(value: string, language: Language): string {
  return format(value, language, {
    style: "unit",
    unit: "percent",
    maximumFractionDigits: ALL_DIGITS,
  });
}

/** Amount or price of one unit, with every digit entered. */
export function formatPrice(
  value: string,
  currency: Currency,
  language: Language,
): string {
  return formatOwn(value, language, {
    ...money(currency),
    maximumFractionDigits: ALL_DIGITS,
  });
}

/** Whether an amount is not zero. */
export function isSome(value: string): boolean {
  return /[1-9]/.test(value);
}

/** A name in a direction of its own. Without its direction characters, which could end that early. */
export const isolated = (name: string) =>
  `\u2068${name.replace(/[\u202a-\u202e\u2066-\u2069]/g, "")}\u2069`;

/** Unit of the vertical axis of a chart. */
export type Unit = Currency | "percent";

const COMPACT_FROM = 4;
const SCIENTIFIC_FROM = 15;
const SCIENTIFIC_BELOW = -7;

/**
 * Label of an axis: short, but with enough digits to tell two marks apart. Marks are multiples of
 * ten to the power `exponent`, and the largest is about ten to the power `magnitude`.
 */
export function formatTick(
  value: string,
  unit: Unit,
  { exponent, magnitude }: { exponent: number; magnitude: number },
  language: Language,
): string {
  const write = unit === "percent" ? format : formatOwn;
  const style: Intl.NumberFormatOptions =
    unit === "percent" ? { style: "unit", unit } : money(unit);
  if (magnitude >= SCIENTIFIC_FROM || magnitude <= SCIENTIFIC_BELOW) {
    const digits = {
      minimumFractionDigits: 0,
      maximumFractionDigits: Math.max(0, magnitude - exponent),
    };
    if (/^-?0e/.test(value))
      return write("0", language, { ...style, ...digits });
    const notation = "scientific";
    return write(value, language, { ...style, ...digits, notation });
  }
  const thousands = Math.floor(magnitude / 3) * 3;
  const digits = Math.max(0, thousands - exponent);
  if (magnitude >= COMPACT_FROM && digits <= 2) {
    return write(value, language, {
      ...style,
      notation: "compact",
      minimumFractionDigits: 0,
      maximumFractionDigits: digits,
    });
  }
  const decimals = Math.max(0, -exponent);
  // An amount has cents or none: 0.50, not 0.5.
  const shown = decimals === 1 && unit !== "percent" ? 2 : decimals;
  return write(value, language, {
    ...style,
    minimumFractionDigits: shown,
    maximumFractionDigits: shown,
  });
}

function money(currency: Currency): Intl.NumberFormatOptions {
  return { style: "currency", currency, currencyDisplay: "narrowSymbol" };
}

/** Formats a YYYY-MM-DD date. */
export function formatDate(date: string, language: Language): string {
  const day = new Date(`${date}T00:00:00Z`);
  if (Number.isNaN(day.getTime())) return date;
  const options = { dateStyle: "medium", timeZone: "UTC" } as const;
  return dateFormat(language, options).format(day);
}

const AXIS_DATES = {
  day: { day: "numeric", month: "short" },
  month: { month: "short", year: "numeric" },
  year: { year: "numeric" },
  short: { month: "short" },
} as const;

/** Label of a time axis. */
export function formatAxisDate(
  date: Date,
  style: keyof typeof AXIS_DATES,
  language: Language,
): string {
  const options = { ...AXIS_DATES[style], timeZone: "UTC" } as const;
  return new Intl.DateTimeFormat(language, options).format(date);
}

/** Formats a UTC time such as 2024-01-31T12:00:00Z in the time zone of the device. */
export function formatTime(time: string, language: Language): string {
  const moment = new Date(time);
  if (Number.isNaN(moment.getTime())) return time;
  const options = { dateStyle: "medium", timeStyle: "medium" } as const;
  return new Intl.DateTimeFormat(language, options).format(moment);
}

/** Today in the local time zone, as YYYY-MM-DD. */
export function today(now = new Date()): string {
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${String(now.getFullYear())}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
