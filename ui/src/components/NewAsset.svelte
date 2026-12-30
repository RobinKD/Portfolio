<script lang="ts">
  import { api, type Currency, type Found, newId } from "../lib/api";
  import { reload, t } from "../lib/state.svelte";
  import { startUpdate, update } from "../lib/update.svelte";
  import AssetForm from "./AssetForm.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Search from "./Search.svelte";

  /** A new asset starts with a search. Its form follows, with what was found or empty. */
  let { onclose }: { onclose: () => void } = $props();

  // The demo cannot search.
  let searching = $state(update.available);
  let chosen = $state.raw<{ found: Found; currency: Currency } | null>(null);
  const found = $derived.by(() => {
    if (!chosen) return null;
    const { ticker: symbol, name, kind, listing } = chosen.found;
    return { symbol, name, kind, listing, currency: chosen.currency };
  });

  async function watch(
    { ticker: symbol, name, kind, listing }: Found,
    currency: Currency,
  ) {
    const asset = { id: newId(), symbol, name, kind, currency };
    const followed = await api.watchListing(asset, listing);
    await reload();
    onclose();
    void startUpdate(followed);
  }
</script>

{#if searching}
  <FormDialog
    title={t().assets.add}
    submitLabel={t().search.byHand}
    submit={() => {
      searching = false;
    }}
    {onclose}
  >
    <Search
      onwatch={watch}
      onchoose={(found: Found, currency: Currency) => {
        chosen = { found, currency };
        searching = false;
      }}
    />
  </FormDialog>
{:else}
  <AssetForm asset={null} {found} {onclose} />
{/if}
