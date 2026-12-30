import { api, type Overview } from "./api";
import { settings } from "./settings.svelte";
import { afterUpdates } from "./update.svelte";

let last: { question: string; answer: Promise<Overview> } | null = null;

/**
 * The results of the chosen period in the shown currency, asked again after each change. The home
 * and the page of an asset in front of it ask at the same instant, so they share one answer.
 */
export function askOverview(): Promise<Overview> {
  afterUpdates();
  const { period: kind, start, end, currency } = settings;
  const question = JSON.stringify([kind, start, end, currency]);
  if (last?.question === question) return last.answer;
  const asked = {
    question,
    answer: api.overview({ kind, start, end }, currency),
  };
  last = asked;
  // Later, the portfolio can be another one.
  queueMicrotask(() => {
    if (last === asked) last = null;
  });
  return asked.answer;
}
