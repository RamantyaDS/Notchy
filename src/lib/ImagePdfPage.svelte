<script lang="ts">
  // Image to PDF page inside the dynamic island (notch): pick or drop images,
  // drag thumbnails to reorder pages, then save one PDF. 100% offline.
  import { onDestroy } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { getLocale, subscribeLocale, t } from "./i18n";
  import type { ImagePdfStore } from "./imagePdf.svelte";
  import { defaultPdfFilename, progressLabel, progressPercent } from "./imagePdf";

  let { pdf, dragging = false }: { pdf: ImagePdfStore; dragging?: boolean } = $props();

  let currentLang = $state(getLocale());
  $effect(() => subscribeLocale((l) => (currentLang = l)));
  const tr = (key: string, params?: Record<string, string | number>) => {
    void currentLang;
    return t(key, params);
  };

  // Reordering uses pointer events instead of HTML5 drag and drop: Tauri's
  // native file-drop handler on Windows swallows HTML5 drag events, so
  // `draggable` cards never started a drag. Pointer events also let the strip
  // auto-scroll while a card is held near either edge.
  const DRAG_THRESHOLD = 5;
  const AUTO_SCROLL_EDGE = 30;
  const AUTO_SCROLL_MAX_STEP = 12;

  let dragIndex = $state<number | null>(null);
  let dragOverIndex = $state<number | null>(null);
  let hoverIndex = $state<number | null>(null);
  let strip = $state<HTMLElement>();

  let pendingDragIndex: number | null = null;
  let dragPointerId: number | null = null;
  let dragCaptureEl: HTMLElement | null = null;
  let dragStartX = 0;
  let dragStartY = 0;
  let lastPointerX = 0;
  let dragActive = false;
  let autoScrollFrame = 0;

  const count = $derived(pdf.images.length);
  const percent = $derived(progressPercent(pdf.progress));
  const progressText = $derived.by(() => {
    const p = pdf.progress;
    if (!p) return "";
    const label = progressLabel(p.phase, p.file);
    return label ? tr(label.key, label.params) : "";
  });
  const suggestedName = $derived(defaultPdfFilename(pdf.settings, pdf.images[0]?.name ?? null));
  const infoImage = $derived(count ? (pdf.images[hoverIndex ?? 0] ?? pdf.images[0]) : null);

  const pageSizeLabel = $derived(
    { A4: tr("s.imagePdfA4"), A3: tr("s.imagePdfA3"), Letter: tr("s.imagePdfLetter"), original: tr("s.imagePdfOriginal") }[
      pdf.settings.pageSize
    ] ?? pdf.settings.pageSize,
  );
  const orientationLabel = $derived(
    { auto: tr("s.imagePdfAuto"), portrait: tr("s.imagePdfPortrait"), landscape: tr("s.imagePdfLandscape") }[
      pdf.settings.orientation
    ] ?? pdf.settings.orientation,
  );
  const scalingLabel = $derived(
    { contain: tr("s.imagePdfContain"), cover: tr("s.imagePdfCover"), stretch: tr("s.imagePdfStretch") }[
      pdf.settings.imageFit
    ] ?? pdf.settings.imageFit,
  );
  const qualityLabel = $derived(
    { high: tr("s.imagePdfHigh"), balanced: tr("s.imagePdfBalanced"), smaller: tr("s.imagePdfSmaller") }[
      pdf.settings.quality
    ] ?? pdf.settings.quality,
  );
  const summary = $derived(`${pageSizeLabel} · ${orientationLabel} · ${pdf.settings.margin} mm · ${qualityLabel}`);
  const summaryTitle = $derived(
    `${tr("pdf.pageSizeSummary")}: ${pageSizeLabel} · ${tr("pdf.orientationSummary")}: ${orientationLabel} · ` +
      `${tr("pdf.scalingSummary")}: ${scalingLabel} · ${tr("pdf.marginSummary")}: ${pdf.settings.margin} mm · ` +
      `${tr("pdf.qualitySummary")}: ${qualityLabel} · ${tr("pdf.filenameSummary")}: ${suggestedName}`,
  );

  function clearAll() {
    stopDrag();
    hoverIndex = null;
    pdf.clearAll();
  }

  function removeAt(index: number) {
    if (hoverIndex !== null && hoverIndex >= index) hoverIndex = hoverIndex === index ? null : hoverIndex - 1;
    pdf.removeAt(index);
  }

  function cardIndexAt(clientX: number): number | null {
    const cards = strip?.querySelectorAll<HTMLElement>(".card");
    if (!cards?.length) return null;
    let best = 0;
    let bestDist = Infinity;
    cards.forEach((card, i) => {
      const rect = card.getBoundingClientRect();
      const dist = Math.abs(clientX - (rect.left + rect.width / 2));
      if (dist < bestDist) {
        bestDist = dist;
        best = i;
      }
    });
    return best;
  }

  function autoScroll() {
    autoScrollFrame = 0;
    if (!dragActive || !strip) return;
    const rect = strip.getBoundingClientRect();
    let step = 0;
    if (lastPointerX < rect.left + AUTO_SCROLL_EDGE) {
      step = -Math.ceil((rect.left + AUTO_SCROLL_EDGE - lastPointerX) / 3);
    } else if (lastPointerX > rect.right - AUTO_SCROLL_EDGE) {
      step = Math.ceil((lastPointerX - (rect.right - AUTO_SCROLL_EDGE)) / 3);
    }
    if (step) {
      step = Math.max(-AUTO_SCROLL_MAX_STEP, Math.min(AUTO_SCROLL_MAX_STEP, step));
      const before = strip.scrollLeft;
      strip.scrollLeft = before + step;
      if (strip.scrollLeft !== before) dragOverIndex = cardIndexAt(lastPointerX);
    }
    autoScrollFrame = requestAnimationFrame(autoScroll);
  }

  function onPointerMove(e: PointerEvent) {
    if (dragPointerId === null || e.pointerId !== dragPointerId) return;
    lastPointerX = e.clientX;
    if (!dragActive) {
      if (pendingDragIndex === null) return;
      if (Math.hypot(e.clientX - dragStartX, e.clientY - dragStartY) < DRAG_THRESHOLD) return;
      dragActive = true;
      dragIndex = pendingDragIndex;
      dragOverIndex = pendingDragIndex;
      hoverIndex = null;
    }
    e.preventDefault();
    dragOverIndex = cardIndexAt(lastPointerX);
    if (!autoScrollFrame) autoScrollFrame = requestAnimationFrame(autoScroll);
  }

  function onPointerUp(e: PointerEvent) {
    if (dragPointerId === null || e.pointerId !== dragPointerId) return;
    const wasActive = dragActive;
    const from = dragIndex;
    const to = dragOverIndex;
    stopDrag();
    if (wasActive && from !== null && to !== null && from !== to) {
      pdf.reorder(from, to);
      hoverIndex = to;
    }
  }

  function onPointerCancel(e: PointerEvent) {
    if (dragPointerId === null || e.pointerId !== dragPointerId) return;
    stopDrag();
  }

  function stopDrag() {
    dragActive = false;
    pendingDragIndex = null;
    if (dragCaptureEl && dragPointerId !== null) {
      try {
        dragCaptureEl.releasePointerCapture(dragPointerId);
      } catch {
        // Already released (e.g. after pointerup).
      }
    }
    dragCaptureEl = null;
    dragPointerId = null;
    if (autoScrollFrame) {
      cancelAnimationFrame(autoScrollFrame);
      autoScrollFrame = 0;
    }
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", onPointerUp);
    window.removeEventListener("pointercancel", onPointerCancel);
    dragIndex = null;
    dragOverIndex = null;
  }

  function onCardPointerDown(e: PointerEvent, index: number) {
    if (e.button !== 0 || pdf.converting || pdf.adding) return;
    if ((e.target as HTMLElement).closest("button")) return;
    stopDrag();
    pendingDragIndex = index;
    dragPointerId = e.pointerId;
    dragStartX = e.clientX;
    dragStartY = e.clientY;
    lastPointerX = e.clientX;
    const captureEl = e.currentTarget as HTMLElement;
    try {
      captureEl.setPointerCapture(e.pointerId);
      dragCaptureEl = captureEl;
    } catch {
      dragCaptureEl = null;
    }
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
  }

  function scrollStrip(event: WheelEvent) {
    if (!strip) return;
    const raw = Math.abs(event.deltaY) > Math.abs(event.deltaX) ? event.deltaY : event.deltaX;
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? strip.clientWidth : 1;
    const delta = raw * scale;
    if (!delta) return;
    const max = strip.scrollWidth - strip.clientWidth;
    if (max <= 0) return;
    const next = Math.min(max, Math.max(0, strip.scrollLeft + delta));
    if (next === strip.scrollLeft) return;
    event.preventDefault();
    event.stopPropagation();
    strip.scrollLeft = next;
  }

  onDestroy(() => {
    if (dragPointerId !== null) stopDrag();
  });

  // When new images are appended past the visible area, bring them into view.
  let lastCount = -1;
  $effect(() => {
    const n = pdf.images.length;
    if (lastCount >= 0 && n > lastCount) {
      requestAnimationFrame(() => {
        if (strip) strip.scrollLeft = strip.scrollWidth;
      });
    }
    lastCount = n;
  });
</script>

<div class="page" class:dragging>
  <div class="side">
    <div class="top">
      <span class="badge">
        <svg viewBox="0 0 24 24"><path d="M4 5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 15l4.5-4.5 4 4 2.5-2.5L20 17M9 8.5h.01" /></svg>
      </span>
      <strong class="title">{tr("pdf.title")}</strong>
      <small class="count">{count ? tr("pdf.imageCount", { n: count }) : tr("pdf.empty")}</small>
      {#if count}
        <button
          class="clear"
          onclick={clearAll}
          disabled={pdf.converting}
          title={tr("pdf.clear")}
          aria-label={tr("pdf.clear")}
        >
          <svg viewBox="0 0 24 24"><path d="M4 7h16M9 7V4h6v3M7 7l1 13h8l1-13M10 11v6M14 11v6" /></svg>
        </button>
      {/if}
    </div>

    <div class="summary" title={summaryTitle}>{summary}</div>

    <div class="actions">
      <button
        class="pill add"
        onclick={() => pdf.pickImages()}
        disabled={pdf.adding || pdf.converting}
        title={tr("pdf.add")}
      >
        {#if pdf.adding}
          <span class="spinner"></span>
        {:else}
          <svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" /></svg>
        {/if}
        {tr("pdf.addShort")}
      </button>
      <button
        class="pill primary"
        class:busy={pdf.converting}
        onclick={() => pdf.convert()}
        disabled={!count || pdf.converting || pdf.adding}
        title={`${tr("pdf.convert")} · ${suggestedName}`}
      >
        {#if pdf.converting}
          <span class="spinner"></span>{percent}%
        {:else}
          <svg viewBox="0 0 24 24"><path d="M12 3v12M7 10l5 5 5-5M4 20h16" /></svg>
          {tr("pdf.saveShort")}
        {/if}
      </button>
      <button
        class="icon"
        onclick={() => pdf.openSettings()}
        title={tr("pdf.changeSettings")}
        aria-label={tr("pdf.changeSettings")}
      >
        <svg viewBox="0 0 24 24"><path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>
      </button>
    </div>

    <div class="status" class:err={!!pdf.error} class:ok={!!pdf.saved && !pdf.error && !pdf.converting}>
      {#if pdf.converting}
        <span class="bar"><span style:width={`${percent}%`}></span></span>
        <span class="msg" title={progressText}>{progressText || tr("pdf.converting")}</span>
      {:else if pdf.error}
        <span class="msg" title={pdf.error}>{pdf.error}</span>
      {:else if pdf.saved}
        <span class="msg ok-msg" title={pdf.saved.outputPath}>✓ {tr("pdf.saved")}</span>
        <button class="link" onclick={() => pdf.showInFolder()} title={tr("pdf.showInFolder")}>{tr("pdf.reveal")}</button>
      {:else if pdf.skipped.length}
        <span class="msg warn-msg" title={pdf.skipped.join("\n")}>{tr("pdf.skipped", { n: pdf.skipped.length })}</span>
        <button class="link" onclick={() => pdf.clearSkipped()} aria-label={tr("pdf.clear")}>×</button>
      {:else}
        <span class="msg muted" title={tr("pdf.offline")}>{tr("pdf.offline")}</span>
      {/if}
    </div>
  </div>

  <div class="right">
    {#if !count}
      <button
        class="empty"
        onclick={() => pdf.pickImages()}
        disabled={pdf.adding || pdf.converting}
        title={tr("pdf.dropHint")}
      >
        <span class="empty-icon">
          <svg viewBox="0 0 24 24"><path d="M12 16V4M7 9l5-5 5 5M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3" /></svg>
        </span>
        <span class="empty-text">
          <strong>{tr("pdf.drop")}</strong>
          <small>{tr("pdf.formats")}</small>
        </span>
      </button>
    {:else}
      <ul
        class="strip scroll"
        class:reordering={dragIndex !== null}
        bind:this={strip}
        onwheel={scrollStrip}
        onpointerleave={() => {
          if (dragIndex === null) hoverIndex = null;
        }}
        aria-label={tr("pdf.title")}
      >
        {#each pdf.images as image, index (image.path)}
          <li
            class="card"
            class:dragging={dragIndex === index}
            class:over={dragOverIndex === index && dragIndex !== index}
            onpointerdown={(e) => onCardPointerDown(e, index)}
            onpointerenter={() => {
              if (dragIndex === null) hoverIndex = index;
            }}
            title={`${image.name} · ${image.width} × ${image.height} px · ${image.format.toUpperCase()}`}
          >
            <span class="pic">
              <img src={convertFileSrc(image.path)} alt={image.name} draggable="false" loading="lazy" />
            </span>
            <span class="num">{index + 1}</span>
            <button
              class="rm"
              onclick={(e) => {
                e.stopPropagation();
                removeAt(index);
              }}
              disabled={pdf.converting}
              title={tr("pdf.remove")}
              aria-label={`${tr("pdf.remove")}: ${image.name}`}
            >
              ×
            </button>
          </li>
        {/each}
        <li class="more-li">
          <button
            class="more"
            onclick={() => pdf.pickImages()}
            disabled={pdf.adding || pdf.converting}
            title={tr("pdf.add")}
            aria-label={tr("pdf.add")}
          >
            <svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" /></svg>
          </button>
        </li>
      </ul>
      {#if infoImage}
        <div class="info" title={`${infoImage.name} · ${infoImage.width} × ${infoImage.height} px`}>
          <span class="name">{infoImage.name}</span>
          <span class="dims">{infoImage.width} × {infoImage.height} px · {infoImage.format.toUpperCase()}</span>
        </div>
      {/if}
    {/if}
  </div>

  {#if dragging}
    <div class="drop-overlay">
      <svg viewBox="0 0 24 24"><path d="M12 16V4M7 9l5-5 5 5M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3" /></svg>
      <strong>{tr("pdf.dropActive")}</strong>
    </div>
  {/if}
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 2px 40px 0;
    box-sizing: border-box;
  }
  .side {
    flex: none;
    width: 216px;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 22px;
    min-width: 0;
  }
  .badge {
    flex: none;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: rgba(251, 113, 133, 0.18);
    color: #fda4af;
  }
  .badge svg {
    width: 13px;
    height: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .title {
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
  }
  .count {
    margin-left: auto;
    font-size: 10px;
    color: rgba(255, 255, 255, 0.5);
    white-space: nowrap;
  }
  .clear {
    flex: none;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: rgba(255, 255, 255, 0.42);
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }
  .clear svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .clear:hover:not(:disabled) {
    background: rgba(248, 113, 113, 0.2);
    color: #f87171;
  }
  .clear:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .summary {
    margin-top: 3px;
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.55);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: 6px;
  }
  button {
    font: inherit;
    color: #fff;
    cursor: pointer;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    height: 24px;
    padding: 0 8px;
    border: 0;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 11px;
    font-weight: 500;
    white-space: nowrap;
    transition: background 0.15s;
  }
  .pill svg,
  .icon svg,
  .more svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.1;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pill:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.2);
  }
  .pill.primary {
    background: #fb7185;
    font-weight: 600;
  }
  .pill.primary:hover:not(:disabled) {
    background: #fda4af;
  }
  .pill.primary.busy:disabled {
    opacity: 0.92;
    cursor: default;
  }
  .pill:disabled {
    opacity: 0.38;
    cursor: default;
  }
  .icon {
    flex: none;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.72);
    transition:
      background 0.15s,
      color 0.15s;
  }
  .icon:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.18);
    color: #fff;
  }
  .icon:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 14px;
    margin-top: 4px;
    min-width: 0;
    font-size: 10px;
    color: rgba(255, 255, 255, 0.5);
  }
  .msg {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status.err {
    color: #f87171;
  }
  .status.ok .msg {
    color: #34d399;
  }
  .status .muted {
    color: rgba(255, 255, 255, 0.36);
  }
  .status .warn-msg {
    color: #fbbf24;
  }
  .bar {
    flex: none;
    width: 42px;
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.14);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: #fb7185;
    transition: width 0.18s ease;
  }
  .link {
    flex: none;
    border: 0;
    padding: 0;
    background: none;
    color: #fda4af;
    font-size: 10px;
    font-weight: 600;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .right {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 4px;
  }
  .empty {
    width: 100%;
    height: 86px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 0 12px;
    box-sizing: border-box;
    border: 1.5px dashed rgba(255, 255, 255, 0.18);
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.03);
    cursor: pointer;
    transition:
      border-color 0.15s,
      background 0.15s;
  }
  .empty:hover:not(:disabled) {
    border-color: rgba(251, 113, 133, 0.6);
    background: rgba(251, 113, 133, 0.07);
  }
  .empty:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .empty-icon {
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: rgba(251, 113, 133, 0.16);
    color: #fda4af;
  }
  .empty-icon svg {
    width: 19px;
    height: 19px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .empty-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    text-align: left;
  }
  .empty-text strong {
    font-size: 12px;
    font-weight: 600;
  }
  .empty-text small {
    font-size: 10px;
    letter-spacing: 0.02em;
    color: rgba(255, 255, 255, 0.45);
  }
  .strip {
    width: 100%;
    margin: 0;
    padding: 0 0 6px;
    box-sizing: border-box;
    list-style: none;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    overflow-y: hidden;
    overflow-anchor: none;
    overscroll-behavior-x: contain;
  }
  .strip.reordering {
    cursor: grabbing;
  }
  .strip::-webkit-scrollbar {
    height: 5px;
  }
  .strip::-webkit-scrollbar-track {
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.07);
  }
  .strip::-webkit-scrollbar-thumb {
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.32);
  }
  .strip::-webkit-scrollbar-thumb:hover {
    background: rgba(251, 113, 133, 0.75);
  }
  .card {
    position: relative;
    flex: none;
    width: 62px;
    height: 74px;
    padding: 3px;
    box-sizing: border-box;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.09);
    box-shadow: inset 0 0 0 0.5px rgba(255, 255, 255, 0.08);
    cursor: grab;
    touch-action: none;
    transition:
      background 0.12s,
      box-shadow 0.12s,
      opacity 0.12s;
    user-select: none;
  }
  .card:hover {
    background: rgba(255, 255, 255, 0.15);
  }
  .card.dragging {
    opacity: 0.4;
    cursor: grabbing;
  }
  .card.over {
    box-shadow: inset 0 0 0 1.5px #fb7185;
    background: rgba(251, 113, 133, 0.18);
  }
  .pic {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    border-radius: 7px;
    overflow: hidden;
    background:
      repeating-conic-gradient(rgba(255, 255, 255, 0.045) 0% 25%, transparent 0% 50%) 50% / 10px 10px,
      #1b1b1e;
  }
  .pic img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    pointer-events: none;
  }
  .num {
    position: absolute;
    left: 5px;
    bottom: 5px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    box-sizing: border-box;
    display: grid;
    place-items: center;
    border-radius: 7px;
    background: rgba(0, 0, 0, 0.62);
    font-size: 9px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    line-height: 1;
  }
  .rm {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 15px;
    height: 15px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.62);
    color: rgba(255, 255, 255, 0.8);
    font-size: 11px;
    line-height: 1;
    display: grid;
    place-items: center;
    cursor: pointer;
    opacity: 0;
    transition:
      opacity 0.12s,
      background 0.12s;
  }
  .card:hover .rm,
  .rm:focus-visible {
    opacity: 1;
  }
  .rm:hover:not(:disabled) {
    background: #f87171;
    color: #fff;
  }
  .rm:disabled {
    display: none;
  }
  .more-li {
    flex: none;
    display: flex;
    align-items: center;
  }
  .more {
    width: 30px;
    height: 52px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1.5px dashed rgba(255, 255, 255, 0.2);
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.03);
    color: rgba(255, 255, 255, 0.6);
    cursor: pointer;
    transition:
      border-color 0.15s,
      color 0.15s;
  }
  .more:hover:not(:disabled) {
    border-color: rgba(251, 113, 133, 0.6);
    color: #fda4af;
  }
  .more:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .info {
    display: flex;
    align-items: baseline;
    gap: 5px;
    min-width: 0;
    height: 13px;
    padding: 0 2px;
    font-size: 10px;
    line-height: 13px;
    color: rgba(255, 255, 255, 0.42);
    white-space: nowrap;
  }
  .info .name {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: rgba(255, 255, 255, 0.68);
  }
  .info .dims {
    flex: none;
    color: rgba(255, 255, 255, 0.4);
  }
  .drop-overlay {
    position: absolute;
    inset: 0 14px;
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    border: 1.5px dashed #fb7185;
    border-radius: 16px;
    background: rgba(14, 14, 16, 0.88);
    backdrop-filter: blur(4px);
    pointer-events: none;
  }
  .drop-overlay svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: #fda4af;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .drop-overlay strong {
    font-size: 12px;
    color: #ffe4e6;
  }
  .spinner {
    width: 10px;
    height: 10px;
    border: 1.7px solid rgba(255, 255, 255, 0.35);
    border-top-color: #fff;
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
