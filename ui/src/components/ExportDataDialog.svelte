<script lang="ts">
  import { api, EXPORT_FORMATS, type ExportFormat } from "../lib/api";
  import { language } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    /** Called once the file is written. */
    onexported: () => void;
    onclose: () => void;
  }

  let { onexported, onclose }: Props = $props();

  let format = $state<ExportFormat>(language() === "fr" ? "csv_fr" : "csv");
  let notChosen = $state(false);

  async function submit() {
    notChosen = false;
    if (await api.exportData(t().exchange.export, format)) onexported();
    else notChosen = true;
  }
</script>

<FormDialog
  title={t().exchange.export}
  submitLabel={t().backup.chooseFile}
  informative
  {submit}
  {onclose}
>
  <Choice
    label={t().exchange.format}
    bind:value={format}
    options={EXPORT_FORMATS.map((value) => ({
      value,
      label: t().exchange.formats[value],
    }))}
  />
  <p class="hint">{t().exchange.exportHint}</p>
  <div role="status">
    {#if notChosen}<p>{t().backup.notChosen}</p>{/if}
  </div>
</FormDialog>
