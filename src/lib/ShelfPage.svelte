<script lang="ts">
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { startDrag } from "@crabnebula/tauri-plugin-drag";
  import type { Shelf, ShelfItem } from "./productivity.svelte";
  import { t } from "./i18n";

  // dropTarget: which zone the dragged file is over ("shelf" or "share").
  let { shelf, dropping, dropTarget = null }: { shelf: Shelf; dropping: boolean; dropTarget?: string | null } = $props();

  const IMAGE = /\.(png|jpe?g|gif|webp|bmp)$/i;
  const ext = (name: string) => (name.includes(".") ? name.split(".").pop()!.slice(0, 4).toUpperCase() : "");

  /** A small file badge to show under the cursor while dragging out. */
  function dragIcon(item: ShelfItem): string {
    const c = document.createElement("canvas");
    c.width = c.height = 64;
    const g = c.getContext("2d")!;
    g.fillStyle = "#2a2e3a";
    g.beginPath();
    g.roundRect(8, 4, 48, 56, 10);
    g.fill();
    g.fillStyle = "#fff";
    g.font = "bold 14px Segoe UI";
    g.textAlign = "center";
    g.fillText(item.dir ? "📁" : ext(item.name) || "FILE", 32, 38);
    return c.toDataURL("image/png");
  }

  // Press and move: drag the file out (to a chat, an email, a folder). Press and release: open it.
  let pressed: { item: ShelfItem; x: number; y: number } | null = null;
  function down(e: PointerEvent, item: ShelfItem) {
    if (e.button === 0) pressed = { item, x: e.clientX, y: e.clientY };
  }
  function move(e: PointerEvent) {
    if (!pressed || Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) < 6) return;
    const { item } = pressed;
    pressed = null;
    startDrag({ item: [item.path], icon: dragIcon(item) });
  }
  function up() {
    if (pressed) invoke("open_path", { path: pressed.item.path });
    pressed = null;
  }

  // Right-click menu on a file: open, show in folder, share, remove.
  let menu = $state<{ item: ShelfItem; x: number } | null>(null);
  function context(e: MouseEvent, item: ShelfItem) {
    e.preventDefault();
    const box = (e.currentTarget as HTMLElement).closest(".page")!.getBoundingClientRect();
    menu = { item, x: Math.min(e.clientX - box.left, box.width - 170) };
  }
  function act(what: "open" | "reveal" | "share" | "remove") {
    const item = menu!.item;
    menu = null;
    if (what === "open") invoke("open_path", { path: item.path });
    if (what === "reveal") invoke("reveal_path", { path: item.path });
    if (what === "share") invoke("share_files", { paths: [item.path] });
    if (what === "remove") shelf.remove(item.path);
  }

  const size = (bytes: number) =>
    bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1)} MB` : bytes >= 1e3 ? `${Math.round(bytes / 1e3)} KB` : `${bytes} B`;
</script>

<svelte:window onpointermove={move} onpointerup={() => (pressed = null)} onpointerdown={(e) => !(e.target as HTMLElement).closest(".menu") && (menu = null)} />

<div class="page" class:dropping>
  <div class="header">
    <span class="title">Shelf</span>
    <span class="hint">{t("shelf.hint")}</span>
    {#if shelf.items.length}<button class="clear" onclick={() => shelf.clear()}>{t("shelf.clear")}</button>{/if}
  </div>

  {#if dropping}
    <!-- Two places to drop: keep it on the shelf, or hand it to Windows' Share window. -->
    <div class="zones">
      <div class="zone" class:hot={dropTarget !== "share"} data-drop="shelf">
        <span class="tray">📥</span><strong>{t("shelf.saveToShelf")}</strong>
      </div>
      <div class="zone" class:hot={dropTarget === "share"} data-drop="share">
        <svg viewBox="0 0 24 24"><path d="M4 12v7h16v-7M12 3v12M8 7l4-4 4 4" /></svg><strong>{t("shelf.share")}</strong>
      </div>
    </div>
  {:else if shelf.items.length === 0}
    <div class="zone">
      <span class="tray">📥</span>
      <strong>{t("shelf.dragHere")}</strong>
    </div>
  {:else}
    <div class="items scroll">
      {#each shelf.items as item (item.path)}
        <div class="item" role="button" tabindex="-1" title={item.name}
          onpointerdown={(e) => down(e, item)} onpointerup={up} oncontextmenu={(e) => context(e, item)}>
          {#if IMAGE.test(item.name)}
            <img src={convertFileSrc(item.path)} alt="" draggable="false" />
          {:else}
            <span class="badge">{item.dir ? "📁" : ext(item.name) || "FILE"}</span>
          {/if}
          <span class="name">{item.name}</span>
          {#if !item.dir}<span class="size">{size(item.size)}</span>{/if}
          <button class="remove" onpointerdown={(e) => e.stopPropagation()} onclick={() => shelf.remove(item.path)} aria-label={t("shelf.removeFromShelf")}>×</button>
        </div>
      {/each}
    </div>
  {/if}

  {#if menu}
    <div class="menu" style:left="{menu.x}px" role="menu">
      <button onclick={() => act("open")}>{t("peek.open")}</button>
      <button onclick={() => act("reveal")}>{t("peek.showInFolder")}</button>
      {#if !menu.item.dir}<button class="cur" onclick={() => act("share")}>{t("shelf.share")}…</button>{/if}
      <hr />
      <button onclick={() => act("remove")}>{t("shelf.removeFromShelf")}</button>
    </div>
  {/if}
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    padding: 2px 40px 0;
  }
  .header {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 24px;
  }
  .title {
    font-size: 14px;
    font-weight: 600;
  }
  .hint {
    flex: 1;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.55);
  }
  .menu {
    position: absolute;
    top: 30px;
    z-index: 20;
    width: 160px;
    padding: 4px;
    border-radius: 9px;
    background: #2a2e38;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.55);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    padding: 5px 9px;
    border-radius: 6px;
    text-align: left;
    font-size: 12px;
  }
  .menu button:hover {
    background: #38bdf8;
    color: #04121d;
  }
  .menu hr {
    width: 100%;
    border: 0;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    margin: 3px 0;
  }
  button {
    border: 0;
    background: none;
    color: #fff;
    font: inherit;
    cursor: pointer;
  }
  /* Header action: the same pill on every page. */
  .clear {
    border: none;
    padding: 3px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.8);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .clear:hover {
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
  }
  .zone {
    flex: 1;
    margin-top: 8px;
    border: 1.5px dashed rgba(255, 255, 255, 0.2);
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: 13px;
    transition:
      border-color 0.2s,
      background 0.2s;
  }
  .zones {
    flex: 1;
    display: flex;
    gap: 10px;
  }
  .zones .zone {
    flex: 1;
  }
  .zone.hot {
    border-color: #38bdf8;
    background: rgba(56, 189, 248, 0.12);
    color: #bae6fd;
  }
  .zone svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tray {
    font-size: 20px;
  }
  .items {
    flex: 1;
    display: flex;
    gap: 8px;
    margin-top: 4px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .item {
    position: relative;
    flex: none;
    width: 74px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border-radius: 10px;
    cursor: grab;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  img,
  .badge {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 8px;
    object-fit: cover;
  }
  .badge {
    display: grid;
    place-items: center;
    background: #2a2e3a;
    font-size: 11px;
    font-weight: 700;
  }
  .name {
    flex: none;
    width: 100%;
    text-align: center;
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .size {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.45);
  }
  .remove {
    position: absolute;
    top: 2px;
    right: 4px;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.5);
    opacity: 0;
  }
  .item:hover .remove {
    opacity: 1;
  }
</style>
