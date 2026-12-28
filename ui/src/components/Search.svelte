<script lang="ts">
  import { untrack } from "svelte";

  import {
    api,
    CURRENCIES,
    type Currency,
    type Found,
    type Listing,
  } from "../lib/api";
  import { entities, errorText, isWatched, t } from "../lib/state.svelte";
  import { keepListing } from "../lib/update.svelte";

  interface Props {
    /** Only currency that can be chosen, for an asset that exists. */
    currency?: Currency;
    /** Name of a listing to replace: asked at once, and only to the source that has several. */
    query?: string;
    onchoose: (found: Found, currency: Currency) => void;
    /** Follows a result at once. Without it, nothing offers to. */
    onwatch?: (found: Found, currency: Currency) => Promise<void>;
  }

  let { currency, query: initial = "", onchoose, onwatch }: Props = $props();

  const SOURCES = ["yahoo", "coingecko"] as const;
  /** Without a key, CoinGecko only answers a few requests per minute. */
  const DELAY_MS = 600;
  const MIN_LENGTH = 2;

  let text = $state(untrack(() => initial));
  let timer: ReturnType<typeof setTimeout> | undefined;
  let answers = $state.raw<ReturnType<typeof ask>[]>(
    untrack(() => (initial === "" ? [] : [ask("yahoo", initial)])),
  );
  /** Chosen, but it has no history: the user decides. */
  let doubtful = $state.raw<{ item: Found; choose: () => void } | null>(null);
  let watching = $state(false);
  /** A result that could not be followed, and why. */
  let failure = $state.raw<{ item: Found; error: unknown } | null>(null);
  const texts = $derived(t().search);

  function ask(source: Listing["source"], query: string) {
    return { source, found: api.search(source, query) };
  }

  function search() {
    const query = text.trim();
    if (query.length < MIN_LENGTH) return;
    answers = SOURCES.map((source) => ask(source, query));
  }

  function oninput() {
    clearTimeout(timer);
    answers = [];
    doubtful = null;
    failure = null;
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

  function choose(item: Found, action: () => void) {
    if (item.onlyCurrent) doubtful = { item, choose: action };
    else action();
  }

  async function watch(item: Found, code: Currency) {
    if (watching) return;
    watching = true;
    failure = null;
    try {
      await onwatch?.(item, code);
    } catch (error) {
      failure = { item, error };
    }
    watching = false;
  }

  const isFollowed = ({ listing }: Found, code: Currency) =>
    entities.assets.some(({ id, currency }) => {
      const link = entities.links[id];
      const isSame =
        link?.source === listing.source && link.symbol === listing.symbol;
      return isSame && currency === code && isWatched(id);
    });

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
                if (!("currency" in state)) return;
                const { currency } = state;
                choose(item, () => {
                  onchoose(item, currency);
                });
              }}
            >
              {item.name}
              <small>{describe(item)}</small>
              {#if "reason" in state}<small>{state.reason}</small>
              {:else if item.onlyCurrent}<small>{texts.onlyCurrent}</small>{/if}
            </button>
            {#if onwatch && "currency" in state}
              {const { currency } = $derived(state)}
              {const label = $derived(
                isFollowed(item, currency)
                  ? t().watched.already
                  : t().watched.watch,
              )}
              <button
                type="button"
                class="watch"
                aria-label={t().actions.of(
                  label,
                  `${item.name}, ${describe(item)}`,
                )}
                disabled={isFollowed(item, currency)}
                onclick={() => {
                  choose(item, () => void watch(item, currency));
                }}
              >
                {label}
              </button>
            {/if}
            {#if failure?.item === item}
              <p class="error" role="alert">{errorText(failure.error)}</p>
            {/if}
            {#if doubtful?.item === item}
              {const { choose } = $derived(doubtful)}
              <p class="hint" role="alert">{texts.doubtful}</p>
              <button
                type="button"
                onclick={() => {
                  keepListing(item.listing.symbol);
                  choose();
                }}
              >
                {texts.anyway}
              </button>
            {/if}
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
