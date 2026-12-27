<script lang="ts">
  import DatedList from "../components/DatedList.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import { api, type ExchangeRate } from "../lib/api";
  import { formatQuantity } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";

  let rates = $state.raw<ExchangeRate[]>([]);
  let editing = $state.raw<{ rate: ExchangeRate | null } | null>(null);
  let loading = $state(load());

  async function load() {
    rates = await api.exchangeRates();
  }
</script>

{#await loading then}
  <DatedList
    title={t().nav.rates}
    addLabel={t().actions.add}
    empty={t().market.noRate}
    items={rates}
    text={(rate: ExchangeRate) =>
      `1 € = ${formatQuantity(rate.usdPerEur, language())} $`}
    onadd={() => (editing = { rate: null })}
    onedit={(rate: ExchangeRate) => (editing = { rate })}
    remove={async ({ date }: ExchangeRate) => {
      await api.deleteExchangeRate(date);
      await load();
    }}
  />
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
  <button onclick={() => (loading = load())}>{t().actions.retry}</button>
{/await}

{#if editing}
  {const rate: ExchangeRate | null = $derived(editing.rate)}
  <ValueForm
    title={rate ? t().market.editRate : t().market.addRate}
    field="rate"
    asset={null}
    {...rate && { date: rate.date, value: rate.usdPerEur }}
    save={async (date: string, value: string) => {
      await api.setExchangeRate({ date, usdPerEur: value });
      await load();
    }}
    onclose={() => (editing = null)}
  />
{/if}
