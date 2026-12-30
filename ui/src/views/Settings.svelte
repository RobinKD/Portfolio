<script lang="ts">
  import BackgroundState from "../components/BackgroundState.svelte";
  import Backups from "../components/Backups.svelte";
  import Choice from "../components/Choice.svelte";
  import Devices from "../components/Devices.svelte";
  import Exchange from "../components/Exchange.svelte";
  import Tags from "../components/Tags.svelte";
  import { CURRENCIES } from "../lib/api";
  import {
    background,
    chooseBackground,
    hasBackground,
    isWanted,
    lacksBackground,
  } from "../lib/background.svelte";
  import { hideAmounts, privacy } from "../lib/privacy.svelte";
  import {
    AUTOMATIC_CHOICES,
    LANGUAGE_CHOICES,
    saveSettings,
    settings,
    THEME_CHOICES,
  } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import { updateRates } from "../lib/update.svelte";

  interface Props {
    demo: boolean;
    /** Called once a backup replaced the portfolio. */
    onrestored: () => void;
    /** Opens the exchange rates. */
    onrates: () => void;
  }

  let { demo, onrestored, onrates }: Props = $props();

  // A language is named in itself, so that its readers find it.
  const languageName = (choice: (typeof LANGUAGE_CHOICES)[number]) =>
    ({ system: t().settings.system, fr: "Français", en: "English" })[choice];
</script>

<header>
  <h1>{t().nav.settings}</h1>
</header>
<div class="form">
  <Choice
    label={t().settings.language}
    bind:value={settings.language}
    options={LANGUAGE_CHOICES.map((choice) => ({
      value: choice,
      label: languageName(choice),
    }))}
    onchange={saveSettings}
  />
  <Choice
    label={t().settings.currency}
    bind:value={settings.currency}
    options={CURRENCIES.map((code) => ({ value: code, label: code }))}
    onchange={() => {
      saveSettings();
      updateRates();
    }}
  />
  <Choice
    label={t().settings.theme}
    bind:value={settings.theme}
    options={THEME_CHOICES.map((choice) => ({
      value: choice,
      label: t().settings[choice],
    }))}
    onchange={saveSettings}
  />
  <label class="check">
    <input
      type="checkbox"
      bind:checked={() => privacy.hidden, hideAmounts}
      aria-describedby="hide-hint"
    />
    <span>{t().privacy.hide}</span>
  </label>
  <p id="hide-hint" class="hint">{t().privacy.hint}</p>
</div>
<section aria-labelledby="prices-title">
  <h2 id="prices-title">{t().update.title}</h2>
  <div class="form">
    <Choice
      label={t().update.automatic}
      bind:value={settings.automatic}
      options={AUTOMATIC_CHOICES.map((choice) => ({
        value: choice,
        label: t().update.choices[choice],
      }))}
      onchange={saveSettings}
      disabled={demo}
    />
    <Choice
      label={t().mood.choice}
      bind:value={settings.mood}
      options={AUTOMATIC_CHOICES.map((choice) => ({
        value: choice,
        label: t().mood.choices[choice],
      }))}
      onchange={saveSettings}
    />
  </div>
  <button id="rates" class="spaced" onclick={onrates}>{t().nav.rates}</button>
  {#each t().update.privacy as text (text)}
    <p>{text}</p>
  {/each}
  {#if background.schedulable !== null && !demo}
    <p>{t().update.hourly}</p>
  {/if}
  <p>{t().mood.privacy}</p>
</section>
{#if hasBackground()}
  <section aria-labelledby="background-title">
    <h2 id="background-title">{t().nav.alerts}</h2>
    <div class="form">
      <Choice
        label={t().background.choice}
        bind:value={() => (isWanted() ? "on" : "off"), chooseBackground}
        options={AUTOMATIC_CHOICES.map((choice) => ({
          value: choice,
          label: t().background.choices[choice],
        }))}
      />
    </div>
    <BackgroundState />
    <p>{t().background.privacy}</p>
    <p>
      {background.schedulable ? t().background.session : t().background.delays}
    </p>
  </section>
{:else if lacksBackground()}
  <section aria-labelledby="background-title">
    <h2 id="background-title">{t().nav.alerts}</h2>
    <BackgroundState />
  </section>
{/if}
<Tags />
<Devices {demo} />
<Exchange />
{#if demo}
  <section aria-labelledby="backup-title">
    <h2 id="backup-title">{t().backup.title}</h2>
    <p>{t().backup.demo}</p>
  </section>
{:else}
  <Backups canExport {onrestored} />
{/if}
