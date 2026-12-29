<script lang="ts">
  import Allocation from "../components/Allocation.svelte";
  import Benchmark from "../components/Benchmark.svelte";
  import Fire from "../components/Fire.svelte";
  import Mood from "../components/Mood.svelte";
  import Ranking from "../components/Ranking.svelte";
  import Risks from "../components/Risks.svelte";
  import Streaks from "../components/Streaks.svelte";
  import { t } from "../lib/state.svelte";
</script>

<!-- One section for each analysis, in a component of its own. -->
<header><h1>{t().nav.analysis}</h1></header>
<Mood />
<Allocation />
<Ranking />
<Streaks />
<Benchmark />
<Risks />
<Fire />
