<script lang="ts">
  import DatedList from "../components/DatedList.svelte";
  import SplitForm from "../components/SplitForm.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import { api, type Asset, type Price, type Split } from "../lib/api";
  import { formatPrice } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    asset: Asset;
    onback: () => void;
  }

  let { asset, onback }: Props = $props();

  let prices = $state.raw<Price[]>([]);
  let splits = $state.raw<Split[]>([]);
  let editingPrice = $state.raw<{ price: Price | null } | null>(null);
  let editingSplit = $state.raw<{ split: Split | null } | null>(null);
  let loading = $state(load());

  async function load() {
    [prices, splits] = await Promise.all([
      api.prices(asset.id),
      api.splits(asset.id),
    ]);
  }
</script>

<header>
  <h1>{asset.name}</h1>
  <button onclick={onback}>{t().actions.back}</button>
</header>

{#await loading then}
  <DatedList
    title={t().market.prices}
    addLabel={t().market.addPrice}
    empty={t().market.noPrice}
    items={prices}
    text={(price: Price) =>
      formatPrice(price.price, asset.currency, language())}
    onadd={() => (editingPrice = { price: null })}
    onedit={(price: Price) => (editingPrice = { price })}
    remove={async ({ date }: Price) => {
      await api.deletePrice(asset.id, date);
      await load();
    }}
  />
  <DatedList
    title={t().market.splits}
    addLabel={t().market.addSplit}
    empty={t().market.noSplit}
    items={splits}
    text={(split: Split) =>
      t().market.ratio(split.numerator, split.denominator)}
    onadd={() => (editingSplit = { split: null })}
    onedit={(split: Split) => (editingSplit = { split })}
    remove={async ({ date }: Split) => {
      await api.deleteSplit(asset.id, date);
      await load();
    }}
  />
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
  <button onclick={() => (loading = load())}>{t().actions.retry}</button>
{/await}

{#if editingPrice}
  {const price: Price | null = $derived(editingPrice.price)}
  <ValueForm
    title={price ? t().market.editPrice : t().market.addPrice}
    field="price"
    asset={asset.id}
    {...price && { date: price.date, value: price.price }}
    save={async (date: string, value: string) => {
      await api.setPrice({ asset: asset.id, date, price: value });
      await load();
    }}
    onclose={() => (editingPrice = null)}
  />
{/if}
{#if editingSplit}
  <SplitForm
    asset={asset.id}
    split={editingSplit.split}
    onsaved={load}
    onclose={() => (editingSplit = null)}
  />
{/if}
