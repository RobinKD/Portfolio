<script lang="ts">
  import { untrack } from "svelte";
  import { openMoodPage } from "../lib/android";
  import {
    api,
    type CoinMood,
    type MoodAnswer,
    type MoodRequest,
    type StockMood,
  } from "../lib/api";
  import { formatQuantity, formatShare } from "../lib/format";
  import { language, settings } from "../lib/settings.svelte";
  import { dateText, errorText, t, timeText } from "../lib/state.svelte";
  import { update } from "../lib/update.svelte";

  /** How nervous the markets are. It is about no asset nor account of the user. */

  /** One source, which fails without disturbing the other. */
  class Asked<T> {
    mood = $state.raw<T | null>(null);
    failure = $state.raw<{ error: unknown } | null>(null);
    running = $state(false);

    #fetch: (ask: MoodRequest) => Promise<MoodAnswer<T>>;

    constructor(fetch: (ask: MoodRequest) => Promise<MoodAnswer<T>>) {
      this.#fetch = fetch;
    }

    async ask(request: MoodRequest) {
      this.running = true;
      try {
        const { mood, failure } = await this.#fetch(request);
        this.mood = mood;
        this.failure = failure && { error: failure };
      } catch (error) {
        this.failure = { error };
      }
      this.running = false;
    }
  }

  const texts = $derived(t().mood);
  const isAutomatic = $derived(settings.automatic === "on");
  const stocks = new Asked<StockMood>(api.stockMood);
  const coins = new Asked<CoinMood>(api.coinMood);
  const sources = [stocks, coins];
  const failed = $derived(sources.filter(({ failure }) => failure));

  let linkFailure = $state.raw<{ error: unknown } | null>(null);

  let isAsked = false;
  // The sources accept few requests: those for the prices come first.
  $effect(() => {
    if (settings.mood !== "on" || isAsked) return;
    const isWaiting = isAutomatic && update.running;
    isAsked = !isWaiting;
    const request = isAutomatic && !isWaiting ? "when_due" : "never";
    untrack(() => {
      ask(sources, request);
    });
  });

  function ask(asked: { ask: typeof stocks.ask }[], request: MoodRequest) {
    for (const source of asked) void source.ask(request);
  }

  async function openPage() {
    linkFailure = null;
    try {
      await openMoodPage();
    } catch (error) {
      linkFailure = { error };
    }
  }

  const place = ({ others, higherThan }: StockMood) =>
    higherThan === null
      ? ""
      : texts.place(formatShare(higherThan, language()), others);
  const value = ({ value, sentiment }: CoinMood) =>
    texts.value(String(value), sentiment && texts.sentiments[sentiment]);
</script>

{#if settings.mood === "on"}
  <section aria-labelledby="mood-title">
    <h2 id="mood-title">{texts.title}</h2>
    <h3>{texts.stocks}</h3>
    {#if stocks.mood}
      <p class="spaced">
        <strong>
          {texts.close(
            formatQuantity(stocks.mood.close, language()),
            dateText(stocks.mood.date),
          )}
        </strong>
        {place(stocks.mood)}
      </p>
    {/if}
    {@render state(stocks)}
    <h3>{texts.coins}</h3>
    {#if coins.mood}
      <p class="spaced">
        <strong>{value(coins.mood)}</strong>
        {texts.updated(timeText(coins.mood.time))}
      </p>
    {/if}
    {@render state(coins)}
    <details>
      <summary>{texts.explanation}</summary>
      <p class="hint">{texts.meaning}</p>
      <p class="hint spaced">{texts.coinMeaning}</p>
    </details>
    {#if !isAutomatic || failed.length > 0}
      <button
        disabled={sources.some(({ running }) => running)}
        onclick={() => {
          ask(isAutomatic ? failed : sources, "now");
        }}
      >
        {texts.ask}
      </button>
    {/if}
    <p class="hint spaced" id="mood-link">{texts.linkHint}</p>
    <button aria-describedby="mood-link" onclick={openPage}>
      {texts.link}
    </button>
    {#if linkFailure}
      <p class="error spaced" role="alert">{errorText(linkFailure.error)}</p>
    {/if}
  </section>
{/if}

{#snippet state({ running, failure }: Asked<unknown>)}
  <p class="hint spaced" role="status">
    {#if running}
      {t().loading}
    {:else if failure}
      {texts.failed} {errorText(failure.error)}
    {/if}
  </p>
{/snippet}
