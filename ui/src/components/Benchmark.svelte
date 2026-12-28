<script lang="ts">
  import {
    api,
    type ComparedSide,
    type IndexComparison,
    type Visible,
  } from "../lib/api";
  import { isAppError, type MissingData } from "../lib/errors";
  import { formatGain, formatMoney, formatPercent } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import {
    dayRemarks,
    netGainName,
    openingNotes,
    returnName,
    seriesNotes,
  } from "../lib/notes";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import {
    chosenAccount,
    chosenIndex,
    dateText,
    entities,
    errorText,
    isWatched,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import {
    afterUpdates,
    refreshSections,
    update,
    updateAfterChange,
  } from "../lib/update.svelte";
  import { zoomed } from "../lib/zoom.svelte";
  import Chart from "./Chart.svelte";
  import Choice from "./Choice.svelte";
  import Gain from "./Gain.svelte";
  import Missing from "./Missing.svelte";
  import Periods from "./Periods.svelte";
  import UpdateBar from "./UpdateBar.svelte";

  /** The holdings of the chosen account next to the same money in an index. */

  const SIDES = ["portfolio", "twin", "difference"] as const;
  type Side = (typeof SIDES)[number];
  const PARTS = ["short", "cash", "items", "interest"] as const;

  const texts = $derived(t().benchmark);
  const account = $derived(chosenAccount());
  const index = $derived(chosenIndex());
  const options = $derived([
    { value: "", label: texts.none },
    ...entities.assets
      .filter(({ id }) => isWatched(id) || id === index?.id)
      .map(({ id, name }) => ({ value: id, label: name })),
  ]);
  /** Alone, so that reading the assets again, with new objects, asks for nothing. */
  const indexId = $derived(index?.id ?? "");
  const request = $derived({
    index: indexId,
    scope: account ? { account } : {},
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(load());
  const loaded = latest(() => result);
  const zoom = zoomed({
    key: () => JSON.stringify(request),
    whole: () => loaded.value,
    isCurrent: () => loaded.isCurrent,
    ask,
  });

  const failure = $derived(loaded.failure?.error ?? loaded.value?.failure);
  const missing = $derived(
    isAppError(failure) && failure.code === "missing_data"
      ? failure.missing
      : [],
  );
  /** An index without a price at the time is only missing because no update asked for it. */
  const lacksIndex = $derived(missing.some(isOfIndex));
  const canUpdate = $derived(
    update.available &&
      !!entities.links[request.index] &&
      (lacksIndex || !!loaded.value?.late),
  );

  function isOfIndex(item: MissingData) {
    return item.kind === "price" && item.asset === request.index;
  }

  function load() {
    afterUpdates();
    return ask();
  }

  function ask(visible?: Visible): Promise<IndexComparison> {
    const { index, scope, period } = request;
    return index
      ? api.comparison(scope, index, period, settings.currency, visible)
      : new Promise(() => undefined);
  }

  function choose(id: string) {
    settings.index = id;
    saveSettings();
    if (id && entities.links[id]) updateAfterChange(id);
  }

  const money = (value: string) =>
    formatMoney(value, settings.currency, language());
  const gain = (value: string) =>
    formatGain(value, settings.currency, language());
  const percent = (value: string | null) =>
    value === null ? "–" : formatPercent(value, language());

  const rows = $derived([
    {
      name: t().overview.marketValue,
      cell: ({ marketValue }: ComparedSide, side: Side) =>
        side === "difference" ? gain(marketValue) : money(marketValue),
    },
    {
      name: netGainName(),
      cell: ({ netGain }: ComparedSide) => gain(netGain),
    },
    {
      name: returnName(),
      cell: ({ returnPercent }: ComparedSide) => percent(returnPercent),
    },
  ]);

  /** What makes these figures special, before what is true of all of them. */
  function notesOf({ late, oldTrades, leftOut }: IndexComparison): string[] {
    const parts = PARTS.filter((part) => leftOut[part]);
    return [
      late && texts.late(dateText(late)),
      late && canUpdate && texts.earlier,
      oldTrades &&
        texts.oldTrades(
          oldTrades.count,
          dateText(oldTrades.date),
          dateText(oldTrades.price),
        ),
      parts.length > 0 &&
        texts.leftOut(parts.map((part) => texts.parts[part]).join(", ")),
    ].filter((note) => typeof note === "string");
  }
</script>

<section aria-labelledby="benchmark-title">
  <header>
    <h2 id="benchmark-title">{titleOf(texts.title, account)}</h2>
  </header>
  <div class="form spaced">
    <Choice
      label={texts.choice}
      bind:value={() => request.index, choose}
      {options}
    />
  </div>
  {#if index}
    {@render comparison(index.name)}
  {:else}
    <p class="hint spaced">{texts.suggestion}</p>
    {#if options.length > 1}<p class="hint spaced">{texts.choose}</p>{/if}
    {#if update.available}<p class="hint spaced">{texts.firstUpdate}</p>{/if}
  {/if}
</section>

{#snippet comparison(name: string)}
  {const found = $derived(loaded.value)}
  {#if canUpdate}
    {#if lacksIndex}<p class="spaced named">{texts.noPrices(name)}</p>{/if}
    {#if settings.automatic === "off"}
      <p class="hint spaced">{texts.onDemand}</p>
    {/if}
    <UpdateBar />
  {/if}
  <Missing
    missing={canUpdate ? missing.filter((item) => !isOfIndex(item)) : missing}
    onsaved={refreshSections}
  />
  <div class={["chart-box", { short: !!loaded.failure || found?.isEmpty }]}>
    <Periods />
    {#if loaded.failure}
      {#if missing.length === 0}
        <p class="error">{errorText(loaded.failure.error)}</p>
      {/if}
    {:else if !found}
      <p class="empty">{t().loading}</p>
    {:else if found.isEmpty}
      <p class="empty">{texts.empty}</p>
    {:else}
      {const { points } = $derived(zoom)}
      {const sides = $derived([
        { name: texts.holdings, side: "portfolio" as const },
        { name: texts.twin, side: "twin" as const },
      ])}
      <Chart
        {zoom}
        label={texts.chart}
        waiting={!loaded.isCurrent}
        dates={points.map(({ date }) => date)}
        remarks={dayRemarks(points, true)}
        notes={[
          ...seriesNotes(zoom.visible, true),
          ...openingNotes(zoom.visible.oldOpening, true),
          ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
        ]}
        unit={settings.currency}
        format={money}
        empty={t().chart.nothing}
        lines={sides.map(({ name, side }) => ({
          name,
          values: points.map(({ value }) => value?.[side] ?? null),
          dashed: points.map(({ old }) => !!old),
          stepped: false,
        }))}
      />
    {/if}
  </div>
  {#if found}
    <div class={{ waiting: !loaded.isCurrent }}>
      {#if found.figures && !found.isEmpty}
        {@render table(found.figures)}
        <p class="hint spaced">{texts.points}</p>
      {/if}
      {#each notesOf(found) as note (note)}
        <p class="hint spaced">{note}</p>
      {/each}
    </div>
  {/if}
  {#each [texts.how, texts.distributing, texts.advice] as note (note)}
    <p class="hint spaced">{note}</p>
  {/each}
{/snippet}

{#snippet table(figures: Record<Side, ComparedSide>)}
  {const names = $derived({
    portfolio: texts.holdings,
    twin: texts.twin,
    difference: texts.difference,
  })}
  <table class="spaced" aria-label={texts.title}>
    <thead>
      <tr>
        <td></td>
        {#each SIDES as side (side)}
          <th scope="col" class="number">{names[side]}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as { name, cell } (name)}
        <tr>
          <th scope="row">{name}</th>
          {#each SIDES as side (side)}
            <td class="number" data-label={names[side]}>
              <Gain text={cell(figures[side], side)} />
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}
