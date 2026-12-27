/**
 * The part of a period that a chart shows. It only chooses days: the figures of each day stay those
 * of the period. Days are numbers like in `chart.ts`, with fractions while a finger moves the view.
 */
export interface View {
  first: number;
  last: number;
}

/** The shortest view, unless the period is shorter. */
const MIN_DAYS = 7;
/** Days between the first and the last of the 400 points that the engine gives at most. */
const MAX_STEPS = 399;
/** Less than this part of a day comes from rounding. */
const NOTHING = 1e-6;

export const span = ({ first, last }: View) => last - first;

const clamp = (value: number, { first, last }: View) =>
  Math.min(Math.max(value, first), last);

/** A view inside the period, or `null` if it is all of it. */
function place(first: number, length: number, period: View): View | null {
  if (length >= span(period) - NOTHING) return null;
  const from = clamp(first, {
    first: period.first,
    last: period.last - length,
  });
  return { first: from, last: from + length };
}

/** Allowed number of days for a view as long as this one. */
const allowed = (length: number, period: View) =>
  Math.min(Math.max(length, MIN_DAYS), span(period));

/** The same view in a period that may have changed. */
export const fit = (view: View, period: View) =>
  place(view.first, allowed(span(view), period), period);

export const canZoomIn = (view: View, period: View) =>
  span(view) > allowed(0, period) + NOTHING;

/** Shows `factor` times as many days, with this one at the same place. */
export function zoom(
  view: View,
  period: View,
  factor: number,
  day: number,
): View | null {
  const length = allowed(span(view) * factor, period);
  const part = span(view) > 0 ? (day - view.first) / span(view) : 0;
  return place(day - part * length, length, period);
}

export const move = (view: View, period: View, days: number) =>
  place(view.first + days, span(view), period);

/** Moves the view as little as possible to show this day. */
export function reveal(view: View, period: View, day: number): View | null {
  const start = clamp(view.first, { first: day - span(view), last: day });
  return place(start, span(view), period);
}

/** The closest whole day inside the view. */
export const inside = (day: number, { first, last }: View) =>
  clamp(day, { first: Math.ceil(first), last: Math.floor(last) });

/** Indexes of the first visible day and of the one after the last. `days` are sorted. */
export function visible(days: number[], view: View): [number, number] {
  const from = days.findIndex((day) => day >= view.first - NOTHING);
  if (from < 0) return [days.length, days.length];
  const to = days.findIndex((day) => day > view.last + NOTHING);
  return [from, to < 0 ? days.length : to];
}

/**
 * The days to ask for to show this view finely, or `null` if the points of the whole period, `step`
 * days apart, are as good. A short view asks for more than it shows, to move without waiting.
 */
export function finer(view: View, period: View, step: number): View | null {
  let [first, last] = [Math.floor(view.first), Math.ceil(view.last)];
  const spare = MAX_STEPS - (last - first);
  if (spare > 0) {
    last = Math.min(first - Math.floor(spare / 2) + MAX_STEPS, period.last);
    last = Math.max(last, Math.min(period.first + MAX_STEPS, period.last));
    first = Math.max(last - MAX_STEPS, period.first);
  }
  return stepOf({ first, last }) < step ? { first, last } : null;
}

/** Days between two points when the engine is asked for this view. */
export const stepOf = (view: View) =>
  Math.max(1, Math.ceil(span(view) / MAX_STEPS));
