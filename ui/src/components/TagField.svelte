<script lang="ts">
  import { tick } from "svelte";

  import { isolated } from "../lib/format";
  import { entities, errorText, t } from "../lib/state.svelte";
  import type { TagDraft } from "../lib/drafts.svelte";
  import { folded } from "../lib/tags";
  import Icon from "./Icon.svelte";

  /** The tags of a record: those there are, and new ones by typing their names. */
  interface Props {
    draft: TagDraft;
  }

  let { draft }: Props = $props();

  /** More are found by typing. */
  const SHOWN = 20;

  const id = $props.id();
  const texts = $derived(t().tags);
  let isOpen = $state(false);
  /** The option that the arrow keys are on. */
  let active = $state(-1);
  let error = $state.raw<unknown>(null);
  /** What a screen reader could not notice by itself. */
  let said = $state("");
  let input: HTMLInputElement;
  let opener: HTMLButtonElement;
  let chips = $state<HTMLElement>();

  const matches = $derived.by(() => {
    if (!isOpen) return [];
    const typed = folded(draft.text.trim());
    return entities.tags.filter(
      ({ id, name }) =>
        !draft.chosen.some((tag) => tag.id === id) &&
        folded(name).includes(typed),
    );
  });
  const options = $derived([
    ...matches.slice(0, SHOWN).map((tag) => ({
      key: tag.id,
      label: isolated(tag.name),
      choose: () => {
        draft.choose(tag);
      },
    })),
    ...(isOpen && draft.isNew(draft.text)
      ? [
          {
            key: "new",
            label: texts.create(isolated(draft.text.trim())),
            choose: () => {
              draft.add();
            },
          },
        ]
      : []),
  ]);
  const current = $derived(options[active]);

  function show(isShown: boolean) {
    isOpen = isShown;
    active = -1;
  }

  function choose(action: () => void) {
    const before = draft.chosen.length;
    error = null;
    try {
      action();
    } catch (cause) {
      error = cause;
      return;
    }
    show(false);
    const last = draft.chosen.at(-1);
    said =
      draft.chosen.length > before && last
        ? texts.added(isolated(last.name))
        : "";
  }

  async function remove(tag: { id: string; name: string }, index: number) {
    draft.remove(tag.id);
    said = texts.removed(isolated(tag.name));
    await tick();
    // Its button is gone. The field itself would open the keyboard of a phone.
    const buttons = chips?.querySelectorAll("button") ?? [];
    (buttons[Math.min(index, buttons.length - 1)] ?? opener).focus();
  }

  function onkeydown(event: KeyboardEvent) {
    // It chooses among the characters that a keyboard proposes.
    if (event.isComposing) return;
    const count = options.length;
    switch (event.key) {
      case "ArrowDown":
      case "ArrowUp": {
        const isDown = event.key === "ArrowDown";
        if (!isOpen) show(true);
        else if (count > 0)
          active = isDown
            ? (active + 1) % count
            : (Math.max(active, 0) + count - 1) % count;
        break;
      }
      case "Enter":
        // Without any text, it saves the form like in other fields.
        if (current) choose(current.choose);
        else if (draft.text.trim() !== "")
          choose(() => {
            draft.add();
          });
        else return;
        break;
      case "Escape":
        if (!isOpen) return;
        show(false);
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  /** For the buttons of the field: Escape would otherwise leave the form. */
  function onbuttonkeydown(event: KeyboardEvent) {
    const isArrow = event.key === "ArrowDown" || event.key === "ArrowUp";
    if (isArrow) input.focus();
    if (isArrow || event.key === "Escape") onkeydown(event);
  }

  function reveal(option: HTMLElement) {
    if (option.ariaSelected === "true")
      option.scrollIntoView({ block: "nearest" });
  }
</script>

<div class="tag-field">
  <label for="{id}-input">{t().optional(texts.title)}</label>
  {#if draft.chosen.length > 0}
    <ul class="chips" aria-label={texts.title} bind:this={chips}>
      {#each draft.chosen as tag, index (tag.id)}
        <li>
          <span>{isolated(tag.name)}</span>
          <button
            type="button"
            aria-label={texts.remove(isolated(tag.name))}
            onkeydown={onbuttonkeydown}
            onclick={() => remove(tag, index)}
          >
            ×
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="entry">
    <input
      id="{id}-input"
      role="combobox"
      aria-autocomplete="list"
      aria-expanded={isOpen}
      aria-controls="{id}-list"
      aria-activedescendant={current ? `${id}-${current.key}` : undefined}
      aria-describedby="{id}-hint"
      autocomplete="off"
      enterkeyhint="enter"
      bind:value={draft.text}
      bind:this={input}
      oninput={() => {
        error = null;
        show(draft.text.trim() !== "");
      }}
      {onkeydown}
    />
    <button
      type="button"
      aria-label={texts.choose}
      aria-expanded={isOpen}
      aria-controls="{id}-list"
      bind:this={opener}
      onkeydown={onbuttonkeydown}
      onclick={() => {
        show(!isOpen);
      }}
    >
      <Icon name="unfold" />
    </button>
  </div>
  <!-- The field keeps the focus, and a phone its keyboard. -->
  <div
    id="{id}-list"
    class="options"
    role="listbox"
    aria-label={texts.choose}
    tabindex="-1"
    hidden={options.length === 0}
    onmousedown={(event) => {
      event.preventDefault();
    }}
  >
    {#each options as { key, label, choose: action }, index (key)}
      <button
        type="button"
        id="{id}-{key}"
        role="option"
        tabindex="-1"
        aria-selected={index === active}
        {@attach reveal}
        onclick={() => {
          choose(action);
        }}
      >
        {label}
      </button>
    {/each}
  </div>
  <p id="{id}-hint" class="hint">
    {matches.length > SHOWN
      ? texts.more(matches.length - SHOWN)
      : isOpen && options.length === 0
        ? texts.nothing
        : texts.hint}
  </p>
  <p class="spoken" role="status">
    {isOpen ? texts.found(options.length) : said}
  </p>
  {#if error !== null}
    <p class="error" role="alert">{errorText(error)}</p>
  {/if}
</div>
