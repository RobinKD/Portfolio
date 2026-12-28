<script lang="ts">
  import type { Currency, Performance } from "../lib/api";
  import {
    formatGain,
    formatHeld,
    formatMoney,
    formatPercent,
    formatUnitCost,
    isSome,
  } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { netGainName, returnName, sinceNames } from "../lib/notes";
  import { t } from "../lib/state.svelte";
  import Gain from "./Gain.svelte";

  interface Props {
    performance: Performance;
    currency: Currency;
    /** Units held or owed, for a single holding. */
    quantity?: string | undefined;
    /** Whether this holding only has units sold short. */
    short?: boolean;
  }

  let { performance, currency, quantity, short = false }: Props = $props();

  const texts = $derived(t().overview);
  const since = $derived(sinceNames([performance]));
  const money = (value: string) => formatMoney(value, currency, language());
  const gain = (value: string) => formatGain(value, currency, language());
  const percent = (value: string | null) =>
    value === null ? "–" : formatPercent(value, language());
</script>

{#snippet figure(label: string, text: string)}
  <div>
    <dt>{label}</dt>
    <dd><Gain {text} /></dd>
  </div>
{/snippet}

<dl class="figures">
  {#if quantity !== undefined && short}
    {@render figure(texts.toBuyBack, formatHeld(quantity, language()))}
    {@render figure(
      texts.averageSalePrice,
      performance.short.averagePrice === null
        ? "–"
        : formatUnitCost(performance.short.averagePrice, currency, language()),
    )}
  {:else if quantity !== undefined}
    {@render figure(t().fields.quantity, formatHeld(quantity, language()))}
    {@render figure(
      texts.averageUnitCost,
      performance.averageUnitCost === null
        ? "–"
        : formatUnitCost(performance.averageUnitCost, currency, language()),
    )}
  {/if}
  {#if short}
    {@render figure(texts.countedValue, money(performance.marketValue))}
  {:else}
    {@render figure(texts.marketValue, money(performance.marketValue))}
    {@render figure(texts.investedCapital, money(performance.investedCapital))}
  {/if}
  {#if isSome(performance.short.sold)}
    {@render figure(texts.soldShort, money(performance.short.sold))}
    {@render figure(texts.buyBackCost, money(performance.short.buyBackCost))}
  {/if}
  {@render figure(
    short ? texts.shortGain : since.gain,
    gain(performance.unrealisedGain),
  )}
  {@render figure(
    short ? texts.shortPercent : since.percent,
    percent(performance.unrealisedPercent),
  )}
  {@render figure(netGainName(), gain(performance.netGain))}
  {@render figure(returnName(), percent(performance.returnPercent))}
  {@render figure(texts.realisedGain, gain(performance.realisedGain))}
  {@render figure(texts.fees, money(performance.fees))}
  {#if isSome(performance.income) || isSome(performance.incomeTax)}
    {@render figure(texts.income, money(performance.income))}
    {@render figure(texts.incomeTax, money(performance.incomeTax))}
  {/if}
  {#if isSome(performance.short.costs)}
    {@render figure(texts.shortCosts, money(performance.short.costs))}
  {/if}
</dl>
