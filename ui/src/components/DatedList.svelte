<script lang="ts" generics="T extends { date: string }">
  import { tick } from "svelte";

  import type { Change } from "../lib/api";
  import { revealed } from "../lib/format";
  import { dateText, t } from "../lib/state.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import Pages from "./Pages.svelte";
  import RowActions from "./RowActions.svelte";

  /** Values identified by their day, from the newest. */
  interface Props {
    title: string;
    addLabel: string;
    empty: string;
    /** Sorted by date. */
    items: T[];
    text: (item: T) => string;
    onadd: () => void;
    onedit: (item: T) => void;
    remove: (item: T) => Promise<unknown>;
    /** The same deletion, if sales can block it. */
    change?: (item: T) => Change;
    /** Called once one is deleted. */
    onremoved?: () => Promise<unknown>;
    /** What to know before deleting one. */
    warning?: string;
    /** Most items to show at once. */
    size?: number;
    /** Items that are already deleted cannot be edited or deleted. */
    isGone?: (item: T) => boolean;
    /** Gives an item back to its source. */
    onrestore?: ((item: T) => void) | undefined;
  }

  let {
    title,
    addLabel,
    empty,
    items,
    text,
    onadd,
    onedit,
    remove,
    change,
    onremoved,
    warning = "",
    size,
    isGone = () => false,
    onrestore,
  }: Props = $props();

  let add: HTMLButtonElement;

  /** For the keyboard, when the button it was on is gone. */
  export function focus() {
    add.focus();
  }

  /** The button that opened the dialog is gone with its row: the keyboard stays in the list. */
  async function closeDialog() {
    deleting = null;
    await tick();
    if (document.activeElement === document.body) add.focus();
  }

  let deleting = $state.raw<T | null>(null);

  const describe = (item: T) => `${dateText(item.date)}, ${text(item)}`;
</script>

<section>
  <header>
    <h2>{title}</h2>
    <button class="primary" bind:this={add} onclick={onadd}>{addLabel}</button>
  </header>
  {#if items.length === 0}
    <p class="empty">{empty}</p>
  {:else}
    <Pages items={items.toReversed()} {...size && { size }}>
      {#snippet children(shown: T[])}
        <table aria-label={title}>
          <tbody>
            {#each shown as item (item.date)}
              <tr>
                <th scope="row">{dateText(item.date)}</th>
                <td>{text(item)}</td>
                <td class="row-actions">
                  {#if onrestore}
                    <button
                      aria-label={t().actions.of(
                        t().market.restore,
                        describe(item),
                      )}
                      onclick={() => {
                        onrestore(item);
                      }}
                    >
                      {t().market.restore}
                    </button>
                  {/if}
                  {#if !isGone(item)}
                    <RowActions
                      name={describe(item)}
                      onedit={() => {
                        onedit(item);
                      }}
                      ondelete={() => (deleting = item)}
                    />
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </Pages>
  {/if}
</section>

{#if deleting}
  {const item = $derived(deleting)}
  <DeleteDialog
    title={t().market.delete}
    text={revealed(() => describe(item)) + (warning && `. ${warning}`)}
    remove={() => remove(item)}
    change={change?.(item)}
    {onremoved}
    onclose={closeDialog}
  />
{/if}
