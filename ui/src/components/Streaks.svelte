<script lang="ts">
  import { api } from "../lib/api";
  import { isAppError } from "../lib/errors";
  import { formatAxisDate, formatMoney } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { oldRateNotes } from "../lib/notes";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import {
    chosenAccount,
    errorText,
    readDecimal,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import type { InvestedMonth, Streak } from "../lib/streaks";
  import { afterUpdates, refreshSections } from "../lib/update.svelte";
  import Missing from "./Missing.svelte";
  import OwnInput from "./OwnInput.svelte";

  /** Months in a row with a purchase, whatever the period of the page. */

  const texts = $derived(t().streaks);
  const account = $derived(chosenAccount());
  const goal = $derived(settings.goals[settings.currency]);
  const result = $derived(load());
  const loaded = latest(() => result);
  const found = $derived(loaded.value);
  const wrong = $derived.by(() => {
    const error = loaded.failure?.error;
    return isAppError(error) && "field" in error;
  });
  const missing = $derived(
    found?.failure?.code === "missing_data" ? found.failure.missing : [],
  );
  /** Purchases can be below the goal of this answer: without one, they would count. */
  const isEmpty = $derived(!found?.hadGoal && !found?.longest);
  /** The month to read, from the oldest. First the current one. */
  let chosen = $state(11);

  async function load() {
    afterUpdates();
    const amount =
      goal.trim() === "" ? null : readDecimal(goal, "monthly_goal");
    const scope = account ? { account } : {};
    const streaks = await api.streaks(scope, amount, settings.currency);
    return { ...streaks, hadGoal: amount !== null };
  }

  const monthText = (month: string, style: "month" | "short" = "month") =>
    formatAxisDate(new Date(`${month}T00:00:00Z`), style, language());
  const isCurrent = (index: number) => index === 11;

  /** Not by its colour alone. */
  const markOf = ({ counts, amount }: InvestedMonth, index: number) =>
    counts ? "✓" : amount === null ? "?" : isCurrent(index) ? "…" : "–";

  function describe(month: InvestedMonth, index: number): string {
    const { amount, purchases, counts } = month;
    const sum =
      amount === null
        ? texts.unknown
        : formatMoney(amount, settings.currency, language());
    const state = counts
      ? texts.counts
      : isCurrent(index)
        ? texts.running
        : texts.countsNot;
    return t().actions.of(
      monthText(month.month),
      `${purchases === 0 ? texts.none : texts.purchases(purchases, sum)}, ${state}`,
    );
  }

  function lengthOf(streak: Streak | null): string {
    if (!streak) return texts.months(0);
    const { first, last, months } = streak;
    return t().withUnit(
      texts.months(months),
      first === last
        ? monthText(first)
        : texts.range(monthText(first), monthText(last)),
    );
  }
</script>

<section aria-labelledby="streaks-title">
  <header>
    <h2 id="streaks-title">{titleOf(texts.title, account)}</h2>
  </header>
  <p class="hint">{texts.hint}</p>
  <div class="filters spaced">
    <label>
      {t().withUnit(t().optional(t().fields.monthly_goal), settings.currency)}
      <OwnInput
        bind:value={settings.goals[settings.currency]}
        onsave={saveSettings}
        inputmode="decimal"
        aria-invalid={wrong}
      />
    </label>
  </div>
  <Missing {missing} onsaved={refreshSections} />
  {#if loaded.failure}
    <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
  {:else if !found}
    <p class="empty">{t().loading}</p>
  {:else if isEmpty}
    <p class="empty">{texts.empty}</p>
  {:else}
    {const read = $derived(found.lastMonths[chosen])}
    <div class={{ streaks: true, waiting: !loaded.isCurrent }}>
      <dl class="summary">
        <div>
          <dt>{texts.current}</dt>
          <dd>{lengthOf(found.current)}</dd>
        </div>
        <div>
          <dt>{texts.longest}</dt>
          <dd>{lengthOf(found.longest)}</dd>
        </div>
      </dl>
      <div class="months" role="radiogroup" aria-label={texts.lastMonths}>
        {#each found.lastMonths as month, index (month.month)}
          <label class={{ counts: month.counts, running: isCurrent(index) }}>
            <input
              type="radio"
              name="streak-month"
              value={index}
              aria-label={describe(month, index)}
              bind:group={chosen}
            />
            <span aria-hidden="true">{monthText(month.month, "short")}</span>
            <strong aria-hidden="true">{markOf(month, index)}</strong>
          </label>
        {/each}
      </div>
      {#if read}<p class="spaced">{describe(read, chosen)}</p>{/if}
      {#if found.failure}<p class="hint">{texts.incomplete}</p>{/if}
      {#each oldRateNotes(found.oldRates) as note (note)}
        <p class="hint">{note}</p>
      {/each}
    </div>
  {/if}
</section>
