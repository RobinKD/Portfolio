<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";

  import type { Asset, Watched } from "../lib/api";
  import { formatPrice } from "../lib/exact";
  import { formatPercent } from "../lib/format";
  import { focusSection } from "../lib/navigation.svelte";
  import { uncheckedText } from "../lib/rules";
  import { language } from "../lib/settings.svelte";
  import { chosenAccount, dateText, entities, t } from "../lib/state.svelte";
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
  /** Where the style sheet makes cards of the rows of a table: they would take half of a phone. */
  const isNarrow = new MediaQuery("(width < 79rem), (height < 30rem)");

  const changeText = ({ dayChange }: Row) =>
    "percent" in dayChange ? formatPercent(dayChange.percent, language()) : "–";
</script>

<section>
  <header><h2 tabindex="-1" bind:this={title}>{texts.title}</h2></header>
  {#if chosenAccount()}<p class="hint spaced">{texts.allAccounts}</p>{/if}
  <Pages items={rows}>
    {#snippet children(shown: Row[])}
      {#if isNarrow.current}
        {@render short(shown)}
      {:else}
        {@render table(shown)}
      {/if}
    {/snippet}
  </Pages>
</section>

{#snippet table(shown: Row[])}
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
      {#each shown as row (row.asset.id)}
        {const { asset, price, dayChange } = $derived(row)}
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
            <Gain text={changeText(row)} />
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
                if (entities.watched.length > 0)
                  title.focus({ preventScroll: true });
                else focusSection();
              }}
            />
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

<!-- The whole row opens the asset, whose page has the button to stop following it. -->
{#snippet short(shown: Row[])}
  <ul class="results watched" aria-label={texts.title}>
    {#each shown as row (row.asset.id)}
      {const { asset, price, dayChange } = $derived(row)}
      <li>
        <button
          onclick={() => {
            onopen(asset);
          }}
        >
          <span>
            <strong>{asset.name}</strong>
            {#if price}<small>{dateText(price.date)}</small>{/if}
          </span>
          <span class="number">
            <span>
              <span class="unseen">{texts.price}</span>
              {price
                ? formatPrice(price.price, asset.currency, language())
                : "–"}
            </span>
            <span>
              <span class="unseen">{texts.dayChange}</span>
              <Gain text={changeText(row)} />
            </span>
          </span>
          {#if "unchecked" in dayChange}
            <small>
              {texts.noChange(uncheckedText(dayChange.unchecked))}
            </small>
          {/if}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}
