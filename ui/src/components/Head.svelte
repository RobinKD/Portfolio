<script lang="ts">
  import { type Outcome } from "../lib/api";
  import { formatGain, formatMoney, formatPercent } from "../lib/format";
  import { netGainName, returnName, sinceText } from "../lib/notes";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";
  import { updateRates } from "../lib/update.svelte";
  import Gain from "./Gain.svelte";
  import Icon from "./Icon.svelte";

  /** The value and the gains. The currency can be switched even if there is no result to show. */
  interface Props {
    title: string;
    outcome: Outcome | undefined;
    notes: string[];
    /** Otherwise the amounts are hidden, and in the currency of before. */
    isCurrent: boolean;
  }

  let { title, outcome, notes, isCurrent }: Props = $props();

  const texts = $derived(t().overview);
  const performance = $derived(
    outcome && "performance" in outcome ? outcome.performance : null,
  );
  const other = $derived(settings.currency === "EUR" ? "USD" : "EUR");
  const value = $derived(
    performance
      ? formatMoney(performance.marketValue, settings.currency, language())
      : settings.currency,
  );
  /** A long number gets smaller letters rather than a break. */
  const size = $derived(
    value.length > 15 ? "longest" : value.length > 12 ? "long" : undefined,
  );
  const gain = (amount: string) =>
    formatGain(amount, settings.currency, language());
  const percent = (amount: string) => formatPercent(amount, language());

  function onswitch() {
    settings.currency = other;
    saveSettings();
    updateRates();
  }
</script>

<section class="head">
  <h2>{title}</h2>
  <button
    type="button"
    class={size}
    aria-label={texts.switches(
      performance && isCurrent
        ? t().actions.of(texts.marketValue, value)
        : settings.currency,
      texts.inCurrency[other],
    )}
    onclick={onswitch}
  >
    {value}
    <Icon name="transactions" />
  </button>
  {#if performance}
    <p>
      <strong>
        <Gain text={gain(performance.unrealisedGain)} />
        {#if performance.unrealisedPercent !== null}
          · <Gain text={percent(performance.unrealisedPercent)} />
        {/if}
      </strong>
      {sinceText(performance)}
    </p>
    <p class="hint">
      {netGainName()}
      <Gain text={gain(performance.netGain)} />
      {#if performance.returnPercent !== null}
        · <span class="unseen">{returnName()}</span>
        <Gain text={percent(performance.returnPercent)} />
      {/if}
    </p>
  {:else if outcome && "error" in outcome}
    {const { error } = $derived(outcome)}
    <p class={error.code === "missing_data" ? "hint" : "error"}>
      {error.code === "missing_data" ? texts.incomplete : errorText(error)}
    </p>
  {/if}
  {#each notes as note (note)}<p class="hint">{note}</p>{/each}
</section>
