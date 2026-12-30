/**
 * Geometry of the charts. A position on the screen may be rounded, so amounts become numbers here,
 * and only here: what the user reads is always formatted from the decimal text.
 */
const DAY_MS = 24 * 60 * 60 * 1000;

/** Number of a YYYY-MM-DD date, to place it on an axis. Day 0 is 1970-01-01. */
export const dayNumber = (date: string) =>
  Date.parse(`${date}T00:00:00Z`) / DAY_MS;

export const toDate = (day: number) => new Date(day * DAY_MS);

export const toNumber = (amount: string) => Number(amount);

/** A mark of the vertical axis. `text` is its exact decimal value, for `formatTick`. */
export interface Tick {
  value: number;
  text: string;
}

export interface Scale {
  ticks: Tick[];
  low: number;
  high: number;
  /** The ticks are multiples of 1, 2 or 5 times ten to this power. */
  exponent: number;
}

const INTERVALS = 4;

/** Round marks around all values, and around zero if it is the baseline. */
export function amountScale(values: number[], fromZero: boolean): Scale {
  const known = fromZero || values.length === 0 ? [...values, 0] : values;
  let low = known.reduce((a, b) => Math.min(a, b));
  let high = known.reduce((a, b) => Math.max(a, b));
  if (high - low <= Math.max(Math.abs(low), Math.abs(high)) * 1e-9) {
    // A flat line runs through the middle, or along the bottom if it is zero.
    const margin = Math.abs(high) / 10 || 1;
    low = high === 0 ? 0 : low - margin;
    high += margin;
  }
  const raw = (high - low) / INTERVALS;
  const exponent = Math.floor(Math.log10(raw));
  const power = 10 ** exponent;
  const factor = [1, 2, 5].find((each) => raw <= each * power * 1.000001) ?? 10;
  const step = factor * power;
  const first = Math.floor(low / step + 1e-6);
  const last = Math.ceil(high / step - 1e-6);
  const ticks = Array.from({ length: last - first + 1 }, (_, index) => {
    const multiple = (first + index) * factor;
    return {
      value: (first + index) * step,
      text: `${String(multiple)}e${String(exponent)}`,
    };
  });
  return { ticks, low: first * step, high: last * step, exponent };
}

export interface Line {
  name: string;
  /** `null` where nothing is known. */
  values: (string | null)[];
  /** The value stays the same until it changes at once. */
  stepped: boolean;
  /** Days on which the value is less certain, drawn with dashes. */
  dashed?: boolean[];
  /** Whether all of it is, also in the legend. */
  isDashed?: boolean;
}

/** Whether these lines have nothing to draw. */
export const isBlank = (lines: Line[]) =>
  lines.every(({ values }) => values.every((value) => value === null));

export type DateStyle = "day" | "month" | "year";

export interface DateTicks {
  days: number[];
  style: DateStyle;
}

/** Steps of the time axis, from the shortest. */
const STEPS: { style: DateStyle; every: number; days: number }[] = [
  ...[1, 2, 7, 14].map((every) => ({
    style: "day" as const,
    every,
    days: every,
  })),
  ...[1, 2, 3, 6].map((every) => ({
    style: "month" as const,
    every,
    days: every * 28,
  })),
  ...[1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000].map((every) => ({
    style: "year" as const,
    every,
    days: every * 365,
  })),
];

/** The most round days, months or years between two days whose labels fit in this width. */
export function dateTicks(
  first: number,
  last: number,
  width: number,
  labelWidths: Record<DateStyle, number>,
): DateTicks {
  const span = last - first;
  if (span === 0) return { days: [first], style: "day" };
  const fitting = STEPS.find(
    ({ style, days }) => (days / span) * width >= labelWidths[style],
  );
  const { style, every } = fitting ?? { style: "year", every: 10_000 };
  const next = (day: number) => {
    // Weeks start on Monday, and day 0 is a Thursday.
    if (style === "day") return nextMultiple(day + 3, every) - 3;
    return nextMonth(day, style === "year" ? every * 12 : every);
  };
  const days = [];
  for (let day = next(first - 1); day <= last; day = next(day)) days.push(day);
  return { days, style };
}

const nextMultiple = (value: number, every: number) =>
  (Math.floor(value / every) + 1) * every;

/** First day of the next month whose number, counted from year 0, is a multiple of `every`. */
function nextMonth(day: number, every: number): number {
  const date = toDate(day);
  const month = date.getUTCFullYear() * 12 + date.getUTCMonth();
  // Not `Date.UTC`, which reads the year 50 as 1950.
  const first = new Date(0);
  first.setUTCFullYear(0, nextMultiple(month, every), 1);
  return first.getTime() / DAY_MS;
}

/** Index of the day closest to this position on the axis. `days` are sorted. */
export function nearest(days: number[], position: number): number {
  let best = 0;
  days.forEach((day, index) => {
    const distance = Math.abs(day - position);
    if (distance < Math.abs((days[best] ?? 0) - position)) best = index;
  });
  return best;
}

export type Point = [x: number, y: number];

/** The lines between neighbours, dashed if one of both days is. A day without neighbours has none. */
export function strokes(
  points: (Point | null)[],
  dashed: boolean[] = [],
): { points: Point[]; dashed: boolean }[] {
  const parts: { points: Point[]; dashed: boolean }[] = [];
  let last: Point | null = null;
  points.forEach((point, index) => {
    if (point && last) {
      const isDashed = [index - 1, index].some((day) => dashed[day]);
      const part = parts.at(-1);
      if (part?.points.at(-1) === last && part.dashed === isDashed)
        part.points.push(point);
      else parts.push({ points: [last, point], dashed: isDashed });
    }
    last = point;
  });
  return parts;
}

/** The parts of a line between its gaps. */
export function runs(points: (Point | null)[]): Point[][] {
  const parts: Point[][] = [[]];
  for (const point of points) {
    if (point) parts.at(-1)?.push(point);
    else parts.push([]);
  }
  return parts.filter((part) => part.length > 0);
}

/** Path of a line. A stepped one keeps each value until the next day that has one. */
export function path(points: Point[], stepped: boolean): string {
  const place = (value: number) => value.toFixed(1);
  return points
    .map(([x, y], index) => {
      if (index === 0) return `M${place(x)} ${place(y)}`;
      return stepped ? `H${place(x)}V${place(y)}` : `L${place(x)} ${place(y)}`;
    })
    .join("");
}

/** The text with the lowest and the highest value, to describe a line. */
export function extremes(values: string[]): [string, string] | null {
  const [first] = values;
  if (first === undefined) return null;
  const pick = (better: (a: number, b: number) => boolean) =>
    values.reduce(
      (best, value) => (better(toNumber(value), toNumber(best)) ? value : best),
      first,
    );
  return [pick((a, b) => a < b), pick((a, b) => a > b)];
}
