<script lang="ts">
  import { tick } from "svelte";

  import { api, type Tag, type TagUse } from "../lib/api";
  import { isolated } from "../lib/format";
  import { entities, errorText, reload, t } from "../lib/state.svelte";
  import { sameNamed } from "../lib/tags";
  import Choice from "./Choice.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Pages from "./Pages.svelte";
  import RowActions from "./RowActions.svelte";

  /** All tags: the only place that changes them for everything that has them. */
  const texts = $derived(t().tags);
  let renaming = $state<Tag | null>(null);
  let joining = $state<{ from: TagUse; into: string } | null>(null);
  let deleting = $state.raw<TagUse | null>(null);
  let error = $state.raw<unknown>(null);
  /** A second press would join again. */
  let busy = $state(false);
  let box: HTMLElement;

  const uses = (tag: TagUse) =>
    texts.uses(tag.assets, tag.transactions, tag.incomes);
  const others = $derived(
    entities.tags.filter(({ id }) => id !== joining?.from.id),
  );

  /** What opened a dialog, or the button itself, can be gone: the keyboard stays here. */
  async function keepFocus() {
    await tick();
    if (document.activeElement === document.body)
      box.focus({ preventScroll: true });
  }

  async function rename() {
    if (!renaming) return;
    await api.saveTag($state.snapshot(renaming), false);
    await reload();
    renaming = null;
  }

  async function join() {
    if (!joining) return;
    const { from, into } = joining;
    // If only the refresh failed, there is nothing left to join.
    if (entities.tags.some(({ id }) => id === from.id))
      await api.joinTags(from.id, into);
    await reload();
    joining = null;
    await keepFocus();
  }

  async function joinSame([kept, ...same]: Tag[]) {
    if (!kept) return;
    busy = true;
    error = null;
    try {
      for (const { id } of same) await api.joinTags(id, kept.id);
    } catch (cause) {
      error = cause;
    }
    try {
      await reload();
    } catch (cause) {
      error ??= cause;
    }
    busy = false;
    await keepFocus();
  }
</script>

<section aria-labelledby="tags-title" tabindex="-1" bind:this={box}>
  <h2 id="tags-title">{texts.title}</h2>
  <p>{texts.explained}</p>
  {#each sameNamed() as same (same[0]?.id)}
    {const name = $derived(isolated(same[0]?.name ?? ""))}
    <div class="update">
      <p>{texts.same(name, same.length)}</p>
      <button disabled={busy} onclick={() => joinSame(same)}>
        {texts.joinSame(name)}
      </button>
    </div>
  {/each}
  {#if error !== null}<p class="error" role="alert">{errorText(error)}</p>{/if}
  {#if entities.tags.length === 0}
    <p class="empty">{texts.empty}</p>
  {:else}
    <Pages items={entities.tags} size={20}>
      {#snippet children(shown: TagUse[])}
        <table aria-labelledby="tags-title">
          <tbody>
            {#each shown as tag (tag.id)}
              {const name = $derived(isolated(tag.name))}
              <tr>
                <th scope="row">{name}</th>
                <td>{uses(tag)}</td>
                <td class="row-actions">
                  {#if entities.tags.length > 1}
                    <button
                      aria-label={t().actions.of(texts.join, name)}
                      onclick={() => {
                        const into = entities.tags.find(
                          ({ id }) => id !== tag.id,
                        );
                        joining = { from: tag, into: into?.id ?? "" };
                      }}
                    >
                      {texts.join}
                    </button>
                  {/if}
                  <RowActions
                    {name}
                    editLabel={texts.rename}
                    onedit={() => (renaming = { id: tag.id, name: tag.name })}
                    ondelete={() => (deleting = tag)}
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

{#if renaming}
  <FormDialog
    title={texts.renameTitle}
    submit={rename}
    onclose={() => (renaming = null)}
  >
    <label>
      {t().fields.name}
      <input bind:value={renaming.name} required autocomplete="off" />
    </label>
  </FormDialog>
{/if}
{#if joining}
  {const from = $derived(isolated(joining.from.name))}
  {const into = $derived(others.find(({ id }) => id === joining?.into))}
  <FormDialog
    title={texts.joinTitle(from)}
    submitLabel={texts.joinConfirm}
    danger
    submit={join}
    onclose={() => (joining = null)}
  >
    <Choice
      label={texts.joinWith}
      bind:value={joining.into}
      options={others.map(({ id, name }) => ({
        value: id,
        label: isolated(name),
      }))}
    />
    <p>{texts.joinText(from, isolated(into?.name ?? ""))}</p>
  </FormDialog>
{/if}
{#if deleting}
  {const tag = $derived(deleting)}
  {const isUsed = $derived(tag.assets + tag.transactions + tag.incomes > 0)}
  <DeleteDialog
    title={texts.delete}
    text={isUsed
      ? texts.deleteText(isolated(tag.name), uses(tag))
      : texts.deleteUnused(isolated(tag.name))}
    remove={() => api.deleteTag(tag.id)}
    onclose={() => {
      deleting = null;
      void keepFocus();
    }}
  />
{/if}
