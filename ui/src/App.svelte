<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";

  import AccountBubble from "./components/AccountBubble.svelte";
  import BackgroundDialog from "./components/BackgroundDialog.svelte";
  import Backups from "./components/Backups.svelte";
  import SyncNotice from "./components/SyncNotice.svelte";
  import Tabs from "./components/Tabs.svelte";
  import { checkAlerts } from "./lib/alerts.svelte";
  import { showSystemBars } from "./lib/android";
  import { api } from "./lib/api";
  import { onBack } from "./lib/back";
  import {
    applyBackground,
    background,
    readAllowed,
    readSchedulable,
  } from "./lib/background.svelte";
  import { isUnopened } from "./lib/errors";
  import { type Section, SECTIONS } from "./lib/sections";
  import { followSections } from "./lib/navigation";
  import { followHourly } from "./lib/hourly";
  import { language, settings } from "./lib/settings.svelte";
  import {
    canChooseAccount,
    errorText,
    readWatched,
    reload,
    t,
  } from "./lib/state.svelte";
  import { dismissSync, followSync } from "./lib/sync.svelte";
  import { update, updateOnOpening } from "./lib/update.svelte";
  import Accounts from "./views/Accounts.svelte";
  import Alerts from "./views/Alerts.svelte";
  import Analysis from "./views/Analysis.svelte";
  import Assets from "./views/Assets.svelte";
  import Overview from "./views/Overview.svelte";
  import Property from "./views/Property.svelte";
  import Rates from "./views/Rates.svelte";
  import Settings from "./views/Settings.svelte";
  import Transactions from "./views/Transactions.svelte";

  const VIEWS = {
    overview: Overview,
    transactions: Transactions,
    assets: Assets,
    accounts: Accounts,
    analysis: Analysis,
    alerts: Alerts,
    property: Property,
    rates: Rates,
  };

  let section = $state<Section>("overview");
  let name = $state("");
  let demo = $state(false);
  let loading = $state(load());

  const View = $derived(section === "settings" ? null : VIEWS[section]);
  const home = $derived(section === "overview");
  const followsAccount = $derived(
    home || section === "transactions" || section === "analysis",
  );
  const systemDark = new MediaQuery("prefers-color-scheme: dark");
  /** A phone, upright or on its side. The style sheet has the same limits. */
  const phone = new MediaQuery("(width < 48rem), (height < 30rem)");
  const theme = $derived(
    settings.theme === "system"
      ? systemDark.current
        ? "dark"
        : "light"
      : settings.theme,
  );

  $effect(() => {
    document.documentElement.dataset["theme"] = theme;
    showSystemBars(theme === "dark");
    document.documentElement.lang = language();
    document.title = name;
  });

  $effect(applyBackground);
  $effect(followHourly);

  // What `MainActivity` tells the page.
  $effect(() => {
    addEventListener("alertpermission", readAllowed);
    addEventListener("alertopened", showAlerts);
    return () => {
      removeEventListener("alertpermission", readAllowed);
      removeEventListener("alertopened", showAlerts);
    };
  });

  $effect(() => {
    if (home) return;
    return onBack(() => {
      show("overview");
    });
  });

  /** The navigation of a phone is there wherever the page is scrolled to. */
  function show(chosen: Section) {
    section = chosen;
    scrollTo(0, 0);
  }

  followSections(show);

  /** What fired is at the top of the overview. It waits there if the user is typing something. */
  function showAlerts() {
    if (!document.querySelector("dialog[open]")) show("overview");
  }

  async function load() {
    ({ name, demo } = await api.appInfo());
    update.available = !demo;
    readAllowed();
    void readSchedulable();
    await reload();
    updateOnOpening();
    if (!demo) followSync();
  }

  /** Android keeps the application in the background for days: coming back opens it again. */
  function onvisibilitychange() {
    if (document.hidden) return;
    readAllowed();
    if (update.running) return;
    // It can be another day since the last check.
    void checkAlerts();
    readWatched().catch(() => undefined);
    updateOnOpening();
  }

  /** The keyboard of a phone takes half of the screen: what is typed stays above it. */
  function onresize() {
    const { activeElement } = document;
    if (activeElement instanceof HTMLInputElement)
      activeElement.scrollIntoView({ block: "nearest" });
  }

  /** Shows the portfolio that replaced the current one. */
  function restart() {
    settings.updated = "";
    update.pricesChecked = "";
    update.failures = [];
    dismissSync();
    section = "overview";
    loading = load();
  }
</script>

<svelte:window {onresize} />
<svelte:document {onvisibilitychange} />

{#if background.asking}
  <BackgroundDialog />
{/if}
{#await loading}
  <p class="empty">{t().loading}</p>
{:then}
  <div class="bar">
    <strong>{name}</strong>
    {#if demo}
      <span class="badge">{t().demo}</span>
    {/if}
    {#if !phone.current}
      <nav aria-label={t().nav.label}>
        {#each SECTIONS as key (key)}
          <button
            aria-current={section === key ? "page" : undefined}
            onclick={() => {
              show(key);
            }}
          >
            {t().nav[key]}
          </button>
        {/each}
      </nav>
    {/if}
    {#if canChooseAccount()}
      <!-- Its place stays in the accounts, which have the choice, so that the bar does not move. -->
      <div class="bubble">
        {#if section !== "accounts"}
          <AccountBubble applies={followsAccount} />
        {/if}
      </div>
    {/if}
  </div>
  <main>
    <SyncNotice />
    {#if View}
      <View />
    {:else}
      <Settings {demo} onrestored={restart} />
    {/if}
  </main>
  {#if phone.current}
    <Tabs {section} onchoose={show} />
  {/if}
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
