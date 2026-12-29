<script lang="ts">
  import { api, type Asset } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { isolated } from "../lib/format";
  import { assetName, dateText, entities, t } from "../lib/state.svelte";
  import { startUpdate, update } from "../lib/update.svelte";
  import LinkForm from "./LinkForm.svelte";
  import ValueForm from "./ValueForm.svelte";

  interface Props {
    missing: MissingData[];
    /** Called after one of them was entered. */
    onsaved: () => void;
  }

  let { missing, onsaved }: Props = $props();

  let entering = $state.raw<MissingData | null>(null);
  let linking = $state.raw<Asset | null>(null);

  /** Asset whose price can only be fetched once it has a source. */
  const unlinked = (item: MissingData) =>
    item.kind === "price" && !entities.links[item.asset]
      ? entities.assets.find(({ id }) => id === item.asset)
      : undefined;

  const describe = (item: MissingData, named = (name: string) => name) =>
    item.kind === "price"
      ? t().overview.missingPrice(
          named(assetName(item.asset)),
          dateText(item.date),
        )
      : t().overview.missingRate(dateText(item.date));

  async function save(item: MissingData, date: string, value: string) {
    await (item.kind === "price"
      ? api.setPrice({ asset: item.asset, date, price: value })
      : api.setExchangeRate({ date, usdPerEur: value }));
    onsaved();
  }
</script>

<!-- An update can bring what a form is open for: the form stays, with what was entered. -->
{#if missing.length > 0}
  <div class="missing">
    <p>
      {update.available ? t().overview.missingFetch : t().overview.missing}
    </p>
    <ul>
      {#each missing as item (JSON.stringify(item))}
        <li>
          {describe(item, isolated)}
          {#if update.available}
            {const asset = $derived(unlinked(item))}
            {const label = $derived(asset ? t().link.add : t().update.start)}
            <button
              class="primary"
              aria-label={t().actions.of(label, describe(item))}
              disabled={!asset && update.running}
              onclick={() => {
                if (asset) linking = asset;
                else void startUpdate();
              }}
            >
              {label}
            </button>
          {/if}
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
{/if}

{#if linking}
  <LinkForm asset={linking} onclose={() => (linking = null)} />
{/if}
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
