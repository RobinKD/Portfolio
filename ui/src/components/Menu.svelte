<script lang="ts">
  import { type Section, SECTIONS } from "../lib/sections";
  import { t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /** Navigation of a computer, on the left. */
  interface Props {
    /** The name of the application. */
    name: string;
    section: Section;
    onchoose: (section: Section) => void;
  }

  let { name, section, onchoose }: Props = $props();
</script>

<div class="menu">
  <strong>{name}</strong>
  <nav aria-label={t().nav.label}>
    {#each SECTIONS as key (key)}
      <button
        aria-current={section === key ? "page" : undefined}
        onclick={() => {
          onchoose(key);
        }}
      >
        <Icon name={key} />
        {t().nav[key]}
      </button>
    {/each}
  </nav>
</div>
