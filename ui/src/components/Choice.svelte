<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    value: T;
    options: readonly { value: T; label: string }[];
    onchange?: () => void;
  }

  let { label, value = $bindable(), options, onchange }: Props = $props();
</script>

<label>
  {label}
  <select bind:value {onchange}>
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
</label>
