<script lang="ts">
  import DatedList from "../components/DatedList.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import LinkForm from "../components/LinkForm.svelte";
  import PriceEvolution from "../components/PriceEvolution.svelte";
  import SplitForm from "../components/SplitForm.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import { api, type Asset, type Price, type Split } from "../lib/api";
  import { formatPrice } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    entities,
    errorText,
    listingText,
    originText,
    t,
  } from "../lib/state.svelte";
  import { afterUpdates, update } from "../lib/update.svelte";

  interface Props {
    asset: Asset;
    onback: () => void;
  }

  let { asset, onback }: Props = $props();

  let prices = $state.raw<Price[]>([]);
  let splits = $state.raw<Split[]>([]);
  let editingPrice = $state.raw<{ price: Price | null } | null>(null);
  let editingSplit = $state.raw<{ split: Split | null } | null>(null);
  let dialog = $state<"link" | "unlink" | null>(null);
  let loading = $state(load());
  const listing = $derived(entities.links[asset.id]);

  $effect(() => {
    // An update brought new prices. A failure is shown when the asset is opened again.
    if (afterUpdates() > 0) load().catch(() => undefined);
  });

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

{#if update.available}
  <div class="update">
    <p class="hint">
      {listing ? t().link.linked(listingText(listing)) : t().link.none}
    </p>
    <button onclick={() => (dialog = "link")}>{t().link.add}</button>
    {#if listing}
      <button onclick={() => (dialog = "unlink")}>{t().link.remove}</button>
    {/if}
  </div>
{/if}

{#await loading then}
  {#if prices.length > 0}
    <PriceEvolution {asset} version={prices} />
  {/if}
  <DatedList
    title={t().market.prices}
    addLabel={t().market.addPrice}
    empty={t().market.noPrice}
    items={prices}
    text={(price: Price) =>
      originText(
        formatPrice(price.price, asset.currency, language()),
        price.fetched,
      )}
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

{#if dialog === "link"}
  <LinkForm {asset} onclose={() => (dialog = null)} />
{:else if dialog === "unlink"}
  <DeleteDialog
    title={t().actions.of(t().link.remove, asset.name)}
    label={t().link.remove}
    text={t().link.removeText}
    remove={() => api.unlinkAsset(asset.id)}
    onclose={() => (dialog = null)}
  />
{/if}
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
