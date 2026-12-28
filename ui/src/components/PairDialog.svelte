<script lang="ts">
  import { onMount } from "svelte";

  import { api } from "../lib/api";
  import { errorText, t } from "../lib/state.svelte";
  import { startSync, sync } from "../lib/sync.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  /** Shows the code of this device and takes the one of the other: either is enough. */
  interface Props {
    onclose: () => void;
  }

  let { onclose }: Props = $props();

  let entered = $state("");
  let address = $state("");
  let failure = $state.raw<unknown>(null);
  /** Why the code of the other device did not work. Gone once they are paired the other way. */
  let refusal = $state.raw<unknown>(null);
  let connecting = $state(false);

  const texts = $derived(t().sync);
  const pairing = $derived(sync.state?.pairing ?? null);
  const codes = $derived(pairing?.codes ?? []);
  const code = $derived(
    codes.find((one) => one.address === address) ?? codes[0],
  );
  const paired = $derived(
    sync.state?.devices.find(({ id }) => id === sync.state?.paired),
  );
  const problem = $derived(
    failure ?? pairing?.error ?? sync.state?.unreachable ?? null,
  );

  onMount(() => {
    void openPairing();
    return () => void api.closePairing();
  });

  async function openPairing() {
    failure = null;
    try {
      await api.openPairing();
    } catch (error) {
      failure = error;
    }
  }

  async function submit() {
    if (paired) {
      const { id } = paired;
      onclose();
      await startSync(id);
      return;
    }
    connecting = true;
    refusal = null;
    try {
      await api.enterPairingCode(entered);
    } catch (error) {
      refusal = error;
    } finally {
      connecting = false;
    }
  }
</script>

<FormDialog
  title={paired ? texts.paired(paired.name) : texts.pair}
  submitLabel={paired ? texts.now : texts.enter}
  cancelLabel={paired ? texts.later : t().actions.cancel}
  informative
  {submit}
  {onclose}
>
  {#if paired}
    <p role="status">{texts.pairedText} {texts.pairedMerge}</p>
    <p class="hint">{texts.notYours}</p>
  {:else}
    <p>{texts.pairHint}</p>
    <div class="code" role="status">
      {#if code}
        <span>{texts.code}</span>
        <output>{code.written}</output>
      {:else if problem === null}
        <span>{t().loading}</span>
      {/if}
    </div>
    {#if problem !== null}
      <p class="error" role="alert">{errorText(problem)}</p>
      <div class="actions start">
        <button type="button" onclick={openPairing}>{texts.newCode}</button>
      </div>
    {/if}
    {#if pairing?.isOtherVersion}
      <p class="error" role="alert">{texts.otherVersion}</p>
    {/if}
    {#if code && codes.length > 1}
      <Choice
        label={texts.address}
        bind:value={() => code.address, (value) => (address = value)}
        options={codes.map((one) => ({
          value: one.address,
          label: one.address,
        }))}
      />
    {/if}
    <label class="code">
      {texts.otherCode}
      <input
        bind:value={entered}
        autocapitalize="characters"
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    {#if refusal !== null}
      <p class="error" role="alert">{errorText(refusal)}</p>
    {/if}
    {#if connecting}
      <p role="status">{texts.steps.connecting}</p>
    {/if}
  {/if}
</FormDialog>
