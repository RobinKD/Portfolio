<script lang="ts">
  import { onMount } from "svelte";

  import { api } from "../lib/api";
  import { canScan } from "../lib/camera";
  import { errorText, t } from "../lib/state.svelte";
  import { startSync, sync } from "../lib/sync.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import ScanDialog from "./ScanDialog.svelte";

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
  let scanning = $state(false);

  const texts = $derived(t().sync);
  const pairing = $derived(sync.state?.pairing ?? null);
  const codes = $derived(pairing?.codes ?? []);
  const qr = $derived(pairing?.qr);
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
    await enter(entered);
  }

  async function enter(code: string) {
    if (connecting) return;
    connecting = true;
    refusal = null;
    try {
      await api.enterPairingCode(code);
    } catch (error) {
      refusal = error;
    } finally {
      connecting = false;
    }
  }

  function stopScan(error: unknown) {
    scanning = false;
    refusal = error;
  }

  /** The dialog is higher than the screen of a phone. */
  function reveal(message: HTMLElement) {
    message.scrollIntoView({ block: "nearest" });
  }

  /**
   * The button or the field used last can now be disabled or gone. The focus then goes to the button
   * that closes the dialog, because the user has yet to check which device was paired.
   */
  function keepFocus(message: HTMLElement) {
    const last = document.activeElement;
    if (last && last !== document.body && !last.matches(":disabled")) return;
    const close = message.closest("form")?.querySelector(".actions:last-child");
    close?.querySelector("button")?.focus({ preventScroll: true });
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
    <p role="status" {@attach keepFocus}>
      {texts.pairedText}
      {texts.pairedMerge}
    </p>
    <p class="hint">{texts.notYours}</p>
  {:else}
    <p>{texts.pairHint}</p>
    {#if canScan()}
      <div class="actions start">
        <button
          type="button"
          disabled={connecting}
          onclick={() => (scanning = true)}
        >
          {texts.scan}
        </button>
      </div>
    {/if}
    <div class="code" role="status">
      {#if code}
        <span>{texts.code}</span>
        {#if qr}
          <svg
            class="qr"
            role="img"
            aria-label={texts.qr}
            viewBox="0 0 {qr.size} {qr.size}"
          >
            <path d={qr.path} />
          </svg>
        {/if}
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
      <p class="error" role="alert" {@attach reveal}>{errorText(refusal)}</p>
    {/if}
    {#if connecting}
      <p role="status" {@attach reveal} {@attach keepFocus}>
        {texts.steps.connecting}
      </p>
    {/if}
  {/if}
</FormDialog>

{#if scanning && !paired}
  <ScanDialog
    onread={(code: string) => {
      scanning = false;
      void enter(code);
    }}
    onclose={stopScan}
  />
{/if}
