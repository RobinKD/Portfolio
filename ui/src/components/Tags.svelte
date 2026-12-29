<script lang="ts">
  import { tick } from "svelte";

  import { api, type Tag, type TagUse } from "../lib/api";
  import { isolated } from "../lib/format";
  import { entities, reload, t } from "../lib/state.svelte";
  import { sameNamed } from "../lib/tags";
  import Choice from "./Choice.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Pages from "./Pages.svelte";
  import RowActions from "./RowActions.svelte";

  /** All tags: the only place that changes them for everything that has them. */
  const texts = $derived(t().tags);
  let renaming = $state<Tag | null>(null);
  let joining = $state<{
    from: Tag[];
    into: string;
    /** Those of `from` that are still to join: a second try goes on from there. */
    left: string[];
    /** Whether they all have one name, so that there is nothing to choose. */
    isSame: boolean;
  } | null>(null);
  let deleting = $state.raw<TagUse | null>(null);
  let box: HTMLElement;

  const uses = (tag: TagUse) =>
    texts.uses(tag.assets, tag.transactions, tag.incomes);
  const others = $derived(
    entities.tags.filter(({ id }) => id !== joining?.from[0]?.id),
  );
  /** As it is now: a synchronisation can change it while a dialog is open. */
  const current = <T extends Tag>(tag: T): T | TagUse =>
    entities.tags.find(({ id }) => id === tag.id) ?? tag;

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
    for (const id of [...joining.left]) {
      await api.joinTags(id, joining.into);
      joining.left = joining.left.filter((other) => other !== id);
    }
    await reload();
    joining = null;
    await keepFocus();
  }

  function ask(from: Tag[], into: Tag | undefined, isSame: boolean) {
    const left = from.map(({ id }) => id);
    joining = { from, into: into?.id ?? "", left, isSame };
  }
</script>

<section aria-labelledby="tags-title" tabindex="-1" bind:this={box}>
  <h2 id="tags-title">{texts.title}</h2>
  <p>{texts.explained}</p>
  {#each sameNamed() as same (same[0]?.id)}
    {const name = $derived(isolated(same[0]?.name ?? ""))}
    <div class="update">
      <p>{texts.same(name, same.length)}</p>
      <button
        onclick={() => {
          ask(same.slice(1), same[0], true);
        }}
      >
        {texts.joinSame(name)}
      </button>
    </div>
  {/each}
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
                        ask([tag], into, false);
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
  {const { from, isSame } = $derived(joining)}
  {const name = $derived(isolated(from[0] ? current(from[0]).name : ""))}
  {const into = $derived(entities.tags.find(({ id }) => id === joining?.into))}
  {const kept = $derived(isolated(into?.name ?? ""))}
  <FormDialog
    title={isSame ? texts.joinSameTitle(kept) : texts.joinTitle(name)}
    submitLabel={texts.joinConfirm}
    danger
    submit={join}
    onclose={() => (joining = null)}
  >
    {#if !isSame}
      <Choice
        label={texts.joinWith}
        bind:value={joining.into}
        options={others.map(({ id, name }) => ({
          value: id,
          label: isolated(name),
        }))}
      />
    {/if}
    {#if into}
      <p>
        {isSame ? texts.joinSameText(kept) : texts.joinText(name, kept)}
      </p>
    {/if}
  </FormDialog>
{/if}
{#if deleting}
  {const tag = $derived(current(deleting))}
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
