<script lang="ts">
  interface Props {
    /** Formatted gain, with its sign unless it rounds to zero. */
    text: string;
  }

  let { text }: Props = $props();

  const tone = $derived(
    /[-\u2212]/.test(text) ? "loss" : text.includes("+") ? "gain" : "",
  );
</script>

<span class={tone}>{text}</span>
