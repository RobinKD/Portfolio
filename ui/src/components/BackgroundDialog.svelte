<script lang="ts">
  import { background, chooseBackground } from "../lib/background.svelte";
  import { settings } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  /** Before Android asks for the notifications, with what the checks send and to whom. */
  const texts = $derived(t().background);

  function answer(accepts: boolean) {
    background.asking = false;
    // Without automatic updates, only an explicit choice turns the checks on.
    const accepted = settings.automatic === "on" ? "accepted" : "on";
    chooseBackground(accepts ? accepted : "off");
  }
</script>

<FormDialog
  title={texts.question}
  submitLabel={texts.accept}
  cancelLabel={texts.decline}
  submit={() => {
    answer(true);
  }}
  onclose={() => {
    answer(false);
  }}
>
  <p class="summary">{texts.explained}</p>
  <p class="summary">{texts.privacy}</p>
  {#if !background.allowed}<p class="summary">{texts.permission}</p>{/if}
  <p class="hint">{texts.later}</p>
</FormDialog>
