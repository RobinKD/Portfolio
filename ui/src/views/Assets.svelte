<script lang="ts">
  import Gain from "../components/Gain.svelte";
  import NewAsset from "../components/NewAsset.svelte";
  import Pages from "../components/Pages.svelte";
  import RowLabels from "../components/RowLabels.svelte";
  import type { Asset } from "../lib/api";
  import { formatPrice } from "../lib/exact";
  import { formatPercent } from "../lib/format";
  import { openAsset } from "../lib/navigation.svelte";
  import { language } from "../lib/settings.svelte";
  import { dateText, entities, t } from "../lib/state.svelte";
  import { folded } from "../lib/tags";

  /** From this many on, a list is searched rather than read. */
  const SEARCHED = 10;

  let adding = $state(false);
  let search = $state("");
  const isLong = $derived(entities.assets.length > SEARCHED);
  const watched = $derived(
    new Map(entities.watched.map((row) => [row.asset, row])),
  );
  const found = $derived.by(() => {
    if (!isLong) return entities.assets;
    const words = folded(search).split(/\s+/);
    return entities.assets.filter(({ name, symbol }) => {
      const text = folded(`${name} ${symbol ?? ""}`);
      return words.every((word) => text.includes(word));
    });
  });

  const detail = ({ symbol, kind, currency }: Asset) =>
    [symbol, t().assets.kinds[kind], currency].filter(Boolean).join(", ");
</script>

<header>
  <h1>{t().nav.assets}</h1>
  <button class="primary" onclick={() => (adding = true)}>
    {t().assets.add}
  </button>
</header>

{#if entities.assets.length === 0}
  <p class="empty">{t().assets.empty}</p>
{:else}
  {#if isLong}
    <div class="filters">
      <label>
        {t().assets.search}
        <input type="search" bind:value={search} autocomplete="off" />
      </label>
    </div>
  {/if}
  <p class={found.length === 0 ? "empty" : "unseen"} role="status">
    {#if found.length === 0}
      {t().search.nothing}
    {:else if isLong && search}
      {t().assets.found(found.length)}
    {/if}
  </p>
  <Pages items={found} question={search}>
    {#snippet children(shown: Asset[])}
      <ul class="results watched" aria-label={t().assets.all}>
        {#each shown as asset (asset.id)}
          {const row = $derived(watched.get(asset.id))}
          <li>
            <button onclick={() => openAsset(asset.id)}>
              <span>
                <strong><bdi>{asset.name}</bdi></strong>
                {#if row}<span class="badge">{t().assets.watched}</span>{/if}
                <small>{detail(asset)}</small>
                <RowLabels kind="asset" id={asset.id} />
              </span>
              {#if row?.price}
                {const { date, price } = $derived(row.price)}
                {const { dayChange } = $derived(row)}
                <span class="number">
                  <span>
                    <span class="unseen">{t().watched.price}</span>
                    {formatPrice(price, asset.currency, language())}
                  </span>
                  {#if "percent" in dayChange}
                    <span>
                      <span class="unseen">{t().watched.dayChange}</span>
                      <Gain
                        text={formatPercent(dayChange.percent, language())}
                      />
                    </span>
                  {/if}
                  <small>{dateText(date)}</small>
                </span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {/snippet}
  </Pages>
{/if}

{#if adding}
  <NewAsset onclose={() => (adding = false)} />
{/if}
