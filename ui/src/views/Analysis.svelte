<script lang="ts">
  import Allocation from "../components/Allocation.svelte";
  import Benchmark from "../components/Benchmark.svelte";
  import Fire from "../components/Fire.svelte";
  import Ranking from "../components/Ranking.svelte";
  import Streaks from "../components/Streaks.svelte";
  import { t } from "../lib/state.svelte";
</script>

<!-- One section for each analysis, in a component of its own. -->
<header><h1>{t().nav.analysis}</h1></header>
<Allocation />
<Ranking />
<Streaks />
<Benchmark />
<Fire />
