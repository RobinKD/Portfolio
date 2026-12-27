<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";

  import { api } from "./lib/api";
  import { isUnopened } from "./lib/errors";
  import { language, settings } from "./lib/settings.svelte";
  import { errorText, reload, t } from "./lib/state.svelte";
  import Accounts from "./views/Accounts.svelte";
  import Assets from "./views/Assets.svelte";
  import Settings from "./views/Settings.svelte";
  import Transactions from "./views/Transactions.svelte";

  const VIEWS = {
    transactions: Transactions,
    assets: Assets,
    accounts: Accounts,
    settings: Settings,
  };
  const SECTIONS = Object.keys(VIEWS) as (keyof typeof VIEWS)[];

  let section = $state<keyof typeof VIEWS>("transactions");
  let name = $state("");
  let loading = $state(load());

  const View = $derived(VIEWS[section]);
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

  async function load() {
    name = (await api.appInfo()).name;
    await reload();
  }
</script>

{#await loading}
  <p class="empty">{t().loading}</p>
{:then}
  <div class="bar">
    <strong>{name}</strong>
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
  <main><View /></main>
{:catch error}
  <main class="failure" role="alert">
    <h1>{t().errors.title}</h1>
    <p>{errorText(error)}</p>
    {#if !isUnopened(error)}
      <button class="primary" onclick={() => (loading = load())}>
        {t().actions.retry}
      </button>
    {/if}
  </main>
{/await}
