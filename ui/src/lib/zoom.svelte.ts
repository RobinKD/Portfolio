import type { Series, Visible } from "./api";
import { dayNumber, toDate } from "./chart";
import { finer, fit, span, stepOf, type View, visible } from "./zoom";

/** Zooming quickly asks the engine once, after this time without a change. */
const PAUSE_MS = 150;

/** What a chart needs to show a part of its period. */
export interface Zoom {
  readonly period: View;
  readonly view: View;
  readonly isWhole: boolean;
  /** `null` shows the whole period again. */
  show: (view: View | null) => void;
}

export interface Zoomed<T> extends Zoom {
  /** Of the whole period, with more of them in the visible part once they are known. */
  readonly points: Series<T>["points"];
  /** The visible part. */
  readonly visible: Series<T>;
  readonly failure: { error: unknown } | null;
}

interface Source<T> {
  /** The zoom starts again when this changes. */
  key: () => string;
  /** The last series of the whole period. */
  whole: () => Series<T> | null;
  /** Whether it answers the current question. */
  isCurrent: () => boolean;
  /** Asks for a part of the same series. */
  ask: (visible: Visible) => Promise<Series<T>>;
}

const toText = (day: number) => toDate(day).toISOString().slice(0, 10);

/** Zoom of a series: the points already known stay until the finer ones of the view arrive. */
export function zoomed<T>(source: Source<T>): Zoomed<T> {
  let chosen = $state.raw<{ key: string; view: View } | null>(null);
  /** Finer points of a part of a whole series, and only of that one. */
  let detail = $state.raw<{
    of: Series<T>;
    part: View;
    series: Series<T>;
  } | null>(null);
  let failure = $state.raw<{ error: unknown } | null>(null);

  const whole = $derived(source.whole());
  const period = $derived.by(() => {
    const day = (index: number) => {
      const point = whole?.points.at(index);
      return point ? dayNumber(point.date) : 0;
    };
    return { first: day(0), last: day(-1) };
  });
  const part = $derived(
    chosen?.key === source.key() ? fit(chosen.view, period) : null,
  );
  const view = $derived(part ?? period);
  const fine = $derived(part && detail?.of === whole ? detail : null);

  const points = $derived.by(() => {
    if (!whole) return [];
    if (!fine) return whole.points;
    const [from, to] = visible(
      whole.points.map(({ date }) => dayNumber(date)),
      fine.part,
    );
    return [
      ...whole.points.slice(0, from),
      ...fine.series.points,
      ...whole.points.slice(to),
    ];
  });

  /** The part to ask for, unless the known points are fine enough. */
  const wanted = $derived.by(() => {
    if (!whole || !part) return null;
    const asked = finer(part, period, whole.step);
    if (!asked) return null;
    const covered =
      fine &&
      fine.part.first <= part.first &&
      fine.part.last >= part.last &&
      stepOf(fine.part) <= stepOf(asked);
    return covered ? null : asked;
  });
  const wantedText = $derived(
    wanted ? `${toText(wanted.first)} ${toText(wanted.last)}` : "",
  );

  $effect(() => {
    // Or it would come back with an earlier period.
    if (chosen && chosen.key !== source.key()) chosen = null;
  });

  let asking = false;
  let closed = false;
  // Without its chart nothing here changes any more, so an unfinished zoom would ask for ever.
  $effect(() => () => {
    closed = true;
  });

  /** One question at a time. An answer that is no longer wanted is dropped. */
  async function refine() {
    if (asking) return;
    asking = true;
    while (!closed && whole && wanted && source.isCurrent()) {
      const [of, part, text] = [whole, wanted, wantedText];
      try {
        const [start = "", end = ""] = text.split(" ");
        const series = await source.ask({ start, end });
        if (of === whole && text === wantedText) {
          detail = { of, part, series };
          failure = null;
        }
      } catch (error) {
        if (of === whole && text === wantedText) {
          // Trying again at once would fail again.
          failure = { error };
          break;
        }
      }
      // The view can change faster than the engine answers.
      await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
    }
    asking = false;
  }

  $effect(() => {
    if (wantedText === "" || !whole || !source.isCurrent()) return;
    const timer = setTimeout(() => void refine(), PAUSE_MS);
    return () => {
      clearTimeout(timer);
    };
  });

  return {
    get points() {
      return points;
    },
    get visible() {
      const [from, to] = visible(
        points.map(({ date }) => dayNumber(date)),
        view,
      );
      const covered = fine && span(fine.part) >= span(view) && !wanted;
      const step = covered ? fine.series.step : (whole?.step ?? 1);
      const nothing = {
        uncertain: false,
        old: [],
        oldRates: [],
        oldOpening: [],
      };
      return {
        ...(whole ?? nothing),
        step,
        points: points.slice(from, to),
      };
    },
    get failure() {
      return part ? failure : null;
    },
    get period() {
      return period;
    },
    get view() {
      return view;
    },
    get isWhole() {
      return part === null;
    },
    show(next) {
      chosen = next && { key: source.key(), view: next };
    },
  };
}
