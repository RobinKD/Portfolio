<script lang="ts">
  import { api } from "../lib/api";
  import { FormError } from "../lib/errors";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    /** Called once the file is written. */
    onexported: () => void;
    onclose: () => void;
  }

  let { onexported, onclose }: Props = $props();

  let password = $state("");
  let repeated = $state("");
  let notChosen = $state(false);

  async function submit() {
    notChosen = false;
    if (password !== repeated) {
      throw new FormError("passwords_differ");
    }
    const title = t().backup.export;
    if (await api.exportBackup(title, password || null)) onexported();
    else notChosen = true;
  }
</script>

<FormDialog
  title={t().backup.export}
  submitLabel={t().backup.chooseFile}
  {submit}
  {onclose}
>
  <p>{t().backup.exportHint}</p>
  <label>
    {t().optional(t().fields.password)}
    <input type="password" bind:value={password} autocomplete="new-password" />
  </label>
  <label>
    {t().fields.password_repeated}
    <input type="password" bind:value={repeated} autocomplete="new-password" />
  </label>
  <p class="hint">
    {password ? t().backup.withPassword : t().backup.withoutPassword}
  </p>
  <div role="status">
    {#if notChosen}<p>{t().backup.notChosen}</p>{/if}
  </div>
</FormDialog>
