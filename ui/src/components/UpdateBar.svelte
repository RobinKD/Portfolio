<script lang="ts">
  import type { Asset } from "../lib/api";
  import { settings } from "../lib/settings.svelte";
  import {
    assetName,
    entities,
    errorText,
    t,
    timeText,
  } from "../lib/state.svelte";
  import {
    keepListing,
    startUpdate,
    update,
    withoutHistory,
  } from "../lib/update.svelte";
  import LinkForm from "./LinkForm.svelte";

  const texts = $derived(t().update);

  /** Names of what failed, by reason: without a network, the reason is the same for all. */
  const problems = $derived.by(() => {
    const names: Record<string, string[]> = {};
    for (const { asset, error } of update.failures) {
      const name = asset ? assetName(asset) : t().nav.rates;
      (names[errorText(error)] ??= []).push(name);
    }
    return Object.entries(names);
  });
  /** Those that still have such a listing, unless the user keeps it. */
  const withoutPast = $derived(
    update.onlyCurrent.flatMap((id) => {
      const asset = entities.assets.find((asset) => asset.id === id);
      const symbol = entities.links[id]?.symbol ?? "";
      return asset &&
        withoutHistory(id) !== null &&
        !settings.keptListings.includes(symbol)
        ? [{ asset, symbol }]
        : [];
    }),
  );
  let linking = $state.raw<Asset | null>(null);
</script>

{#if update.available}
  <div class="update">
    <p class="hint" role="status">
      {#if update.running}
        {texts.running(update.done, update.total)}
      {:else if update.revision > 0 && update.nothing && problems.length === 0}
        {texts.nothing}
      {:else if settings.updated}
        {(settings.incomplete ? texts.incomplete : texts.last)(
          timeText(settings.updated),
        )}
      {/if}
      {#if !update.running && update.pricesChecked > settings.updated}
        <br />{texts.checked(timeText(update.pricesChecked))}
      {/if}
    </p>
    <button disabled={update.running} onclick={() => startUpdate()}>
      {texts.start}
    </button>
  </div>
  {#each problems as [reason, names] (reason)}
    <p class="error" role="alert">{names.join(", ")}<br />{reason}</p>
  {/each}
  {#each withoutPast as { asset, symbol } (asset.id)}
    <div class="update">
      <p class="hint" role="status">
        {asset.name}<br />{t().link.onlyCurrent}
      </p>
      <button
        aria-label={t().actions.of(t().link.another, asset.name)}
        onclick={() => (linking = asset)}
      >
        {t().link.another}
      </button>
      <button
        aria-label={t().actions.of(t().link.keep, asset.name)}
        onclick={() => {
          keepListing(symbol);
        }}
      >
        {t().link.keep}
      </button>
    </div>
  {/each}
{/if}

{#if linking}
  <LinkForm
    asset={linking}
    query={withoutHistory(linking.id) ?? ""}
    onclose={() => (linking = null)}
  />
{/if}
