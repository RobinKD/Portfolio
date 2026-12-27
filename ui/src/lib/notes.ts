import type { Series } from "./api";
import { t } from "./state.svelte";

/** What to know about the values of a chart. */
export function seriesNotes({
  step,
  points,
  uncertain,
}: Series<unknown>): string[] {
  const { chart, overview } = t();
  const missing = points.filter((point) => point.value === null).length;
  return [
    uncertain && overview.uncertain,
    missing > 0 && missing < points.length && chart.gaps,
    step > 1 && chart.step(step),
  ].filter((note) => typeof note === "string");
}
