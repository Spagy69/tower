<script lang="ts">
  // What keeps the network from working, one banner per cause (docs/gui/design.md, *Banners*).
  import Banner from "../../lib/components/Banner.svelte";
  import { fill, t } from "../../lib/i18n/index.svelte";
  import { live } from "../../lib/live.svelte";

  const g = $derived(live.gateway);
  const l = $derived(live.link);
  const b = $derived(live.broker);
</script>

<div class="banners">
  {#if live.app?.simulated}
    <Banner title={t().banners.simulatedTitle}>{t().banners.simulatedBody}</Banner>
  {/if}
  {#if g.state === "searching"}
    <Banner title={t().banners.notFoundTitle}>{fill(t().banners.notFoundBody, { reason: g.reason })}</Banner>
  {:else if g.state === "busy"}
    <Banner kind="warning" title={t().banners.busyTitle}>{fill(t().banners.busyBody, { error: g.error })}</Banner>
  {:else if g.state === "refused"}
    <Banner kind="error" title={t().banners.refusedTitle}>{fill(t().banners.refusedBody, { reason: g.reason })}</Banner>
  {:else if g.state === "lost"}
    <Banner kind="error" title={t().banners.lostTitle}>{fill(t().banners.lostBody, { error: g.error })}</Banner>
  {:else if g.state === "running" && live.status?.state === "degraded"}
    <Banner kind="warning" title={t().banners.degradedTitle}>{t().banners.degradedBody}</Banner>
  {/if}
  {#if b.state === "error"}
    <Banner kind="error" title={t().banners.brokerTitle}>{b.message}</Banner>
  {/if}
  {#if l.state === "schema_mismatch"}
    <Banner kind="error" title={t().banners.mismatchTitle}>
      {fill(t().banners.mismatchBody, { theirs: l.theirs, ours: l.ours })}
    </Banner>
  {:else if l.state === "failed" || (l.state === "connecting" && l.error)}
    <Banner kind="warning" title={t().banners.linkTitle}>
      {fill(t().banners.linkBody, { target: l.target, error: l.error ?? "" })}
    </Banner>
  {/if}
</div>

<style>
  .banners {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .banners:empty {
    display: none;
  }
</style>
