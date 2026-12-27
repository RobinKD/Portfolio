<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";

  import Backups from "./components/Backups.svelte";
  import { api } from "./lib/api";
  import { onBack } from "./lib/back";
  import { isUnopened } from "./lib/errors";
  import { language, settings } from "./lib/settings.svelte";
  import { errorText, reload, t } from "./lib/state.svelte";
  import { update, updateOnOpening } from "./lib/update.svelte";
  import Accounts from "./views/Accounts.svelte";
  import Assets from "./views/Assets.svelte";
  import Overview from "./views/Overview.svelte";
  import Rates from "./views/Rates.svelte";
  import Settings from "./views/Settings.svelte";
  import Transactions from "./views/Transactions.svelte";

  const VIEWS = {
    overview: Overview,
    transactions: Transactions,
    assets: Assets,
    accounts: Accounts,
    rates: Rates,
  };
  type Section = keyof typeof VIEWS | "settings";
  const SECTIONS = [...Object.keys(VIEWS), "settings"] as Section[];

  let section = $state<Section>("overview");
  let name = $state("");
  let demo = $state(false);
  let loading = $state(load());

  const View = $derived(section === "settings" ? null : VIEWS[section]);
  const home = $derived(section === "overview");
  const systemDark = new MediaQuery("prefers-color-scheme: dark");
  const theme = $derived(
    settings.theme === "system"
      ? systemDark.current
        ? "dark"
        : "light"
      : settings.theme,
  );

  $effect(() => {
    document.documentElement.dataset["theme"] = theme;
    document.documentElement.lang = language();
    document.title = name;
  });

  $effect(() => {
    if (home) return;
    return onBack(() => (section = "overview"));
  });

  async function load() {
    ({ name, demo } = await api.appInfo());
    update.available = !demo;
    await reload();
    updateOnOpening();
  }

  /** Android keeps the application in the background for days: coming back opens it again. */
  function onvisibilitychange() {
    if (!document.hidden && !update.running) updateOnOpening();
  }

  /** Shows the portfolio that replaced the current one. */
  function restart() {
    settings.updated = "";
    update.failures = [];
    section = "overview";
    loading = load();
  }
</script>

<svelte:document {onvisibilitychange} />

{#await loading}
  <p class="empty">{t().loading}</p>
{:then}
  <div class="bar">
    <strong>{name}</strong>
    {#if demo}
      <span class="badge">{t().demo}</span>
    {/if}
    <nav aria-label={t().nav.label}>
      {#each SECTIONS as key (key)}
        <button
          aria-current={section === key ? "page" : undefined}
          onclick={() => (section = key)}
        >
          {t().nav[key]}
        </button>
      {/each}
    </nav>
  </div>
  <main>
    {#if View}
      <View />
    {:else}
      <Settings {demo} onrestored={restart} />
    {/if}
  </main>
{:catch error}
  <main class="failure">
    <div role="alert">
      <h1>{t().errors.title}</h1>
      <p>{errorText(error)}</p>
    </div>
    {#if isUnopened(error)}
      <Backups canExport={false} onrestored={restart} />
    {:else}
      <button class="primary" onclick={() => (loading = load())}>
        {t().actions.retry}
      </button>
    {/if}
  </main>
{/await}
