<script lang="ts">
  import {
    api,
    type Asset,
    ASSET_KINDS,
    CURRENCIES,
    type Listing,
    newId,
  } from "../lib/api";
  import { isAppError } from "../lib/errors";
  import { entities, listingText, reload, t } from "../lib/state.svelte";
  import { startUpdate } from "../lib/update.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    asset: Asset | null;
    /** Result of the search a new asset comes from. */
    found?: (Omit<Asset, "id"> & { listing: Listing }) | null;
    onclose: () => void;
  }

  let { asset, found, onclose }: Props = $props();

  // The dialog is created anew for each asset.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: asset?.id ?? newId(),
    name: (asset ?? found)?.name ?? "",
    symbol: (asset ?? found)?.symbol ?? "",
    kind: (asset ?? found)?.kind ?? "etf",
    currency: (asset ?? found)?.currency ?? "EUR",
  });
  // svelte-ignore state_referenced_locally
  let isNew = asset === null;
  let confirming = $state(false);

  const listing = $derived(found?.listing ?? entities.links[draft.id]);

  async function save(currencyConfirmed: boolean) {
    await api.saveAsset(draft, isNew, currencyConfirmed);
    // If only the refresh fails, saving again must change this entry.
    isNew = false;
    await reload();
    if (found) {
      await api.linkAsset(draft.id, found.listing);
      void startUpdate(draft.id);
    }
    onclose();
  }

  async function submit() {
    try {
      await save(false);
    } catch (error) {
      if (!isAppError(error) || error.code !== "currency_in_use") throw error;
      confirming = true;
    }
  }
</script>

<FormDialog title={asset ? t().assets.edit : t().assets.add} {submit} {onclose}>
  <label>
    {t().fields.name}
    <input bind:value={draft.name} required autocomplete="off" />
  </label>
  <label>
    {t().optional(t().fields.symbol)}
    <input bind:value={draft.symbol} autocomplete="off" />
  </label>
  <Choice
    label={t().fields.kind}
    bind:value={draft.kind}
    options={ASSET_KINDS.map((kind) => ({
      value: kind,
      label: t().assets.kinds[kind],
    }))}
  />
  <Choice
    label={t().fields.currency}
    bind:value={draft.currency}
    options={CURRENCIES.map((code) => ({ value: code, label: code }))}
    disabled={listing !== undefined}
  />
  {#if listing}
    <p class="hint">{t().link.linked(listingText(listing))}</p>
  {/if}
</FormDialog>

{#if confirming && asset}
  <FormDialog
    title={t().assets.currency}
    submitLabel={t().assets.currencyConfirm}
    danger
    submit={() => save(true)}
    onclose={() => (confirming = false)}
  >
    <p>{t().assets.currencyText(asset.currency, draft.currency)}</p>
  </FormDialog>
{/if}
