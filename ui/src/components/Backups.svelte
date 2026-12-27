<script lang="ts">
  import { onMount } from "svelte";

  import { api, type AutomaticBackup, type Comparison } from "../lib/api";
  import { errorText, t, timeText } from "../lib/state.svelte";
  import RestoreDialog from "./RestoreDialog.svelte";

  interface Props {
    /** Whether there is an open portfolio to export. */
    canExport: boolean;
    /** Called once the portfolio was replaced. */
    onrestored: () => void;
  }

  let { canExport, onrestored }: Props = $props();

  let automatic = $state.raw<AutomaticBackup[]>([]);
  let comparison = $state.raw<Comparison | null>(null);
  let error = $state.raw<unknown>(null);
  let exported = $state(false);
  let busy = $state(false);

  onMount(() => run(async () => (automatic = await api.automaticBackups())));

  /** One at a time: the dialogs of the system do not block this window. */
  async function run(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = null;
    exported = false;
    try {
      await action();
    } catch (cause) {
      error = cause;
    } finally {
      busy = false;
    }
  }

  const exportFile = async () =>
    (exported = await api.exportBackup(t().backup.export));
  const importFile = async () =>
    (comparison = await api.importBackup(t().backup.import));
  const open = async (name: string) =>
    (comparison = await api.openAutomaticBackup(name));
</script>

<section aria-labelledby="backup-title">
  <h2 id="backup-title">{t().backup.title}</h2>
  {#if canExport}
    <p>{t().backup.exportHint}</p>
  {/if}
  <p>{t().backup.importHint}</p>
  <div class="actions start">
    {#if canExport}
      <button class="primary" disabled={busy} onclick={() => run(exportFile)}>
        {t().backup.export}
      </button>
    {/if}
    <button disabled={busy} onclick={() => run(importFile)}>
      {t().backup.import}
    </button>
  </div>
  <div role="status">
    {#if exported}<p>{t().backup.exported}</p>{/if}
  </div>
  {#if error !== null}
    <p class="error" role="alert">{errorText(error)}</p>
  {/if}

  <h3>{t().backup.automatic}</h3>
  <p class="hint">{t().backup.automaticHint}</p>
  {#if automatic.length > 0}
    <table>
      <thead>
        <tr>
          <th scope="col">{t().fields.date}</th>
          <th scope="col">{t().backup.reason}</th>
          <td></td>
        </tr>
      </thead>
      <tbody>
        {#each automatic as { name, time, reason } (name)}
          <tr>
            <th scope="row">{timeText(time)}</th>
            <td data-label={t().backup.reason}>
              {t().backup.reasons[reason]}
            </td>
            <td class="row-actions">
              <button
                aria-label={t().actions.of(t().backup.restore, timeText(time))}
                disabled={busy}
                onclick={() => run(() => open(name))}
              >
                {t().backup.restore}
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

{#if comparison}
  <RestoreDialog
    {comparison}
    {onrestored}
    onclose={() => {
      comparison = null;
      void api.forgetBackup();
    }}
  />
{/if}
