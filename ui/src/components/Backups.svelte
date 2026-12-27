<script lang="ts">
  import { onMount } from "svelte";

  import { api, type AutomaticBackup, type Comparison } from "../lib/api";
  import { isAppError } from "../lib/errors";
  import { errorText, t, timeText } from "../lib/state.svelte";
  import ExportDialog from "./ExportDialog.svelte";
  import PasswordDialog from "./PasswordDialog.svelte";
  import RestoreDialog from "./RestoreDialog.svelte";

  interface Props {
    /** Whether there is an open portfolio to export. */
    canExport: boolean;
    /** Called once the portfolio was replaced. */
    onrestored: () => void;
  }

  let { canExport, onrestored }: Props = $props();

  let automatic = $state.raw<AutomaticBackup[]>([]);
  let other = $state.raw<string | null>(null);
  let exporting = $state(false);
  let locked = $state(false);
  let comparison = $state.raw<Comparison | null>(null);
  let error = $state.raw<unknown>(null);
  let result = $state<"exported" | "notChosen" | null>(null);
  let busy = $state(false);

  onMount(() =>
    run(async () => {
      automatic = await api.automaticBackups();
      other = await api.otherInstallation();
    }),
  );

  /** One at a time: the dialogs of the system do not block this window. */
  async function run(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = null;
    result = null;
    try {
      await action();
    } catch (cause) {
      error = cause;
    } finally {
      busy = false;
    }
  }

  async function importFile() {
    try {
      comparison = await api.importBackup(t().backup.import);
      if (comparison === null) result = "notChosen";
    } catch (cause) {
      if (!isAppError(cause) || cause.code !== "password_needed") throw cause;
      locked = true;
    }
  }
  const copyOther = async () =>
    (comparison = await api.openOtherInstallation());
  const open = async (name: string) =>
    (comparison = await api.openAutomaticBackup(name));

  function forget() {
    locked = false;
    comparison = null;
    void api.forgetBackup();
  }
</script>

<section aria-labelledby="backup-title">
  <h2 id="backup-title">{t().backup.title}</h2>
  <p>{t().backup.importHint}</p>
  <div class="actions start">
    {#if canExport}
      <button
        class="primary"
        disabled={busy}
        onclick={() => {
          exporting = true;
          result = null;
        }}
      >
        {t().backup.export}
      </button>
    {/if}
    <button disabled={busy} onclick={() => run(importFile)}>
      {t().backup.import}
    </button>
    {#if other !== null}
      <button disabled={busy} onclick={() => run(copyOther)}>
        {t().backup.copy(other)}
      </button>
    {/if}
  </div>
  <div role="status">
    {#if result}<p>{t().backup[result]}</p>{/if}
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

{#if exporting}
  <ExportDialog
    onexported={() => {
      exporting = false;
      result = "exported";
    }}
    onclose={() => (exporting = false)}
  />
{/if}
{#if comparison}
  <RestoreDialog {comparison} {onrestored} onclose={forget} />
{:else if locked}
  <PasswordDialog
    onunlocked={(content: Comparison) => {
      // The check of a password can end after its dialog was closed.
      if (locked) comparison = content;
    }}
    onclose={forget}
  />
{/if}
