<script lang="ts">
  import type { Snippet } from "svelte";

  import { onBack } from "../lib/back";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    title: string;
    /** `null` leaves out the button. */
    submitLabel?: string | null;
    cancelLabel?: string;
    danger?: boolean;
    /** Saves the form. A failure is shown and keeps the dialog open. */
    submit: () => Promise<void> | void;
    onclose: () => void;
    children: Snippet;
  }

  let {
    title,
    submitLabel,
    cancelLabel,
    danger,
    submit,
    onclose,
    children,
  }: Props = $props();

  const id = $props.id();
  let error = $state.raw<unknown>(null);
  let busy = $state(false);

  function open(dialog: HTMLDialogElement) {
    const opener = document.activeElement;
    dialog.showModal();
    const closed = onBack(() => {
      onclose();
    });
    return () => {
      closed();
      dialog.close();
      // The browser does not do it for a dialog that is removed at the same time.
      if (opener instanceof HTMLElement) opener.focus({ preventScroll: true });
    };
  }

  /** The message can be below the visible part of a long form. */
  function reveal(message: HTMLElement) {
    message.scrollIntoView({ block: "nearest" });
  }

  async function onsubmit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = null;
    try {
      await submit();
    } catch (cause) {
      error = cause;
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  aria-labelledby="{id}-title"
  {@attach open}
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <form {onsubmit} novalidate>
    <h2 id="{id}-title">{title}</h2>
    {@render children()}
    {#if error !== null}
      <p class="error" role="alert" {@attach reveal}>{errorText(error)}</p>
    {/if}
    <div class="actions">
      <button type="button" onclick={onclose}>
        {cancelLabel ?? t().actions.cancel}
      </button>
      {#if submitLabel !== null}
        <button type="submit" class={danger ? "danger" : "primary"}>
          {submitLabel ?? t().actions.save}
        </button>
      {/if}
    </div>
  </form>
</dialog>
