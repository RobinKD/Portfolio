<script lang="ts">
  import { api, type Comparison } from "../lib/api";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    onunlocked: (comparison: Comparison) => void;
    onclose: () => void;
  }

  let { onunlocked, onclose }: Props = $props();

  let password = $state("");

  async function submit() {
    onunlocked(await api.unlockBackup(password));
  }
</script>

<FormDialog
  title={t().backup.unlock}
  submitLabel={t().backup.open}
  {submit}
  {onclose}
>
  <p>{t().backup.unlockHint}</p>
  <label>
    {t().fields.password}
    <input type="password" bind:value={password} autocomplete="off" />
  </label>
</FormDialog>
