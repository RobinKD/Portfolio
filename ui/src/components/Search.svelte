<script lang="ts">
  import {
    api,
    CURRENCIES,
    type Currency,
    type Found,
    type Listing,
  } from "../lib/api";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    /** Only currency that can be chosen, for an asset that exists. */
    currency?: Currency;
    onchoose: (found: Found, currency: Currency) => void;
  }

  let { currency, onchoose }: Props = $props();

  const SOURCES = ["yahoo", "coingecko"] as const;
  /** Without a key, CoinGecko only answers a few requests per minute. */
  const DELAY_MS = 600;
  const MIN_LENGTH = 2;

  let text = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let answers = $state.raw<ReturnType<typeof ask>[]>([]);
  const texts = $derived(t().search);

  const ask = (source: Listing["source"], query: string) => ({
    source,
    found: api.search(source, query),
  });

  function search() {
    const query = text.trim();
    if (query.length < MIN_LENGTH) return;
    answers = SOURCES.map((source) => ask(source, query));
  }

  function oninput() {
    clearTimeout(timer);
    answers = [];
    timer = setTimeout(search, DELAY_MS);
  }

  $effect(() => () => {
    clearTimeout(timer);
  });

  /** Why a result cannot be chosen, or its currency. */
  function check(found: Found): { reason: string } | { currency: Currency } {
    const known = CURRENCIES.find((code) => code === found.currency);
    if (!known) return { reason: texts.unsupported(found.currency) };
    return currency && known !== currency
      ? { reason: texts.otherCurrency(currency) }
      : { currency: known };
  }

  function describe({ ticker, exchange, kind, currency }: Found): string {
    const parts = [ticker, exchange, t().assets.kinds[kind], currency];
    return parts.filter(Boolean).join(" · ");
  }
</script>

<label>
  {texts.label}
  <input
    type="search"
    bind:value={text}
    {oninput}
    onkeydown={(event) => {
      // Would send the form, which holds what is chosen here.
      if (event.key === "Enter") event.preventDefault();
    }}
    autocomplete="off"
  />
</label>
<p class="hint">{texts.hint}</p>
{#each answers as { source, found } (source)}
  <div role="group" aria-label={texts.sources[source]}>
    <h3>{texts.sources[source]}</h3>
    {#await found}
      <p class="hint">{t().loading}</p>
    {:then results}
      <ul class="results">
        {#each results as item (`${item.listing.symbol} ${item.currency ?? ""}`)}
          {const state = $derived(check(item))}
          <li>
            <button
              type="button"
              disabled={"reason" in state}
              onclick={() => {
                if ("currency" in state) onchoose(item, state.currency);
              }}
            >
              {item.name}
              <small>{describe(item)}</small>
              {#if "reason" in state}<small>{state.reason}</small>{/if}
            </button>
          </li>
        {:else}
          <li class="hint">{texts.nothing}</li>
        {/each}
      </ul>
    {:catch error}
      <p class="error" role="alert">{errorText(error)}</p>
    {/await}
  </div>
{/each}
