<script lang="ts">
  import { type Entry, newestFirst } from "../lib/entry";
  import { chosenAccount, entities, isCost, t } from "../lib/state.svelte";
  import type { Income, Transaction } from "../lib/api";
  import OperationRows from "./OperationRows.svelte";
  import Pages from "./Pages.svelte";

  /** What was done with an asset, and what it paid. A press opens the form. */
  interface Props {
    asset: string;
    onopen: (entry: Entry) => void;
    onaddincome: () => void;
  }

  let { asset, onopen, onaddincome }: Props = $props();

  const texts = $derived(t().assetPage);
  const isShown = (entry: Transaction | Income) => {
    const account = chosenAccount();
    return entry.asset === asset && (!account || entry.account === account);
  };
  const trades = $derived(newestFirst(entities.transactions.filter(isShown)));
  const incomes = $derived(newestFirst([], entities.incomes.filter(isShown)));
  const hasCosts = $derived(
    incomes.some(({ income }) => income && isCost(income.kind)),
  );
</script>

{#snippet rows(entries: Entry[], none: string)}
  {#if entries.length === 0}
    <p class="hint">{none}</p>
  {:else}
    <Pages items={entries} size={20}>
      {#snippet children(page: Entry[])}
        <OperationRows entries={page} ofOneAsset {onopen} />
      {/snippet}
    </Pages>
  {/if}
{/snippet}

<section aria-labelledby="trades-title">
  <header><h2 id="trades-title">{t().nav.transactions}</h2></header>
  {@render rows(trades, t().transactions.empty)}
</section>
<section aria-labelledby="incomes-title">
  <header>
    <h2 id="incomes-title">
      {hasCosts ? texts.incomesAndCosts : t().income.title}
    </h2>
    <button disabled={entities.accounts.length === 0} onclick={onaddincome}>
      {texts.addIncome}
    </button>
  </header>
  {@render rows(incomes, texts.noIncome)}
</section>
