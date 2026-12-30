<script lang="ts">
  import { tick } from "svelte";
  import { MediaQuery } from "svelte/reactivity";

  import AccountBubble from "./components/AccountBubble.svelte";
  import Adding from "./components/Adding.svelte";
  import BackgroundDialog from "./components/BackgroundDialog.svelte";
  import Behind from "./components/Behind.svelte";
  import Backups from "./components/Backups.svelte";
  import Icon from "./components/Icon.svelte";
  import Menu from "./components/Menu.svelte";
  import SavedElsewhere from "./components/SavedElsewhere.svelte";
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
  import type { Section } from "./lib/sections";
  import {
    closeAsset,
    followSections,
    leaveAsset,
    openedAsset,
  } from "./lib/navigation.svelte";
  import { followHourly } from "./lib/hourly";
  import {
    focusAdd,
    forgetSaved,
    rememberSaved,
    type Saved,
    tellOperation,
  } from "./lib/saved.svelte";
  import { language, settings } from "./lib/settings.svelte";
  import {
    canChooseAccount,
    chooseAccount,
    entities,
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
  import AssetPage from "./views/AssetPage.svelte";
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
  };

  let section = $state<Section>("overview");
  /** The exchange rates, in place of the settings that open them. */
  let showsRates = $state(false);
  let name = $state("");
  let demo = $state(false);
  let adding = $state(false);
  let loading = $state(load());

  const View = $derived(section === "settings" ? null : VIEWS[section]);
  const home = $derived(section === "overview");
  /** Its page is shown in front of the section. */
  const asset = $derived(
    entities.assets.find(({ id }) => id === openedAsset()),
  );
  /** The section of the operations tells itself what was saved elsewhere. */
  const isOperations = $derived(section === "transactions" && !asset);
  const followsAccount = $derived(
    home ||
      section === "transactions" ||
      section === "analysis" ||
      asset !== undefined,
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

  // Deleted here, or by a merge.
  $effect(() => {
    if (openedAsset() !== null && !asset) void closeAsset();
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
    showsRates = false;
    leaveAsset();
    scrollTo(0, 0);
  }

  async function closeRates() {
    showsRates = false;
    await tick();
    document.getElementById("rates")?.focus();
  }

  followSections(show);

  /** What fired is at the top of the overview. It waits there if the user is typing something. */
  function showAlerts() {
    if (!document.querySelector("dialog[open]")) show("overview");
  }

  /** Something was added from the button that is everywhere. */
  function onadded(saved: Saved, isOperation: boolean) {
    if (isOperations) {
      if (isOperation) tellOperation(saved);
    } else if (followsAccount) rememberSaved(saved);
  }

  async function load() {
    leaveAsset();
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
  {#if !phone.current}
    <Menu {name} {section} onchoose={show} />
  {/if}
  <div class="bar">
    {#if phone.current}<strong>{name}</strong>{/if}
    {#if demo}
      <span class="badge">{t().demo}</span>
    {/if}
    {#if canChooseAccount()}
      <!-- Its place stays in the accounts, which have the choice, so that the bar does not move. -->
      <div class="bubble">
        {#if section !== "accounts" || asset}
          <AccountBubble applies={followsAccount} />
        {/if}
      </div>
    {/if}
    {#if !phone.current}
      <button
        class="primary add"
        aria-haspopup="dialog"
        onclick={() => (adding = true)}
      >
        <Icon name="add" />
        {t().actions.add}
      </button>
    {/if}
  </div>
  <main>
    <SyncNotice />
    {#if followsAccount && !isOperations}
      <SavedElsewhere
        onshow={({ account }: Saved) => {
          forgetSaved();
          chooseAccount(account);
          focusAdd();
        }}
      />
    {/if}
    {#if asset}
      <AssetPage {asset} />
    {/if}
    {#if View}
      <!-- Kept behind the page of an asset, so that the way back leads where the user was. -->
      <Behind isBehind={asset !== undefined}><View /></Behind>
    {:else if showsRates}
      <Rates onback={closeRates} />
    {:else}
      <Settings
        {demo}
        onrestored={restart}
        onrates={() => {
          show("settings");
          showsRates = true;
        }}
      />
    {/if}
  </main>
  <!-- Its page has the buttons to buy and sell there. -->
  {#if phone.current && !asset}
    <Tabs {section} onchoose={show} onadd={() => (adding = true)} />
  {/if}
  {#if adding}
    <Adding onsaved={onadded} onclose={() => (adding = false)} />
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
