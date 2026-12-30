<script lang="ts" generics="Row extends ResultRow">
  import type { Currency, Outcome, Performance } from "../lib/api";
  import {
    formatGain,
    formatMoney,
    formatPercent,
    isSome,
  } from "../lib/format";
  import { gainName, type ResultRow } from "../lib/holdings";
  import { sinceNames } from "../lib/notes";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";
  import Gain from "./Gain.svelte";

  /** Results to open: a table where there is room, else rows of two lines whose amounts switch. */
  interface Props {
    label: string;
    rows: Row[];
    currency: Currency;
    asTable: boolean;
    onopen: (row: Row) => void;
  }

  let { label, rows, currency, asTable, onopen }: Props = $props();

  const texts = $derived(t().overview);
  const shown = $derived(settings.gains || "percent");
  const other = $derived(shown === "percent" ? "money" : "percent");
  const money = (value: string) => formatMoney(value, currency, language());

  const gainText = (performance: Performance, as: typeof shown) => {
    const { unrealisedPercent, unrealisedGain } = performance;
    if (as === "money") return formatGain(unrealisedGain, currency, language());
    return unrealisedPercent === null
      ? "–"
      : formatPercent(unrealisedPercent, language());
  };

  function amountsName({ name, outcome }: Row): string {
    if ("error" in outcome) return "";
    const { performance } = outcome;
    const gain = `${gainName(performance, shown)} ${gainText(performance, shown)}`;
    const amounts = `${money(performance.marketValue)}, ${gain}`;
    return texts.switches(t().actions.of(name, amounts), texts.gainsAs[other]);
  }

  const openName = ({ name, badge, detail }: Row) =>
    t().actions.of(
      t().actions.details,
      [name, badge, detail].filter(Boolean).join(", "),
    );

  function problem(outcome: Outcome): string {
    if (!("error" in outcome)) return "";
    return outcome.error.code === "missing_data"
      ? texts.incomplete
      : errorText(outcome.error);
  }

  const performances = $derived(
    rows.flatMap(({ outcome }) =>
      "performance" in outcome ? [outcome.performance] : [],
    ),
  );
  const columnsOf = (some: Performance[]) => [
    texts.marketValue,
    texts.investedCapital,
    sinceNames(some).gain,
    sinceNames(some).percent,
  ];
  const cells = (performance: Performance) => [
    money(performance.marketValue),
    // A short sale invests nothing: what it was sold for is under the name.
    isSome(performance.short.sold) && !isSome(performance.investedCapital)
      ? "–"
      : money(performance.investedCapital),
    gainText(performance, "money"),
    gainText(performance, "percent"),
  ];

  function onswitch() {
    settings.gains = other;
    saveSettings();
  }
</script>

{#snippet opener(row: Row)}
  <button
    type="button"
    aria-label={openName(row)}
    onclick={() => {
      onopen(row);
    }}
  >
    <span>
      <strong>{row.name}</strong>
      {#if row.badge}<span class="badge">{row.badge}</span>{/if}
    </span>
    {#if row.detail}<small>{row.detail}</small>{/if}
  </button>
{/snippet}

{#if asTable}
  <table class="holdings" aria-label={label}>
    <thead>
      <tr>
        <th scope="col">{t().fields.name}</th>
        {#each columnsOf(performances) as column, index (index)}
          <th scope="col" class="number" title={column}>
            {[column, column, texts.gain, texts.gainPercent][index]}
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.key)}
        {const { outcome } = $derived(row)}
        <tr>
          <th scope="row">
            {@render opener(row)}
            {#each row.notes as note (note)}<small>{note}</small>{/each}
          </th>
          {#if "performance" in outcome}
            {const labels = $derived(columnsOf([outcome.performance]))}
            {#each cells(outcome.performance) as text, index (index)}
              <td class="number" data-label={labels[index]}><Gain {text} /></td>
            {/each}
          {:else}
            <td colspan="4">{problem(outcome)}</td>
          {/if}
        </tr>
      {/each}
    </tbody>
  </table>
{:else}
  <ul class="holdings" aria-label={label}>
    {#each rows as row (row.key)}
      {const { outcome } = $derived(row)}
      <li>
        {@render opener(row)}
        {#if "performance" in outcome}
          <button
            type="button"
            class="number"
            aria-label={amountsName(row)}
            onclick={onswitch}
          >
            <strong>{money(outcome.performance.marketValue)}</strong>
            <Gain text={gainText(outcome.performance, shown)} />
          </button>
        {:else}
          <span class="number">{problem(outcome)}</span>
        {/if}
        {#each row.notes as note (note)}<small>{note}</small>{/each}
      </li>
    {/each}
  </ul>
{/if}
