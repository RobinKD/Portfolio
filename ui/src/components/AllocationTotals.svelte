<script lang="ts">
  import { type Allocation, type Base, FIRST_GROUPS } from "../lib/allocation";
  import * as exact from "../lib/exact";
  import { formatGain, formatMoney, isSome } from "../lib/format";
  import { language, settings } from "../lib/settings.svelte";
  import { accountName, assetName, t } from "../lib/state.svelte";

  /** The total that is shared out, and what leads from it to the total of the overview. */
  interface Props {
    allocation: Allocation;
    base: Base;
  }

  let { allocation, base }: Props = $props();

  const texts = $derived(t().allocation);
  const money = (value: string) =>
    formatMoney(value, settings.currency, language());
  let isWhole = $state(false);
  const shorts = $derived(
    isWhole ? allocation.shorts : allocation.shorts.slice(0, FIRST_GROUPS),
  );
  /** Less than a cent, left by the calculation, is nothing to explain. */
  const others = $derived(
    [
      { name: t().worth.debts, value: allocation.debts },
      { name: texts.overdrawn, value: allocation.negativeCash },
      { name: t().worth.shortExchange, value: allocation.shortExchange },
    ].filter(({ value }) =>
      isSome(exact.formatMoney(value, settings.currency, language())),
    ),
  );
  const hasApart = $derived(shorts.length > 0 || others.length > 0);
</script>

<h3>{hasApart ? texts.apart : t().worth.total}</h3>
{#if hasApart}<p class="hint">{texts.apartHint}</p>{/if}
<dl class="summary">
  {#if hasApart}
    <div>
      <dt>{texts.counted}</dt>
      <dd>{money(allocation.total)}</dd>
    </div>
  {/if}
  {#each shorts as { account, asset, gain, buyBackCost } (`${account} ${asset}`)}
    <div>
      <dt>
        {texts.shortOf(assetName(asset), accountName(account))}
        <small>{texts.buyBack(money(buyBackCost))}</small>
      </dt>
      <dd>{formatGain(gain, settings.currency, language())}</dd>
    </div>
  {/each}
  {#each others as { name, value } (name)}
    <div>
      <dt>{name}</dt>
      <dd>{money(value)}</dd>
    </div>
  {/each}
  <div class="overall">
    <dt>
      {base === "holdings" ? t().overview.marketValue : t().worth.title}
    </dt>
    <dd>{money(allocation.overall)}</dd>
  </div>
</dl>
{#if allocation.shorts.length > FIRST_GROUPS}
  <button onclick={() => (isWhole = !isWhole)}>
    {isWhole ? texts.showLess : texts.showAll(allocation.shorts.length)}
  </button>
{/if}
