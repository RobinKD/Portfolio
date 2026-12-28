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
  import { netGainName, returnName } from "../lib/notes";
  import { t } from "../lib/state.svelte";
  import Gain from "./Gain.svelte";

  interface Props {
    performance: Performance;
    currency: Currency;
    /** Units held, for a single holding. */
    quantity?: string | undefined;
  }

  let { performance, currency, quantity }: Props = $props();

  const texts = $derived(t().overview);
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
  {#if quantity !== undefined}
    {@render figure(t().fields.quantity, formatHeld(quantity, language()))}
    {@render figure(
      texts.averageUnitCost,
      performance.averageUnitCost === null
        ? "–"
        : formatUnitCost(performance.averageUnitCost, currency, language()),
    )}
  {/if}
  {@render figure(texts.marketValue, money(performance.marketValue))}
  {@render figure(texts.investedCapital, money(performance.investedCapital))}
  {@render figure(texts.unrealisedGain, gain(performance.unrealisedGain))}
  {@render figure(
    texts.unrealisedPercent,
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
</dl>
