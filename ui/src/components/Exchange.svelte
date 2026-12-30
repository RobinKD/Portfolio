<script lang="ts">
  import { onDestroy } from "svelte";

  import { api, type ImportFile } from "../lib/api";
  import { asked } from "../lib/navigation.svelte";
  import { errorText, reload, t } from "../lib/state.svelte";
  import { updateAfterChange } from "../lib/update.svelte";
  import ExportDataDialog from "./ExportDataDialog.svelte";
  import ImportColumns from "./ImportColumns.svelte";
  import ImportRows from "./ImportRows.svelte";

  let exporting = $state(false);
  let file = $state.raw<ImportFile | null>(null);
  /** Choices for an export in JSON, which has no columns to choose. */
  let choices = $state<ImportFile["choices"]>();
  let result = $state.raw<string[]>([]);
  let error = $state.raw<unknown>(null);
  let busy = $state(false);
  let isLeft = false;

  onDestroy(() => (isLeft = true));

  $effect(() => {
    if (!asked.import) return;
    asked.import = false;
    void open();
  });

  /** An import started from elsewhere can end far from here. */
  function reveal(message: HTMLElement) {
    message.scrollIntoView({ block: "nearest" });
  }

  /** One at a time: the dialogs of the system do not block this window. */
  async function open() {
    if (busy) return;
    busy = true;
    error = null;
    result = [];
    try {
      file = await api.openImport(t().exchange.import);
      choices = file?.choices;
      // The chooser of the system lets the user leave: the core would keep a file nobody sees.
      if (isLeft) close();
      if (file === null) result = [t().backup.notChosen];
    } catch (cause) {
      error = cause;
    } finally {
      busy = false;
    }
  }

  function close() {
    file = null;
    void api.forgetImport();
  }

  /** Closes the dialog first: a refresh that fails is no reason to import again. */
  async function onimported(rows: number, newAssets: number) {
    file = null;
    const { imported, linkHint } = t().exchange;
    result = newAssets > 0 ? [imported(rows), linkHint] : [imported(rows)];
    try {
      await reload();
    } catch (cause) {
      error = cause;
    }
    updateAfterChange();
  }
</script>

<section aria-labelledby="exchange-title">
  <h2 id="exchange-title">{t().exchange.title}</h2>
  <p>{t().exchange.explained}</p>
  <p>{t().exchange.importHint}</p>
  <div class="actions start">
    <button
      disabled={busy}
      onclick={() => {
        exporting = true;
        result = [];
        error = null;
      }}
    >
      {t().exchange.export}
    </button>
    <button disabled={busy} onclick={open}>{t().exchange.import}</button>
  </div>
  <div role="status">
    {#each result as line (line)}<p {@attach reveal}>{line}</p>{/each}
  </div>
  {#if error !== null}
    <p class="error" role="alert" {@attach reveal}>{errorText(error)}</p>
  {/if}
</section>

{#if exporting}
  <ExportDataDialog
    onexported={() => {
      exporting = false;
      result = [t().exchange.exported];
    }}
    onclose={() => (exporting = false)}
  />
{/if}
{#if file?.table}
  <ImportColumns
    table={file.table}
    suggested={file.choices}
    {onimported}
    onclose={close}
  />
{:else if file && choices}
  <ImportRows table={null} bind:choices {onimported} onclose={close} />
{/if}
