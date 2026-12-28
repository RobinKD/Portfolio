<script lang="ts">
  import type { Asset, Watched } from "../lib/api";
  import { formatPercent, formatPrice } from "../lib/format";
  import { uncheckedText } from "../lib/rules";
  import { language } from "../lib/settings.svelte";
  import { dateText, entities, t } from "../lib/state.svelte";
  import Gain from "./Gain.svelte";
  import Pages from "./Pages.svelte";
  import WatchButton from "./WatchButton.svelte";

  /** The assets the user follows. They count in no figure, and belong to no account. */
  interface Props {
    onopen: (asset: Asset) => void;
  }

  let { onopen }: Props = $props();

  interface Row extends Omit<Watched, "asset"> {
    asset: Asset;
  }

  const texts = $derived(t().watched);
  /** By name, like the other assets. */
  const rows = $derived.by(() => {
    const known = new Map(entities.watched.map((row) => [row.asset, row]));
    return entities.assets.flatMap((asset): Row[] => {
      const row = known.get(asset.id);
      return row ? [{ ...row, asset }] : [];
    });
  });
  let title: HTMLElement;
</script>

<section>
  <header><h2 tabindex="-1" bind:this={title}>{texts.title}</h2></header>
  {#if rows.length === 0}
    <p class="hint">{texts.empty}</p>
  {:else}
    <Pages items={rows}>
      {#snippet children(shown: Row[])}
        <table aria-label={texts.title}>
          <thead>
            <tr>
              <th scope="col">{t().fields.name}</th>
              <th scope="col" class="number">{texts.price}</th>
              <th scope="col" class="number">{texts.dayChange}</th>
              <td></td>
            </tr>
          </thead>
          <tbody>
            {#each shown as { asset, price, dayChange } (asset.id)}
              <tr>
                <th scope="row">
                  {asset.name}
                  {#if "unchecked" in dayChange}
                    <small>
                      {texts.noChange(uncheckedText(dayChange.unchecked))}
                    </small>
                  {/if}
                </th>
                <td data-label={texts.price} class="number">
                  {#if price}
                    {formatPrice(price.price, asset.currency, language())}
                    <small>{dateText(price.date)}</small>
                  {:else}
                    –
                  {/if}
                </td>
                <td data-label={texts.dayChange} class="number">
                  <Gain
                    text={"percent" in dayChange
                      ? formatPercent(dayChange.percent, language())
                      : "–"}
                  />
                </td>
                <td class="row-actions">
                  <button
                    aria-label={t().actions.of(t().actions.details, asset.name)}
                    onclick={() => {
                      onopen(asset);
                    }}
                  >
                    {t().actions.details}
                  </button>
                  <!-- The button goes with its row. -->
                  <WatchButton
                    {asset}
                    onchanged={() => {
                      title.focus({ preventScroll: true });
                    }}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </Pages>
  {/if}
</section>
