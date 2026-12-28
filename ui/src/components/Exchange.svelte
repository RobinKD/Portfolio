<script lang="ts">
  import { t } from "../lib/state.svelte";
  import ExportDataDialog from "./ExportDataDialog.svelte";

  let exporting = $state(false);
  let result = $state("");
</script>

<section aria-labelledby="exchange-title">
  <h2 id="exchange-title">{t().exchange.title}</h2>
  <p>{t().exchange.explained}</p>
  <div class="actions start">
    <button
      onclick={() => {
        exporting = true;
        result = "";
      }}
    >
      {t().exchange.export}
    </button>
  </div>
  <div role="status">
    {#if result}<p>{result}</p>{/if}
  </div>
</section>

{#if exporting}
  <ExportDataDialog
    onexported={() => {
      exporting = false;
      result = t().exchange.exported;
    }}
    onclose={() => (exporting = false)}
  />
{/if}
