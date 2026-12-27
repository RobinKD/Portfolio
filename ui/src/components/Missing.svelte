<script lang="ts">
  import { api } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { assetName, dateText, t } from "../lib/state.svelte";
  import ValueForm from "./ValueForm.svelte";

  interface Props {
    missing: MissingData[];
    /** Called after one of them was entered. */
    onsaved: () => void;
  }

  let { missing, onsaved }: Props = $props();

  let entering = $state.raw<MissingData | null>(null);

  const describe = (item: MissingData) =>
    item.kind === "price"
      ? t().overview.missingPrice(assetName(item.asset), dateText(item.date))
      : t().overview.missingRate(dateText(item.date));

  async function save(item: MissingData, date: string, value: string) {
    await (item.kind === "price"
      ? api.setPrice({ asset: item.asset, date, price: value })
      : api.setExchangeRate({ date, usdPerEur: value }));
    onsaved();
  }
</script>

<div class="missing">
  <p>{t().overview.missing}</p>
  <ul>
    {#each missing as item (JSON.stringify(item))}
      <li>
        {describe(item)}
        <button
          aria-label={t().actions.of(t().overview.enter, describe(item))}
          onclick={() => (entering = item)}
        >
          {t().overview.enter}
        </button>
      </li>
    {/each}
  </ul>
</div>

{#if entering}
  {const item: MissingData = $derived(entering)}
  <ValueForm
    title={describe(item)}
    field={item.kind === "price" ? "price" : "rate"}
    asset={item.kind === "price" ? item.asset : null}
    date={item.date}
    save={(date: string, value: string) => save(item, date, value)}
    onclose={() => (entering = null)}
  />
{/if}
