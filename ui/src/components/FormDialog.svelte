<script lang="ts">
  import { type Snippet, tick } from "svelte";

  import { onBack } from "../lib/back";
  import { followInput } from "../lib/input";
  import { errorText, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    title: string;
    /** `null` leaves out the button. */
    submitLabel?: string | null;
    cancelLabel?: string | undefined;
    danger?: boolean;
    /** Holds a table: takes the place it can. */
    wide?: boolean;
    /** What its fields choose applies at once: closing it loses nothing. */
    informative?: boolean;
    /** Whether the user changed something that no field holds. */
    changed?: boolean;
    /** Too late to leave once it is sent: closing it would suggest that nothing was done. */
    committed?: boolean;
    /** A menu rather than a form: a tap outside closes it, and reaches nothing below. */
    menu?: boolean;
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
    wide = false,
    informative = false,
    changed = false,
    committed = false,
    menu = false,
    submit,
    onclose,
    children,
  }: Props = $props();

  const id = $props.id();
  let error = $state.raw<unknown>(null);
  let busy = $state(false);

  let input: ReturnType<typeof followInput> | undefined;
  /** Whether the user is asked what to do with their input. */
  let asking = $state(false);

  /** Closes the dialog, unless that loses input: then it asks first. Returns `false` if it stays open. */
  function leave(): boolean {
    if (committed && busy) return false;
    if (informative || !(changed || input?.isChanged())) {
      onclose();
      return true;
    }
    // Going back twice at once also closes the question, which then has to open anew.
    void tick().then(() => (asking = true));
    return false;
  }

  async function discard() {
    asking = false;
    // One after the other, so that the focus ends on what opened this dialog.
    await tick();
    onclose();
  }

  function open(dialog: HTMLDialogElement) {
    const opener = document.activeElement;
    input = followInput(dialog);
    dialog.showModal();
    void tick().then(input.start);
    const closed = onBack(leave);
    /** A browser closes it by itself if Escape is pressed again and nothing else was used. */
    function onclosed() {
      if (!leave()) dialog.showModal();
    }
    /** What surrounds a dialog counts as the dialog itself. */
    function onclick({ target, clientX: x, clientY: y }: MouseEvent) {
      const { left, right, top, bottom } = dialog.getBoundingClientRect();
      const isInside = x >= left && x <= right && y >= top && y <= bottom;
      if (menu && target === dialog && !isInside) leave();
    }
    dialog.addEventListener("close", onclosed);
    dialog.addEventListener("click", onclick);
    return () => {
      closed();
      dialog.removeEventListener("close", onclosed);
      dialog.removeEventListener("click", onclick);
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
  class={{ wide }}
  aria-labelledby="{id}-title"
  {@attach open}
  oncancel={(event) => {
    // Otherwise the browser closes it anyway, and tells so next.
    if (!event.cancelable) return;
    event.preventDefault();
    leave();
  }}
>
  <form {onsubmit} novalidate>
    <h2 id="{id}-title">{title}</h2>
    {@render children()}
    {#if error !== null}
      <p class="error" role="alert" {@attach reveal}>{errorText(error)}</p>
    {/if}
    <div class="actions">
      <button type="button" onclick={leave}>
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

{#if asking}
  <FormDialog
    title={t().unsaved.title}
    cancelLabel={t().unsaved.stay}
    submitLabel={t().unsaved.leave}
    danger
    submit={discard}
    onclose={() => (asking = false)}
  >
    <p>{t().unsaved.text}</p>
  </FormDialog>
{/if}
