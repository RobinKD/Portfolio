<script lang="ts">
  import { type ComponentProps, tick } from "svelte";

  import AssetForm from "../components/AssetForm.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import FormDialog from "../components/FormDialog.svelte";
  import RowActions from "../components/RowActions.svelte";
  import RowLabels from "../components/RowLabels.svelte";
  import Search from "../components/Search.svelte";
  import WatchButton from "../components/WatchButton.svelte";
  import WatchList from "../components/WatchList.svelte";
  import {
    api,
    type Asset,
    type Currency,
    type Found,
    newId,
  } from "../lib/api";
  import Market from "./Market.svelte";
  import { entities, isWatched, reload, t } from "../lib/state.svelte";
  import { startUpdate, update } from "../lib/update.svelte";

  /** A new asset starts with a search. Its form follows, with what was found or empty. */
  let searching = $state(false);
  let editing = $state.raw<Omit<
    ComponentProps<typeof AssetForm>,
    "onclose"
  > | null>(null);
  let opened = $state.raw<Asset | null>(null);
  let deleting = $state.raw<Asset | null>(null);
  /** The button of each asset that opens it. */
  const openers = $state<Record<string, HTMLButtonElement | null>>({});
  /** Where the list was when an asset was opened. */
  let position = 0;

  async function open(asset: Asset) {
    position = scrollY;
    opened = asset;
    await tick();
    scrollTo(0, 0);
  }

  async function close() {
    opened = null;
    await tick();
    scrollTo(0, position);
  }

  async function watch(found: Found, currency: Currency) {
    const { ticker: symbol, name, kind, listing } = found;
    const asset = { id: newId(), symbol, name, kind, currency };
    const followed = await api.watchListing(asset, listing);
    await reload();
    searching = false;
    void startUpdate(followed);
  }
</script>

{#if opened}
  <Market asset={opened} onback={close} />
{:else}
  <header>
    <h1>{t().nav.assets}</h1>
    <button
      class="primary"
      onclick={() => {
        // The demo cannot search.
        if (update.available) searching = true;
        else editing = { asset: null };
      }}
    >
      {t().actions.add}
    </button>
  </header>

  <WatchList onopen={open} />

  {#if entities.assets.length === 0}
    <p class="empty">{t().assets.empty}</p>
  {:else}
    <section>
      <header><h2>{t().assets.all}</h2></header>
      <table>
        <thead>
          <tr>
            <th scope="col">{t().fields.name}</th>
            <th scope="col">{t().fields.symbol}</th>
            <th scope="col">{t().fields.kind}</th>
            <th scope="col">{t().fields.currency}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each entities.assets as asset (asset.id)}
            <tr>
              <th scope="row">
                {asset.name}
                <RowLabels kind="asset" id={asset.id} />
              </th>
              <td data-label={t().fields.symbol}>{asset.symbol ?? "–"}</td>
              <td data-label={t().fields.kind} class="kind">
                {t().assets.kinds[asset.kind]}
              </td>
              <td data-label={t().fields.currency}>{asset.currency}</td>
              <td class="row-actions">
                <button
                  bind:this={openers[asset.id]}
                  aria-label={t().actions.of(t().market.open, asset.name)}
                  onclick={() => open(asset)}
                >
                  {t().market.open}
                </button>
                <!-- Those that are followed have theirs above. -->
                {#if !isWatched(asset.id)}
                  <WatchButton
                    {asset}
                    onchanged={() => openers[asset.id]?.focus()}
                  />
                {/if}
                <RowActions
                  name={asset.name}
                  onedit={() => (editing = { asset })}
                  ondelete={() => (deleting = asset)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
{/if}

{#if searching}
  <FormDialog
    title={t().assets.add}
    submitLabel={t().search.byHand}
    submit={() => {
      searching = false;
      editing = { asset: null };
    }}
    onclose={() => (searching = false)}
  >
    <Search
      onwatch={watch}
      onchoose={(
        { ticker: symbol, name, kind, listing }: Found,
        currency: Currency,
      ) => {
        searching = false;
        const found = { symbol, name, kind, listing, currency };
        editing = { asset: null, found };
      }}
    />
  </FormDialog>
{/if}
{#if editing}
  <AssetForm {...editing} onclose={() => (editing = null)} />
{/if}
{#if deleting}
  {const asset = $derived(deleting)}
  <DeleteDialog
    title={t().assets.delete}
    text={t().assets.deleteText(asset.name)}
    remove={() => api.deleteAsset(asset.id)}
    onclose={() => (deleting = null)}
  />
{/if}
