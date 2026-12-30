<script lang="ts">
  import DatedList from "../components/DatedList.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import { checkAlerts } from "../lib/alerts.svelte";
  import { api, type ExchangeRate } from "../lib/api";
  import { onBack } from "../lib/back";
  import { formatQuantity } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { errorText, originText, t } from "../lib/state.svelte";
  import { afterUpdates } from "../lib/update.svelte";

  /** Opened from the settings. */
  let { onback }: { onback: () => void } = $props();

  let rates = $state.raw<ExchangeRate[]>([]);
  let editing = $state.raw<{ rate: ExchangeRate | null } | null>(null);
  let loading = $state(load());

  // The back button of a phone shows the settings again.
  $effect(() =>
    onBack(() => {
      onback();
    }),
  );

  $effect(() => {
    if (afterUpdates() > 0) load().catch(() => undefined);
  });

  async function load() {
    rates = await api.exchangeRates();
  }

  async function reloadRates() {
    void checkAlerts();
    await load();
  }
</script>

<header>
  <h1>{t().nav.rates}</h1>
  <!-- The button that led here is gone: the keyboard goes on from the way back. -->
  <button
    onclick={onback}
    {@attach (button: HTMLElement) => {
      button.focus({ preventScroll: true });
    }}
  >
    {t().actions.back}
  </button>
</header>
{#await loading then}
  <DatedList
    title={t().market.perDay}
    addLabel={t().market.addRate}
    empty={t().market.noRate}
    items={rates}
    text={(rate: ExchangeRate) =>
      originText(
        `1 € = ${formatQuantity(rate.usdPerEur, language())} $`,
        rate.fetched,
      )}
    onadd={() => (editing = { rate: null })}
    onedit={(rate: ExchangeRate) => (editing = { rate })}
    remove={async ({ date }: ExchangeRate) => {
      await api.deleteExchangeRate(date);
      await reloadRates();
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
      await reloadRates();
    }}
    onclose={() => (editing = null)}
  />
{/if}
