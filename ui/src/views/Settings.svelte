<script lang="ts">
  import Choice from "../components/Choice.svelte";
  import {
    LANGUAGE_CHOICES,
    saveSettings,
    settings,
    THEME_CHOICES,
  } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";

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
    label={t().settings.theme}
    bind:value={settings.theme}
    options={THEME_CHOICES.map((choice) => ({
      value: choice,
      label: t().settings[choice],
    }))}
    onchange={saveSettings}
  />
</div>
