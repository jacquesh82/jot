import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { render } from "preact";
import type { JSX } from "preact";
import * as api from "../api";
import { buildTree, flatten, positionAfter, type BlockNode } from "../blocks/tree";
import { decryptBlock, encryptBlock } from "../blocks/crypto";
import * as keymap from "../blocks/keymap";
import { UndoStack } from "../blocks/undo";
import { t } from "../i18n";
import { SlashMenu } from "./SlashMenu";
import { EmbedBlock } from "./EmbedBlock";
import { renderBlockHtml } from "../blocks/render";
import { makeClickHandler, createPageWithTitle } from "../blocks/clickHandler";
import { titleIndexVersion } from "../blocks/titleIndex";
import { LinkAutocomplete, type Trigger as AutocompleteTrigger } from "./LinkAutocomplete";
import { applyAutoConvert } from "../blocks/autoConvert";
import { shouldSplit } from "../blocks/paste";
import { BacklinksSection } from "./BacklinksSection";
import { SuggestionsSection } from "./SuggestionsSection";
import { BlockHistoryModal } from "./BlockHistoryModal";
import { BlockCommentsModal } from "./BlockCommentsModal";
import { BlockPermissionsModal } from "./BlockPermissionsModal";
import "./BlockEditor.css";

function caretOffset(root: HTMLElement, sel: Selection): number {
  const range = sel.getRangeAt(0).cloneRange();
  range.setStart(root, 0);
  return range.toString().length;
}
function caretRect(sel: Selection): DOMRect {
  const range = sel.getRangeAt(0).cloneRange();
  range.collapse(true);
  const rects = range.getClientRects();
  if (rects.length > 0) return rects[0];
  return new DOMRect(0, 0, 0, 0);
}

interface Props { noteId: string; boardId: string; }

export function BlockEditor({ noteId, boardId }: Props) {
  const [roots, setRoots] = useState<BlockNode[]>([]);
  const [flat, setFlat] = useState<BlockNode[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [slashFor, setSlashFor] = useState<string | null>(null);
  const [typePickerFor, setTypePickerFor] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [saveState, setSaveState] = useState<"idle" | "saving" | "saved">("idle");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [bulletMenu, setBulletMenu] = useState<{ blockId: string; x: number; y: number } | null>(null);
  const [historyForBlockId, setHistoryForBlockId] = useState<string | null>(null);
  const [commentsForBlockId, setCommentsForBlockId] = useState<string | null>(null);
  const [permsForBlockId, setPermsForBlockId] = useState<string | null>(null);
  const [commentCounts, setCommentCounts] = useState<Record<string, number>>({});
  const [lastClicked, setLastClicked] = useState<string | null>(null);
  const [editingBlockId, setEditingBlockId] = useState<string | null>(null);
  const [autocomplete, setAutocomplete] = useState<{
    trigger: AutocompleteTrigger;
    query: string;
    position: { x: number; y: number };
    blockId: string;
  } | null>(null);
  // Re-render the JSX when the title index changes (unresolved → resolved links flip).
  const _v = titleIndexVersion.value; void _v;
  // One stack per note open: switching notes resets undo history.
  const undoStack = useMemo(() => new UndoStack(), [noteId]);
  const clickHandler = useMemo(() => makeClickHandler({ boardId, noteId }), [boardId, noteId]);

  // Wrap any async mutation so the badge reflects "saving…" → "saved".
  const withSaving = async <T,>(fn: () => Promise<T>): Promise<T> => {
    setSaveState("saving");
    try {
      const r = await fn();
      setSaveState("saved");
      window.setTimeout(() => setSaveState(s => (s === "saved" ? "idle" : s)), 1200);
      return r;
    } catch (err) {
      setSaveState("idle");
      throw err;
    }
  };

  // Pending focus target. Set by setActive() and consumed by a useEffect that
  // runs AFTER Preact commits the current render. Using state (vs an immediate
  // rAF call) guarantees the new block's DOM node is mounted with the right
  // contentEditable attribute before we try to .focus() it — previously the
  // rAF could fire before the commit and the focus call became a no-op,
  // leaving the caret on whatever element the browser fell back to.
  const [pendingFocus, setPendingFocus] = useState<string | null>(null);

  const focusBlock = (id: string) => setPendingFocus(id);

  useEffect(() => {
    if (!pendingFocus) return;
    let attempts = 0;
    const tryFocus = () => {
      const handle = document.querySelector(`.block-handle[data-id="${CSS.escape(pendingFocus)}"]`);
      const content = handle?.parentElement?.querySelector(".block-content") as HTMLElement | null;
      if (!content) {
        if (attempts++ < 5) requestAnimationFrame(tryFocus);
        return;
      }
      content.focus();
      const range = document.createRange();
      range.selectNodeContents(content);
      range.collapse(false);
      const sel = window.getSelection();
      sel?.removeAllRanges();
      sel?.addRange(range);
      // Keep the new block within view but don't jump to the end of the document.
      content.scrollIntoView({ block: "nearest", inline: "nearest" });
      setPendingFocus(null);
    };
    tryFocus();
  }, [pendingFocus, roots]);

  useEffect(() => {
    (async () => {
      try {
        const meta = await api.fetchNoteMeta(noteId);
        if (meta.title_b64) {
          try { setTitle(await decryptBlock(boardId, noteId, meta.title_b64)); }
          catch { setTitle(""); }
        } else {
          setTitle("");
        }
      } catch { setTitle(""); }
    })();
  }, [noteId, boardId]);

  const saveTitle = async () => {
    try {
      if (title.trim() === "") {
        await api.patchNoteTitle(noteId, null);
      } else {
        const ct = await encryptBlock(boardId, noteId, title);
        await api.patchNoteTitle(noteId, ct);
      }
      window.dispatchEvent(new CustomEvent("note-title-changed", { detail: { noteId } }));
    } catch (e) { console.warn("save title failed", e); }
  };

  const refreshCommentCounts = async () => {
    try { setCommentCounts(await api.fetchCommentCounts(noteId)); }
    catch { setCommentCounts({}); }
  };

  const refresh = async () => {
    const dtos = await api.listBlocks(noteId);
    const tree = buildTree(dtos);
    const all = flatten(tree);
    await Promise.all(all.map(async n => {
      try { n.plaintext = await decryptBlock(boardId, noteId, n.content); }
      catch { n.plaintext = ""; }
    }));
    setRoots(tree);
    setFlat(all);
    refreshCommentCounts();
  };

  // `loaded` gates the auto-create-empty-block effect so it never fires before
  // we have a confirmed answer from the server. Without this gate, the initial
  // `roots: []` state from useState would trigger an auto-create concurrently
  // with the first refresh — sometimes injecting a stray empty block ahead of
  // the real ones, sometimes losing them entirely depending on which write
  // landed last.
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    setLoaded(false);
    refresh().then(() => setLoaded(true)).catch(() => setLoaded(true));
    // Depend on BOTH noteId and boardId: decrypting blocks requires the right DEK,
    // which is derived from the pair. Switching pages can update them in two
    // separate renders; re-run the load whenever either changes.
  }, [noteId, boardId]);

  // Logseq-style: a note is never empty — there's always at least one block to type into.
  // After the first load confirms zero blocks (or after the user deletes everything),
  // synthesize an empty first block.
  const creatingFirstBlock = useRef(false);
  useEffect(() => {
    if (!loaded) return;
    if (roots.length !== 0) return;
    if (!noteId || !boardId) return;
    if (creatingFirstBlock.current) return;
    creatingFirstBlock.current = true;
    (async () => {
      try {
        const ct = await encryptBlock(boardId, noteId, "");
        const created = await api.createBlock(noteId, {
          parent_id: null, position: 1, block_type: "text", content_b64: ct,
        });
        await refresh();
        setActive(created.id);
        setEditingBlockId(created.id);
        focusBlock(created.id);
      } catch (e) {
        console.warn("auto-create first block failed", e);
      } finally {
        creatingFirstBlock.current = false;
      }
    })();
  }, [loaded, roots.length, noteId, boardId]);

  useEffect(() => {
    const off = api.connectWs((evt) => {
      const e = evt?.event;
      if (typeof e !== "string" || !e.startsWith("block_")) return;
      if ((evt as any).note_id !== noteId) return;
      refresh();
    });
    return () => off();
  }, [noteId]);

  // Global Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z handler at the editor level.
  // Skips when a contentEditable block is focused so the browser's native
  // intra-block text undo still works.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const isMod = e.ctrlKey || e.metaKey;
      if (!isMod) return;
      const key = e.key.toLowerCase();
      if (key !== "z" && key !== "y") return;
      const target = e.target as HTMLElement | null;
      const inEditable = target?.closest(".block-content[contenteditable=\"true\"]") != null;
      if (inEditable) return; // let the browser handle inline text undo
      e.preventDefault();
      const isRedo = (key === "z" && e.shiftKey) || key === "y";
      (isRedo ? undoStack.redo() : undoStack.undo()).catch(err => console.warn("undo/redo failed", err));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [undoStack]);

  // Multi-selection keyboard handler. Fires only when ≥1 block is selected
  // AND no contentEditable is focused (so single-block typing still works).
  useEffect(() => {
    if (selected.size === 0) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inEditable = target?.closest(".block-content[contenteditable=\"true\"]") != null;
      if (inEditable) return;
      const ids = Array.from(selected);
      if (e.key === "Backspace" || e.key === "Delete") {
        e.preventDefault();
        withSaving(() => keymap.deleteMany(ctx(), ids));
        setSelected(new Set());
      } else if (e.key === "Tab" && !e.shiftKey) {
        e.preventDefault();
        withSaving(() => keymap.indentMany(ctx(), ids));
      } else if (e.key === "Tab" && e.shiftKey) {
        e.preventDefault();
        withSaving(() => keymap.outdentMany(ctx(), ids));
      } else if (e.key === "Escape") {
        e.preventDefault();
        setSelected(new Set());
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selected, flat]);

  useEffect(() => {
    // Mount EmbedBlock components into any new placeholders rendered by renderBlockHtml.
    const mounts = document.querySelectorAll(".block-embed-mount:not([data-mounted])");
    mounts.forEach(el => {
      const id = el.getAttribute("data-block-id");
      if (!id) return;
      el.setAttribute("data-mounted", "1");
      render(<EmbedBlock blockId={id} />, el);
    });
  });

  const onBulletClick = (e: MouseEvent, id: string) => {
    e.stopPropagation();
    if (e.shiftKey && lastClicked) {
      const flatIds = flat.map(b => b.id);
      const a = flatIds.indexOf(lastClicked);
      const b = flatIds.indexOf(id);
      if (a < 0 || b < 0) { setSelected(new Set([id])); setLastClicked(id); return; }
      const [from, to] = a <= b ? [a, b] : [b, a];
      const next = new Set<string>(selected);
      for (let i = from; i <= to; i++) next.add(flatIds[i]);
      setSelected(next);
    } else if (e.metaKey || e.ctrlKey) {
      const next = new Set(selected);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      setSelected(next);
      setLastClicked(id);
    } else {
      setSelected(new Set([id]));
      setLastClicked(id);
    }
    (document.activeElement as HTMLElement | null)?.blur();
  };

  const clearSelection = () => { if (selected.size > 0) setSelected(new Set()); };

  const ctx = (): keymap.KeymapCtx => ({
    noteId, boardId,
    blocks: flat,
    activeIdx: Math.max(0, flat.findIndex(b => b.id === active)),
    refresh,
    setActive: (id: string) => {
      // editingBlockId must flip BEFORE focusBlock fires its rAF, otherwise the
      // target .block-content has contentEditable={false} and can't receive focus.
      setActive(id);
      setEditingBlockId(id);
      focusBlock(id);
    },
    undoStack,
  });

  const onKeyDown = async (e: KeyboardEvent) => {
    if (e.key === "/" && (e.target as HTMLElement).innerText.trim() === "") {
      e.preventDefault();
      const row = (e.target as HTMLElement).closest(".block-row");
      const handle = row?.querySelector(".block-handle") as HTMLElement | null;
      const id = handle?.getAttribute("data-id");
      if (id) setSlashFor(id);
      return;
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      const target = e.target as HTMLElement;
      const sel = window.getSelection();
      const cur = ctx().blocks[ctx().activeIdx];
      const fullText = (target.isContentEditable ? target.innerText : (cur?.plaintext ?? "")).replace(/\n$/, "");
      const curType = cur?.block_type ?? "text";

      // On-Enter conversion: "---" → divider, "```" → code
      if (curType === "text" && (fullText === "---" || fullText === "```")) {
        const newType = fullText === "---" ? "divider" : "code";
        const ct = await encryptBlock(boardId, noteId, "");
        await withSaving(async () => {
          await api.patchBlock(cur!.id, { block_type: newType, content_b64: ct });
          await refresh();
        });
        return;
      }

      // Code block: Enter inserts newline within block
      if (curType === "code") {
        document.execCommand("insertLineBreak");
        return;
      }

      // Split-at-caret: Notion/Logseq behaviour
      if (cur && target.isContentEditable && sel && sel.rangeCount > 0) {
        const caret = caretOffset(target, sel);
        const after = fullText.slice(caret);
        if (after.length > 0) {
          const before = fullText.slice(0, caret);
          await withSaving(() => keymap.splitBlockAtCaret(ctx(), cur, before, after));
          return;
        }
      }
      await withSaving(() => keymap.newBlockBelow(ctx(), fullText, curType));
    }
    else if (e.key === "Tab" && !e.shiftKey) { e.preventDefault(); await withSaving(() => keymap.indent(ctx())); }
    else if (e.key === "Tab" &&  e.shiftKey) { e.preventDefault(); await withSaving(() => keymap.outdent(ctx())); }
    else if (e.key === "Backspace") {
      const cur = ctx().blocks[ctx().activeIdx];
      if (cur && (e.target as HTMLElement).innerText.trim() === "") {
        e.preventDefault();
        const typedTypes = new Set(["bullet", "h1", "h2", "h3", "todo", "todo_done", "quote", "code"]);
        if (typedTypes.has(cur.block_type)) {
          // Exit type: convert to text instead of deleting
          await withSaving(async () => {
            await api.patchBlock(cur.id, { block_type: "text" });
            await ctx().refresh();
          });
        } else {
          await withSaving(() => keymap.deleteActive(ctx()));
        }
      }
    }
  };

  const onPaste = async (e: ClipboardEvent) => {
    const target = e.target as HTMLElement;
    if (!target.isContentEditable) return;
    const text = e.clipboardData?.getData("text/plain") ?? "";
    if (!text) return;

    const cur = ctx().blocks[ctx().activeIdx];
    if (!cur) return;

    const blockIsEmpty = target.innerText.replace(/\n$/, "").trim() === "";
    const lines = shouldSplit(text, blockIsEmpty);
    if (!lines || lines.length === 0) return; // let browser handle normal paste

    e.preventDefault();

    await withSaving(async () => {
      // First line → update current block
      const first = lines[0];
      const firstCt = await encryptBlock(boardId, noteId, first.content);
      await api.patchBlock(cur.id, { block_type: first.type, content_b64: firstCt });

      // Remaining lines → create blocks in order
      let prevBlock = cur;
      const siblings = ctx().blocks.filter(b => b.parent_block_id === cur.parent_block_id);
      for (let i = 1; i < lines.length; i++) {
        const line = lines[i];
        const ct = await encryptBlock(boardId, noteId, line.content);
        const pos = positionAfter(siblings, prevBlock);
        const created = await api.createBlock(noteId, {
          parent_id: cur.parent_block_id,
          position: pos,
          block_type: line.type,
          content_b64: ct,
        });
        // Update prevBlock for next iteration's position calculation
        prevBlock = { ...cur, id: created.id, position: pos, block_type: line.type, plaintext: line.content, children: [] };
        siblings.push(prevBlock as any);
      }
      await ctx().refresh();
      ctx().setActive(prevBlock.id);
    });
  };

  const onBlur = async (b: BlockNode, text: string) => {
    if (text !== b.plaintext) {
      await withSaving(async () => {
        await keymap.persistEdit(ctx(), b, text);
        await refresh();
      });
    }
  };

  const saveTitleTracked = async () => withSaving(saveTitle);

  const escapeHtml = (s: string): string =>
    s.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" }[c]!));

  const renderNode = (n: BlockNode, depth = 0): JSX.Element => (
    <div
      class={`block-row ${active === n.id ? "active" : ""} ${selected.has(n.id) ? "multi-selected" : ""}`}
      data-type={n.block_type}
      key={n.id}
    >
      <div class="block-line" style={{ paddingLeft: `${depth * 24}px` }}>
        <span
          class={`block-handle ${commentCounts[n.id] ? "has-comments" : ""}`}
          data-id={n.id}
          data-comment-count={commentCounts[n.id] ?? ""}
          draggable
          onDblClick={(e) => { e.preventDefault(); setTypePickerFor(n.id); }}
          onClick={(e) => onBulletClick(e as MouseEvent, n.id)}
          onContextMenu={(e) => {
            e.preventDefault();
            setBulletMenu({ blockId: n.id, x: (e as MouseEvent).clientX, y: (e as MouseEvent).clientY });
          }}
          onDragStart={(e) => {
            (e as DragEvent).dataTransfer!.setData("text/block-id", n.id);
          }}
          onDragOver={(e) => {
            e.preventDefault();
            (e.currentTarget as HTMLElement).classList.add("drop-target");
          }}
          onDragLeave={(e) => (e.currentTarget as HTMLElement).classList.remove("drop-target")}
          onDrop={async (e) => {
            e.preventDefault();
            (e.currentTarget as HTMLElement).classList.remove("drop-target");
            const draggedId = (e as DragEvent).dataTransfer!.getData("text/block-id");
            if (!draggedId || draggedId === n.id) return;
            try {
              await withSaving(() => keymap.moveBlockTo(ctx(), draggedId, n.parent_block_id, n.position + 0.5));
            } catch (err) { console.warn("move failed", err); }
          }}
        >⠿</span>
        <span
          class="block-type-marker"
          onClick={async () => {
            if (n.block_type === "todo") await withSaving(() => keymap.changeType(ctx(), n.id, "todo_done"));
            else if (n.block_type === "todo_done") await withSaving(() => keymap.changeType(ctx(), n.id, "todo"));
          }}
        />
        <div
          class="block-content"
          contentEditable={editingBlockId === n.id}
          onFocus={() => { setActive(n.id); setEditingBlockId(n.id); clearSelection(); }}
          onBlur={(ev) => {
            onBlur(n, (ev.target as HTMLElement).innerText);
            setEditingBlockId(prev => (prev === n.id ? null : prev));
          }}
          onPaste={onPaste as any}
          onKeyDown={onKeyDown as any}
          onInput={(ev) => {
            if (editingBlockId !== n.id) return;
            const el = ev.target as HTMLElement;
            const sel = window.getSelection();
            if (!sel || !sel.focusNode) return;
            const text = el.innerText;
            const caret = caretOffset(el, sel);
            const left = text.slice(0, caret);
            const pageMatch = left.match(/\[\[([^\[\]\n]*)$/);
            if (pageMatch) {
              const rect = caretRect(sel);
              setAutocomplete({ trigger: "page", query: pageMatch[1], position: { x: rect.left, y: rect.bottom + 4 }, blockId: n.id });
              return;
            }
            const tagMatch = left.match(/(?:^|\s)#([A-Za-z0-9_\-]*)$/);
            if (tagMatch) {
              const rect = caretRect(sel);
              setAutocomplete({ trigger: "tag", query: tagMatch[1], position: { x: rect.left, y: rect.bottom + 4 }, blockId: n.id });
              return;
            }
            setAutocomplete(null);
            // Auto-convert markdown triggers (only for text blocks).
            // Updates data-type on the DOM directly so CSS markers show immediately
            // without calling refresh() (which would reset the contentEditable content).
            if (n.block_type === "text") {
              applyAutoConvert(n.id, boardId, noteId, n.block_type, text, el)
                .then(newType => {
                  if (newType) {
                    el.closest(".block-row")?.setAttribute("data-type", newType);
                  }
                })
                .catch(() => {});
            }
          }}
          onMouseDown={(ev) => {
            // Click on a link-like span navigates instead of entering edit mode.
            if ((ev.target as HTMLElement).closest("[role=link]")) return;
            if (editingBlockId !== n.id) setEditingBlockId(n.id);
          }}
          onClick={clickHandler as any}
          dangerouslySetInnerHTML={
            editingBlockId === n.id
              ? { __html: escapeHtml(n.plaintext) }
              : { __html: renderBlockHtml(n.plaintext) }
          }
        />
      </div>
      {!n.collapsed && n.children.length > 0 && (
        <div class="block-children">
          {n.children.map(c => renderNode(c, depth + 1))}
        </div>
      )}
    </div>
  );

  return (
    <div class="block-editor">
      <div class="block-header">
        <input
          class="block-title"
          type="text"
          value={title}
          onInput={(e) => setTitle((e.target as HTMLInputElement).value)}
          onBlur={() => saveTitleTracked()}
          placeholder={t("block.title_placeholder")}
        />
        <span class={`block-save-state save-${saveState}`} aria-live="polite">
          {saveState === "saving" ? t("block.saving") : saveState === "saved" ? t("block.saved") : t("block.autosave")}
        </span>
      </div>
      <div class="block-list" onClick={(e) => {
        // Click in empty space (not on a block-row) clears multi-selection.
        if ((e.target as HTMLElement).classList.contains("block-list")) clearSelection();
      }}>
        {roots.length === 0 ? <p class="block-empty">{t("block.empty")}</p> : roots.map(r => renderNode(r))}
      </div>
      <BacklinksSection noteId={noteId} />
      <SuggestionsSection noteId={noteId} />
      {autocomplete && (
        <LinkAutocomplete
          trigger={autocomplete.trigger}
          query={autocomplete.query}
          position={autocomplete.position}
          onClose={() => setAutocomplete(null)}
          onPick={async (label, isNew) => {
            const blockId = autocomplete.blockId;
            const el = document.querySelector(`.block-handle[data-id="${CSS.escape(blockId)}"]`)?.parentElement?.querySelector(".block-content") as HTMLElement | null;
            if (!el) { setAutocomplete(null); return; }
            const text = el.innerText;
            let replaced: string;
            if (autocomplete.trigger === "page") {
              replaced = text.replace(/\[\[([^\[\]\n]*)$/, `[[${label}]]`);
            } else {
              replaced = text.replace(/(^|\s)#([A-Za-z0-9_\-]*)$/, `$1#${label}`);
            }
            el.innerText = replaced;
            // Keep focus and place caret at the end so the user can continue typing.
            // The natural onBlur (whenever it fires later) will persist the change.
            el.focus();
            const range = document.createRange();
            range.selectNodeContents(el);
            range.collapse(false);
            const sel = window.getSelection();
            sel?.removeAllRanges();
            sel?.addRange(range);
            setAutocomplete(null);
            if (isNew && autocomplete.trigger === "page") {
              // Page creation runs in the background; it doesn't affect the editor caret.
              createPageWithTitle(label).catch(e => console.warn("create page failed", e));
            }
          }}
        />
      )}
      {bulletMenu && (
        <>
          <div class="bullet-menu-backdrop" onClick={() => setBulletMenu(null)} />
          <div class="bullet-menu" style={{ left: `${bulletMenu.x}px`, top: `${bulletMenu.y}px` }}>
            <button onClick={() => {
              navigator.clipboard.writeText(`((${bulletMenu.blockId}))`);
              setBulletMenu(null);
            }}>{t("block.copyRef")}</button>
            <button onClick={() => {
              navigator.clipboard.writeText(`!((${bulletMenu.blockId}))`);
              setBulletMenu(null);
            }}>{t("block.copyEmbed")}</button>
            <button onClick={() => {
              setHistoryForBlockId(bulletMenu.blockId);
              setBulletMenu(null);
            }}>{t("block.history.title")}</button>
            <button onClick={() => {
              setCommentsForBlockId(bulletMenu.blockId);
              setBulletMenu(null);
            }}>{t("block.comments.title")}</button>
            <button onClick={() => {
              setPermsForBlockId(bulletMenu.blockId);
              setBulletMenu(null);
            }}>{t("block.permissions.title")}</button>
            <button onClick={() => {
              setSelected(new Set([bulletMenu.blockId]));
              setBulletMenu(null);
              // Trigger delete via the standard keymap; one-shot replacement of confirm-then-delete.
              withSaving(() => keymap.deleteMany(ctx(), [bulletMenu.blockId]));
              setSelected(new Set());
            }} class="danger">{t("block.delete")}</button>
          </div>
        </>
      )}
      {typePickerFor && (
        <SlashMenu
          onPick={async (id) => {
            await withSaving(() => keymap.changeType(ctx(), typePickerFor, id));
            setTypePickerFor(null);
          }}
          onClose={() => setTypePickerFor(null)}
        />
      )}
      {slashFor && (
        <SlashMenu
          onClose={() => setSlashFor(null)}
          onPick={async (id) => {
            try { await withSaving(() => keymap.changeType(ctx(), slashFor!, id)); }
            catch (e) { console.warn("patch type failed", e); }
            setSlashFor(null);
          }}
        />
      )}
      {historyForBlockId && (
        <BlockHistoryModal
          blockId={historyForBlockId}
          noteId={noteId}
          boardId={boardId}
          onClose={() => setHistoryForBlockId(null)}
          onRestored={() => refresh()}
        />
      )}
      {commentsForBlockId && (
        <BlockCommentsModal
          blockId={commentsForBlockId}
          noteId={noteId}
          boardId={boardId}
          onClose={() => setCommentsForBlockId(null)}
          onChanged={refreshCommentCounts}
        />
      )}
      {permsForBlockId && (
        <BlockPermissionsModal
          blockId={permsForBlockId}
          onClose={() => setPermsForBlockId(null)}
        />
      )}
    </div>
  );
}
