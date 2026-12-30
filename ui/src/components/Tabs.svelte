<script lang="ts">
  import { MAIN_SECTIONS, OTHER_SECTIONS, type Section } from "../lib/sections";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Icon from "./Icon.svelte";

  /** Navigation of a phone, within reach of the thumb. */
  interface Props {
    section: Section;
    onchoose: (section: Section) => void;
    /** Asks what to add. */
    onadd: () => void;
  }

  let { section, onchoose, onadd }: Props = $props();

  const isOther = $derived(OTHER_SECTIONS.some((key) => key === section));
  let choosing = $state(false);
  const current = (isCurrent: boolean) => (isCurrent ? "page" : undefined);
</script>

<nav class="tabs" aria-label={t().nav.label}>
  {#each MAIN_SECTIONS as key (key)}
    {#if key === "analysis"}
      <!-- In the middle. -->
      <button
        class="primary add"
        aria-haspopup="dialog"
        aria-label={t().actions.add}
        onclick={onadd}
      >
        <Icon name="add" />
      </button>
    {/if}
    <button
      aria-current={current(section === key)}
      onclick={() => {
        onchoose(key);
      }}
    >
      <Icon name={key} />
      {t().nav[key]}
    </button>
  {/each}
  <button
    aria-haspopup="dialog"
    aria-current={current(isOther)}
    onclick={() => (choosing = true)}
  >
    <Icon name="more" />
    {t().nav.more}
  </button>
</nav>

{#if choosing}
  <FormDialog
    title={t().nav.others}
    cancelLabel={t().actions.close}
    submitLabel={null}
    submit={() => undefined}
    onclose={() => (choosing = false)}
  >
    <ul class="results sections">
      {#each OTHER_SECTIONS as key (key)}
        <li>
          <button
            type="button"
            aria-current={current(section === key)}
            onclick={() => {
              choosing = false;
              onchoose(key);
            }}
          >
            <Icon name={key} />
            {t().nav[key]}
          </button>
        </li>
      {/each}
    </ul>
  </FormDialog>
{/if}
