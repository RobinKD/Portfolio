<script lang="ts" generics="T extends { date: string }">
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
  }

  let { title, addLabel, empty, items, text, onadd, onedit, remove }: Props =
    $props();

  let deleting = $state.raw<T | null>(null);

  const describe = (item: T) => `${dateText(item.date)}, ${text(item)}`;
</script>

<section>
  <header>
    <h2>{title}</h2>
    <button class="primary" onclick={onadd}>{addLabel}</button>
  </header>
  {#if items.length === 0}
    <p class="empty">{empty}</p>
  {:else}
    <Pages items={items.toReversed()}>
      {#snippet children(shown: T[])}
        <table aria-label={title}>
          <tbody>
            {#each shown as item (item.date)}
              <tr>
                <th scope="row">{dateText(item.date)}</th>
                <td>{text(item)}</td>
                <td class="row-actions">
                  <RowActions
                    name={describe(item)}
                    onedit={() => {
                      onedit(item);
                    }}
                    ondelete={() => (deleting = item)}
                  />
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
    text={describe(item)}
    remove={() => remove(item)}
    onclose={() => (deleting = null)}
  />
{/if}
