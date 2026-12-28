<script lang="ts">
  import type { Currency, NetWorth } from "../lib/api";
  import { formatMoney, isSome } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    title: string;
    worth: NetWorth;
    currency: Currency;
    /** The last day of the period, as text. */
    day: string;
    /** What to know about its parts. */
    notes: string[];
    /** The balances of a single account, told even if its net worth is not known. */
    cash: string[];
    /** Whether there are property or debts that it leaves out. */
    withoutItems: boolean;
  }

  let { title, worth, currency, day, notes, cash, withoutItems }: Props =
    $props();

  const texts = $derived(t().worth);
  const figures = $derived(
    "worth" in worth
      ? [
          { label: texts.total, value: worth.worth.total },
          { label: texts.holdings, value: worth.worth.holdings },
          { label: texts.cash, value: worth.worth.cash },
          ...[
            { label: texts.property, value: worth.worth.manualAssets },
            { label: texts.debts, value: worth.worth.debts },
            { label: texts.shortSales, value: worth.worth.shortSales },
          ].filter(({ value }) => isSome(value)),
        ]
      : [],
  );
</script>

<section>
  <header><h2>{title}</h2></header>
  {#each cash as note (note)}<p class="hint">{note}</p>{/each}
  {#if withoutItems}<p class="hint">{texts.withoutItems}</p>{/if}
  {#if "error" in worth}
    <p class={worth.error.code === "missing_data" ? "hint" : "error"}>
      {worth.error.code === "missing_data"
        ? t().overview.incomplete
        : errorText(worth.error)}
    </p>
  {:else}
    {#each notes as note (note)}<p class="hint">{note}</p>{/each}
    <dl class="figures">
      {#each figures as { label, value } (label)}
        <div>
          <dt>{label}</dt>
          <dd>{formatMoney(value, currency, language())}</dd>
        </div>
      {/each}
    </dl>
    <p class="hint">{texts.hint(day)}</p>
    {#if isSome(worth.worth.shortSales)}
      <p class="hint">{texts.shortHint}</p>
    {/if}
    {#if worth.worth.estimated}
      <p class="hint">{t().cash.estimated}</p>
    {/if}
  {/if}
</section>
