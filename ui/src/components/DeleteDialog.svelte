<script lang="ts">
  import { tick } from "svelte";

  import type { BlockedSale, Change } from "../lib/api";
  import { blockersOf } from "../lib/blocked";
  import { reload, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import SalesDialog from "./SalesDialog.svelte";

  interface Props {
    title: string;
    label?: string;
    text: string;
    remove: () => Promise<unknown>;
    /** The same deletion, if sales can block it. */
    change?: Change | undefined;
    /** Called once it is deleted, before everything is read again. */
    onremoved?: (() => Promise<unknown>) | undefined;
    onclose: () => void;
  }

  let { title, label, text, remove, change, onremoved, onclose }: Props =
    $props();

  let blocked = $state.raw<{ change: Change; sales: BlockedSale[] } | null>(
    null,
  );
  /** If only the refresh fails, trying again must not delete again. */
  let isRemoved = false;

  async function submit() {
    if (isRemoved) return finish();
    try {
      await remove();
      isRemoved = true;
    } catch (error) {
      const blockers = change && (await blockersOf(change, error));
      if (!blockers) throw error;
      blocked = { change, sales: blockers.sales };
      return;
    }
    await finish();
  }

  async function finish() {
    await onremoved?.();
    await reload();
    blocked = null;
    // One after the other, so that the focus ends on what opened this dialog.
    await tick();
    onclose();
  }
</script>

<FormDialog
  {title}
  submitLabel={label ?? t().actions.delete}
  danger
  committed
  {submit}
  {onclose}
>
  <p>{text}</p>
</FormDialog>

{#if blocked}
  <SalesDialog
    {...blocked}
    onsaved={finish}
    onclose={(saved: boolean) => {
      blocked = null;
      if (saved) onclose();
    }}
  />
{/if}
