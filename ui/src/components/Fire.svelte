<script lang="ts">
  import { api, type FirePoint, type Reached, type Series } from "../lib/api";
  import { dayNumber } from "../lib/chart";
  import { isAppError } from "../lib/errors";
  import { fire, saveFire, showExample } from "../lib/fire.svelte";
  import {
    formatAxisDate,
    formatMoney,
    formatShare,
    formatWhole,
    isSome,
  } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { oldItemNotes, seriesNotes } from "../lib/notes";
  import { risks } from "../lib/risks.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import {
    accountName,
    chosenAccount,
    entities,
    errorText,
    readDecimal,
    t,
  } from "../lib/state.svelte";
  import { afterUpdates, refreshSections } from "../lib/update.svelte";
  import { zoomed } from "../lib/zoom.svelte";
  import Chart from "./Chart.svelte";
  import Missing from "./Missing.svelte";

  const texts = $derived(t().fire);
  const currency = $derived(settings.currency);
  const amounts = $derived(fire.amounts[currency]);
  const money = (value: string) => formatWhole(value, currency, language());
  const percent = (value: string) => formatShare(value, language());
  const monthText = (date: string) =>
    formatAxisDate(new Date(`${date}T00:00:00Z`), "month", language());

  api.appInfo().then(
    ({ demo }) => {
      if (demo) showExample();
    },
    () => undefined,
  );

  // Asked again after an update or a change of the data.
  const worth = $derived(readWorth());
  const known = latest(() => worth);
  const isTyped = $derived(amounts.start.trim() !== "");
  const own = $derived(
    known.isCurrent && known.value
      ? fire.goods
        ? known.value.withGoods
        : known.value.withoutGoods
      : null,
  );
  const missing = $derived.by(() => {
    const error = known.failure?.error;
    return !isTyped && isAppError(error) && error.code === "missing_data"
      ? error.missing
      : [];
  });
  /** What makes the net worth less certain, and so all that is computed from it. */
  const startNotes = $derived.by(() => {
    if (!known.value) return [];
    const { uncertain, old, oldRates, oldItems, estimated } = known.value;
    const series = { uncertain, old, oldRates, step: 1, points: [] };
    const counted = oldItems.filter(
      ({ item }) =>
        fire.goods || entities.items.find(({ id }) => id === item)?.debt,
    );
    return [
      ...seriesNotes({ ...series, oldOpening: [] }, true),
      ...oldItemNotes(counted),
      ...(estimated ? [t().cash.estimated] : []),
    ];
  });

  const result = $derived(simulate());
  const loaded = latest(() => result);
  const outlook = $derived(loaded.value?.outlook);
  const wrong = $derived.by(() => {
    const error = loaded.failure?.error;
    return isAppError(error) && "field" in error ? error.field : null;
  });

  const FIELDS = ["saving", "expenses"] as const;
  const RATES = [
    ["withdrawalRate", "withdrawal_rate"],
    ["annualReturn", "annual_return"],
    ["inflation", "inflation"],
  ] as const;

  const figures = $derived.by(() => {
    if (!loaded.value) return [];
    const { target, monthly, outlook } = loaded.value;
    return [
      ...(target === null
        ? []
        : [{ label: texts.target, value: money(target) }]),
      ...(outlook
        ? [{ label: texts.time, value: timeText(outlook.entered) }]
        : []),
      ...(outlook?.entered.date && outlook.entered.months !== 0
        ? [{ label: texts.date, value: monthText(outlook.entered.date) }]
        : []),
      ...(monthly === null
        ? []
        : [{ label: texts.monthly, value: money(monthly) }]),
    ];
  });

  const series = $derived.by((): Series<FirePoint> | null => {
    const points = outlook?.points ?? [];
    if (points.length === 0) return null;
    return {
      step: 1,
      points: points.map((value) => ({ date: value.date, value })),
      uncertain: false,
      old: [],
      oldRates: [],
      oldOpening: [],
    };
  });
  const zoom = zoomed({
    key: () => `${currency} ${series?.points.at(-1)?.date ?? ""}`,
    whole: () => series,
    isCurrent: () => loaded.isCurrent,
    // Every point is already there.
    ask: () => Promise.reject(new Error("nothing finer")),
  });
  /** The chart first tells the day on which the target is reached, until the user reads another. */
  let day = $derived(
    outlook?.entered.date ? dayNumber(outlook.entered.date) : null,
  );
  const lines = $derived.by(() => {
    if (!outlook) return [];
    return (["entered", "lower", "higher"] as const).map((key) => ({
      name: texts.withReturn(percent(outlook[key].annualReturn)),
      values: zoom.points.map(({ value }) => value?.[key] ?? null),
      stepped: false,
      // Not by their colours alone.
      ...(key === "entered"
        ? {}
        : { dashed: zoom.points.map(() => true), isDashed: true }),
    }));
  });

  function readWorth() {
    afterUpdates();
    return api.fireStart(settings.currency);
  }

  async function simulate() {
    const optional = (text: string, field: "start" | "saving" | "expenses") =>
      text.trim() === "" ? null : readDecimal(text, field);
    const { withdrawalRate, annualReturn, inflation } = fire.rates;
    const expenses = optional(amounts.expenses, "expenses");
    const monthly = risks.expenses[currency];
    return api.simulateFire({
      start: optional(amounts.start, "start") ?? own,
      saving: optional(amounts.saving, "saving"),
      expenses,
      ...(expenses === null && monthly ? { monthlyExpenses: monthly } : {}),
      withdrawalRate: readDecimal(withdrawalRate, "withdrawal_rate"),
      annualReturn: readDecimal(annualReturn, "annual_return"),
      inflation: readDecimal(inflation, "inflation"),
    });
  }

  function timeText({ months }: Reached): string {
    if (months === null) return texts.never;
    if (months === 0) return texts.already;
    return texts.duration(Math.floor(months / 12), months % 12);
  }
</script>

<section aria-labelledby="fire-title">
  <header><h2 id="fire-title">{texts.title}</h2></header>
  <p class="hint">{texts.explained}</p>
  {#if chosenAccount()}
    <p class="hint">{texts.allAccounts(accountName(chosenAccount()))}</p>
  {/if}

  <div class="filters spaced">
    <label>
      {t().withUnit(t().optional(t().fields.start), currency)}
      <input
        bind:value={amounts.start}
        oninput={saveFire}
        inputmode="text"
        autocomplete="off"
        aria-invalid={wrong === "start"}
        aria-describedby="fire-start"
      />
    </label>
    {#each FIELDS as field (field)}
      <label>
        {t().withUnit(t().fields[field], currency)}
        <!-- Many number keyboards of phones have no minus. -->
        <input
          bind:value={amounts[field]}
          oninput={saveFire}
          inputmode={field === "saving" ? "text" : "decimal"}
          autocomplete="off"
          aria-invalid={wrong === field}
        />
      </label>
    {/each}
    {#each RATES as [key, field] (key)}
      <label>
        {t().withUnit(t().fields[field], "%")}
        <input
          bind:value={fire.rates[key]}
          oninput={saveFire}
          inputmode={key === "withdrawalRate" ? "decimal" : "text"}
          autocomplete="off"
          aria-invalid={wrong === field}
        />
      </label>
    {/each}
  </div>

  <div id="fire-start">
    {#if isTyped}
      <p class="hint">{texts.typed}</p>
    {:else if known.failure}
      <p class={missing.length > 0 ? "hint" : "error"}>
        {missing.length > 0 ? "" : errorText(known.failure.error)}
        {texts.incomplete}
      </p>
    {:else if own !== null}
      <p class="hint">{texts.startFrom(money(own))}</p>
      {#if known.value && isSome(known.value.debts)}
        <p class="hint">
          {texts.debts(money(known.value.debts))}
          {!fire.goods && isSome(known.value.goods) ? texts.debtsAlone : ""}
        </p>
      {/if}
      {#each startNotes as note (note)}<p class="hint">{note}</p>{/each}
    {/if}
  </div>
  {#if !isTyped && known.value && isSome(known.value.goods)}
    <label class="check">
      <input type="checkbox" bind:checked={fire.goods} onchange={saveFire} />
      <span>{texts.goods(money(known.value.goods))}</span>
    </label>
    <p class="hint">
      {texts.goodsHint}
      {fire.goods ? texts.goodsCounted : ""}
    </p>
  {/if}
  <Missing {missing} onsaved={refreshSections} />

  {#if loaded.failure}
    <p class="error spaced" role="alert">
      {errorText(loaded.failure.error)}
      {RATES.some(([, field]) => field === wrong) ? texts.limits : ""}
    </p>
  {/if}
</section>

{#if loaded.value}
  {const { target, monthly, fromMonthly } = $derived(loaded.value)}
  <section class={{ waiting: !loaded.isCurrent }}>
    <header><h3>{texts.result}</h3></header>
    {#if target === null}<p class="hint">{texts.needsExpenses}</p>{/if}
    {#if fromMonthly !== undefined}
      <p class="hint">
        {texts.fromMonthly(formatMoney(fromMonthly, currency, language()))}
      </p>
    {/if}
    {#if amounts.saving.trim() === ""}
      <p class="hint">{texts.needsSaving}</p>
    {/if}
    {#if figures.length > 0}
      <dl class="figures" aria-live="polite">
        {#each figures as { label, value } (label)}
          <div>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    {#if outlook && outlook.entered.months !== 0}
      {#each [outlook.lower, outlook.higher] as other (other.annualReturn)}
        <p class="hint">
          {texts.otherwise(percent(other.annualReturn), timeText(other))}
        </p>
      {/each}
    {/if}
    {#if target !== null || monthly !== null}
      <div class="spaced">
        {#each texts.warnings as warning (warning)}
          <p class="hint">{warning}</p>
        {/each}
      </div>
    {/if}
  </section>
  {#if series}
    <section>
      <header><h3>{texts.chart}</h3></header>
      <div class="chart-box">
        <Chart
          waiting={!loaded.isCurrent}
          label={texts.chart}
          {zoom}
          bind:day
          dates={zoom.points.map(({ date }) => date)}
          {lines}
          unit={currency}
          format={money}
          fromZero
          dayText={monthText}
          notes={[texts.curves]}
          empty=""
        />
      </div>
    </section>
  {/if}
{/if}
