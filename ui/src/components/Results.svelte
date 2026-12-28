<script lang="ts">
  import type { Currency, Outcome } from "../lib/api";
  import {
    formatGain,
    formatMoney,
    formatPercent,
    isSome,
  } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { netGainName, returnName, sinceNames } from "../lib/notes";
  import { errorText, t } from "../lib/state.svelte";
  import Gain from "./Gain.svelte";

  interface Row {
    key: string;
    name: string;
    /** Next to the name. */
    badge?: string | undefined;
    detail?: string;
    /** What to know about the result, such as an old price. */
    notes?: string[];
    outcome: Outcome;
    onopen?: () => void;
  }

  interface Props {
    label: string;
    rows: Row[];
    currency: Currency;
  }

  let { label, rows, currency }: Props = $props();

  const texts = $derived(t().overview);
  const openable = $derived(rows.some((row) => row.onopen));
  const money = (value: string) => formatMoney(value, currency, language());
  const gain = (value: string) => formatGain(value, currency, language());
  const percent = (value: string | null) =>
    value === null ? "–" : formatPercent(value, language());

  /** Without any, the column would only take space. */
  const withIncome = $derived(
    rows.some(
      ({ outcome }) =>
        "performance" in outcome && isSome(outcome.performance.income),
    ),
  );

  const resultsOf = (some: Row[]) =>
    some.flatMap(({ outcome }) =>
      "performance" in outcome ? [outcome.performance] : [],
    );

  /** Columns after the name of these rows, in the order of the header. */
  const columnsOf = (some: Row[]) => [
    texts.marketValue,
    texts.investedCapital,
    sinceNames(resultsOf(some)).gain,
    sinceNames(resultsOf(some)).percent,
    netGainName(),
    returnName(),
    texts.realisedGain,
    texts.fees,
    ...(withIncome ? [texts.income] : []),
  ];
  const columns = $derived(columnsOf(rows));

  function cells(outcome: Outcome): string[] | null {
    if ("error" in outcome) return null;
    const p = outcome.performance;
    return [
      money(p.marketValue),
      // A short sale invests nothing: what it was sold for is under the name.
      isSome(p.short.sold) && !isSome(p.investedCapital)
        ? "–"
        : money(p.investedCapital),
      gain(p.unrealisedGain),
      percent(p.unrealisedPercent),
      gain(p.netGain),
      percent(p.returnPercent),
      gain(p.realisedGain),
      money(p.fees),
      ...(withIncome ? [money(p.income)] : []),
    ];
  }

  function problem(outcome: Outcome): string {
    if (!("error" in outcome)) return "";
    return outcome.error.code === "missing_data"
      ? texts.incomplete
      : errorText(outcome.error);
  }
</script>

<table class="wide" aria-label={label}>
  <thead>
    <tr>
      <th scope="col">{t().fields.name}</th>
      {#each columns as column (column)}
        <th scope="col" class="number">{column}</th>
      {/each}
      {#if openable}<td></td>{/if}
    </tr>
  </thead>
  <tbody>
    {#each rows as row (row.key)}
      {const values = $derived(cells(row.outcome))}
      {const labels = $derived(columnsOf([row]))}
      <tr>
        <th scope="row">
          {row.name}
          {#if row.badge}<span class="badge">{row.badge}</span>{/if}
          {#if row.detail}<small>{row.detail}</small>{/if}
          {#each row.notes ?? [] as note (note)}<small>{note}</small>{/each}
        </th>
        {#if values}
          {#each values as text, index (index)}
            <td class="number" data-label={labels[index]}><Gain {text} /></td>
          {/each}
        {:else}
          <td colspan={columns.length}>{problem(row.outcome)}</td>
        {/if}
        {#if openable}
          <td class="row-actions">
            <button
              aria-label={t().actions.of(
                t().actions.details,
                [row.name, row.badge, row.detail].filter(Boolean).join(", "),
              )}
              onclick={row.onopen}
            >
              {t().actions.details}
            </button>
          </td>
        {/if}
      </tr>
    {/each}
  </tbody>
</table>
