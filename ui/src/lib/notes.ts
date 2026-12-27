import type { Series } from "./api";
import { assetName, dateText, t } from "./state.svelte";

/** More names than this are only counted. */
const MAX_NAMES = 3;

/** What to know about the values of a chart. With several assets, those with an old price are named. */
export function seriesNotes(
  { step, points, uncertain, old }: Series<unknown>,
  several: boolean,
): string[] {
  const { chart, overview } = t();
  const missing = points.filter((point) => point.value === null).length;
  return [
    uncertain && overview.uncertain,
    oldText(old, several),
    missing > 0 && missing < points.length && chart.gaps,
    step > 1 && chart.step(step),
  ].filter((note) => typeof note === "string");
}

function oldText(
  old: Series<unknown>["old"],
  several: boolean,
): string | false {
  const { overview } = t();
  const [first] = old;
  if (!first) return false;
  if (!several) return overview.oldPrice(dateText(first.date));
  const names = old
    .slice(0, MAX_NAMES)
    .map(({ asset, date }) => t().withUnit(assetName(asset), dateText(date)))
    .join(", ");
  const others = old.length - MAX_NAMES;
  return overview.oldPrices(
    others > 0 ? overview.andOthers(names, others) : names,
  );
}
