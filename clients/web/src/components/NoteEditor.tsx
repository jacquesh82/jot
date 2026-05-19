import { useEffect, useRef, useState } from "preact/hooks";
import {
  X, Save, Share2, Trash2, Eye, Code, UserPlus, Check, Lock,
  Bold, Italic, Strikethrough, Heading1, Heading2, Heading3,
  Code2, Quote, List, ListOrdered, Link2, Minus, ChevronLeft,
} from "lucide-react";
import { toast } from "../toast";
import { t } from "../i18n";

const PANEL_WIDTH_KEY = "jot:panel-width";
const DEFAULT_WIDTH = 480;
const MIN_WIDTH = 260;
const MAX_WIDTH = 1200;
import { marked } from "marked";
import DOMPurify from "dompurify";
import {
  fetchNoteContent, fetchNoteMeta, updateNoteContent, deleteNote, encryptExistingNote,
  fetchShares, shareNote, revokeShare, setNoteSchemaVersion,
  type ShareEntry,
} from "../api";
import { selectedNoteId } from "../selectedNote";
import { BlockEditor } from "./BlockEditor";
import { migrateNoteToBlocks } from "../blocks/migrate";
import { decryptBlock } from "../blocks/crypto";
import { timeAgo } from "../timeAgo";

interface Props {
  /** Optional callbacks. NoteEditor ALSO dispatches "note-deleted" and
   *  "note-encrypted" window events so any list elsewhere can refresh. */
  onDeleted?: (id: string) => void;
  onEncrypted?: (id: string) => void;
}

type ViewMode = "raw" | "preview";

export function NoteEditor({ onDeleted, onEncrypted }: Props = {}) {
  // Explicit subscription to the signal — guarantees a re-render when the value
  // changes even when the component is mounted at the App root.
  const [noteId, setNoteIdState] = useState<string | null>(selectedNoteId.value);
  useEffect(() => {
    const unsub = selectedNoteId.subscribe((v) => setNoteIdState(v));
    return () => unsub();
  }, []);
  const [content, setContent] = useState("");
  const [draft, setDraft] = useState("");
  const [mode, setMode] = useState<ViewMode>("raw");
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [shares, setShares] = useState<ShareEntry[]>([]);
  const [shareTarget, setShareTarget] = useState("");
  const [sharePermission, setSharePermission] = useState<"read" | "write" | "delete">("read");
  const [shareError, setShareError] = useState<string | null>(null);
  const [showSharing, setShowSharing] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [isEncrypted, setIsEncrypted] = useState(true);
  const [encrypting, setEncrypting] = useState(false);
  const [boardId, setBoardId] = useState<string | null>(null);
  const [schemaVersion, setSchemaVersion] = useState<number>(0);
  const [noteType, setNoteType] = useState<string>("text");
  const [headerTitle, setHeaderTitle] = useState<string>("");
  const [updatedAt, setUpdatedAt] = useState<string>("");
  const [panelWidth, setPanelWidth] = useState(() => {
    const v = localStorage.getItem(PANEL_WIDTH_KEY);
    return v ? parseInt(v, 10) : DEFAULT_WIDTH;
  });
  const [resizing, setResizing] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const migratedRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    if (!noteId) return;
    setContent("");
    setDraft("");
    setDirty(false);
    setLoadError(null);
    setShowSharing(false);
    setShareError(null);
    // Reset boardId + schemaVersion so BlockEditor doesn't mount with the previous
    // note's (boardId, noteId) pair while we're still fetching the new meta —
    // that mismatch caused all blocks to decrypt to empty strings.
    setBoardId(null);
    setSchemaVersion(0);
    setHeaderTitle("");
    load(noteId);
  }, [noteId]);

  useEffect(() => {
    if (mode === "raw" && textareaRef.current) textareaRef.current.focus();
  }, [mode]);

  // When the user changes the title in BlockEditor, refresh our header label.
  useEffect(() => {
    const onTitleChanged = (e: Event) => {
      const detail = (e as CustomEvent).detail;
      if (noteId && detail?.noteId === noteId) {
        load(noteId);
      }
    };
    window.addEventListener("note-title-changed", onTitleChanged);
    return () => window.removeEventListener("note-title-changed", onTitleChanged);
  }, [noteId]);

  async function load(id: string) {
    try {
      let meta = await fetchNoteMeta(id);
      setBoardId(meta.board_id);
      setNoteType(meta.note_type);
      setUpdatedAt(meta.updated_at ?? "");

      const sv = meta.schema_version ?? 0;
      // Block-schema text notes: skip the legacy blob fetch entirely — content lives in
      // the blocks table and is loaded by BlockEditor. fetchNoteContent would otherwise
      // 400/404 on /boards/:id/key and /notes/:id/dek for owners with no legacy blob.
      if (meta.note_type === "text" && sv >= 1) {
        setContent("");
        setDraft("");
        setIsEncrypted(true);
        setSchemaVersion(sv);
        try {
          setHeaderTitle(meta.title_b64
            ? await decryptBlock(meta.board_id, id, meta.title_b64)
            : "");
        } catch { setHeaderTitle(""); }
        return;
      }

      const { content: text, encrypted } = await fetchNoteContent(id);
      setContent(text);
      setDraft(text);
      setIsEncrypted(encrypted);

      // Auto-migrate legacy text notes (schema_version=0) to block structure (v1).
      if (meta.note_type === "text" && sv === 0 && !migratedRef.current.has(id)) {
        migratedRef.current.add(id);
        try {
          if (text.trim()) {
            await migrateNoteToBlocks(meta.board_id, id, text);
          } else {
            await setNoteSchemaVersion(id, 1);
          }
          meta = await fetchNoteMeta(id);
        } catch (e) {
          console.error("Block migration failed", e);
          setSchemaVersion(sv);
          return;
        }
      }
      setSchemaVersion(meta.schema_version ?? 0);
      try {
        setHeaderTitle(meta.title_b64
          ? await decryptBlock(meta.board_id, id, meta.title_b64)
          : "");
      } catch { setHeaderTitle(""); }
    } catch (e) {
      setLoadError(String(e));
    }
  }

  async function handleEncrypt() {
    if (!noteId) return;
    setEncrypting(true);
    try {
      await encryptExistingNote(noteId, draft);
      setIsEncrypted(true);
      toast(t("editor.noteEncrypted"), "success");
      onEncrypted?.(noteId);
      window.dispatchEvent(new CustomEvent("note-encrypted", { detail: { id: noteId } }));
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setEncrypting(false);
    }
  }

  async function loadShares(id: string) {
    try { setShares(await fetchShares(id)); } catch {}
  }

  async function save() {
    if (!noteId || !dirty) return;
    setSaving(true);
    try {
      await updateNoteContent(noteId, draft);
      setContent(draft);
      setDirty(false);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setSaving(false);
    }
  }

  async function handleDelete() {
    if (!noteId) return;
    if (!confirmDelete) { setConfirmDelete(true); return; }
    setConfirmDelete(false);
    try {
      await deleteNote(noteId);
      toast(t("editor.noteDeleted"), "success");
      const deletedId = noteId;
      selectedNoteId.value = null;
      onDeleted?.(deletedId);
      window.dispatchEvent(new CustomEvent("note-deleted", { detail: { id: deletedId } }));
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function handleShare(e: Event) {
    e.preventDefault();
    if (!noteId || !shareTarget.trim()) return;
    setShareError(null);
    try {
      await shareNote(noteId, shareTarget.trim(), sharePermission);
      setShareTarget("");
      setSharePermission("read");
      await loadShares(noteId);
    } catch (e) {
      setShareError(String(e));
    }
  }

  async function handleRevoke(targetId: string) {
    if (!noteId) return;
    try {
      await revokeShare(noteId, targetId);
      await loadShares(noteId);
    } catch (e) {
      toast(String(e), "error");
    }
  }

  function toggleSharing() {
    const next = !showSharing;
    setShowSharing(next);
    if (next && noteId) loadShares(noteId);
  }

  function startResize(e: MouseEvent) {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = panelWidth;
    let currentWidth = startWidth;
    setResizing(true);

    function onMove(ev: MouseEvent) {
      currentWidth = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, startWidth + (startX - ev.clientX)));
      setPanelWidth(currentWidth);
    }
    function onUp() {
      setResizing(false);
      localStorage.setItem(PANEL_WIDTH_KEY, String(currentWidth));
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
    }
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  }

  // ── Markdown insertion helpers ───────────────────────────────────────────────

  /** Apply a markdown wrapper to the active contentEditable selection (block-mode).
   *  Returns true if we handled it; false to let the legacy textarea path run. */
  function applyToBlockSelection(before: string, after: string, placeholder: string): boolean {
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return false;
    const range = sel.getRangeAt(0);
    const startEl = range.startContainer.nodeType === Node.ELEMENT_NODE
      ? (range.startContainer as HTMLElement)
      : range.startContainer.parentElement;
    const root = startEl?.closest('.block-content[contenteditable="true"]') as HTMLElement | null;
    if (!root) return false;

    const selected = sel.toString();
    const replacement = before + (selected || placeholder) + after;
    range.deleteContents();
    const node = document.createTextNode(replacement);
    range.insertNode(node);

    // Place caret on the inserted placeholder if no selection, else after the inserted text.
    const innerStart = (node.textContent ?? "").indexOf(before) + before.length;
    const innerEnd = innerStart + (selected || placeholder).length;
    const newRange = document.createRange();
    newRange.setStart(node, innerStart);
    newRange.setEnd(node, innerEnd);
    sel.removeAllRanges();
    sel.addRange(newRange);

    // Tell the contentEditable parent something changed so BlockEditor's autocomplete /
    // blur-save flow notices.
    root.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertText", data: replacement }));
    return true;
  }

  function applyFormat(before: string, after: string, placeholder: string) {
    if (applyToBlockSelection(before, after, placeholder)) return;
    insert(before, after, placeholder);
  }

  function insert(before: string, after: string, placeholder: string) {
    const el = textareaRef.current;
    if (!el) return;
    const s = el.selectionStart;
    const e = el.selectionEnd;
    const sel = draft.slice(s, e);
    const inner = sel || placeholder;
    const next = draft.slice(0, s) + before + inner + after + draft.slice(e);
    setDraft(next);
    setDirty(true);
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(s + before.length, s + before.length + inner.length);
    });
  }

  function insertLink() {
    const el = textareaRef.current;
    if (!el) return;
    const s = el.selectionStart;
    const e = el.selectionEnd;
    const sel = draft.slice(s, e);
    const label = sel || "text";
    const next = draft.slice(0, s) + `[${label}](url)` + draft.slice(e);
    setDraft(next);
    setDirty(true);
    requestAnimationFrame(() => {
      el.focus();
      const urlStart = s + 1 + label.length + 2;
      el.setSelectionRange(urlStart, urlStart + 3);
    });
  }

  function insertCodeBlock() {
    const el = textareaRef.current;
    if (!el) return;
    const s = el.selectionStart;
    const e = el.selectionEnd;
    const sel = draft.slice(s, e);
    const inner = sel || "code";
    const block = "```\n" + inner + "\n```";
    const next = draft.slice(0, s) + block + draft.slice(e);
    setDraft(next);
    setDirty(true);
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(s + 4, s + 4 + inner.length);
    });
  }

  function insertHR() {
    const el = textareaRef.current;
    if (!el) return;
    const s = el.selectionStart;
    const hr = "\n---\n";
    const next = draft.slice(0, s) + hr + draft.slice(s);
    setDraft(next);
    setDirty(true);
    requestAnimationFrame(() => {
      el.focus();
      const pos = s + hr.length;
      el.setSelectionRange(pos, pos);
    });
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey) {
      switch (e.key) {
        case "b": e.preventDefault(); insert("**", "**", "bold"); break;
        case "i": e.preventDefault(); insert("*", "*", "italic"); break;
        case "k": e.preventDefault(); insertLink(); break;
      }
    }
  }

  const html = DOMPurify.sanitize(marked.parse(draft) as string);
  const open = !!noteId;

  return (
    <aside class={`note-panel ${open ? "open" : ""}`}>
      {open && (
        <>
          {/* ── Header ── */}
          <div class="note-panel-header">
            <button class="btn-icon" onClick={() => (selectedNoteId.value = null)} title={t("editor.back")} style={{ marginRight: "8px" }}>
              <ChevronLeft size={16} />
            </button>
            <span class="note-panel-id" title={noteId ?? ""}>
              {headerTitle || t("editor.untitled")}
              {updatedAt && <span class="note-panel-updated"> · {timeAgo(updatedAt)}</span>}
            </span>
            <div class="btn-group">
              <button
                class={`btn-icon ${mode === "raw" ? "btn-primary" : ""}`}
                onClick={() => setMode("raw")} title={t("editor.rawText")}
              >
                <Code size={14} />
              </button>
              <button
                class={`btn-icon ${mode === "preview" ? "btn-primary" : ""}`}
                onClick={() => setMode("preview")} title={t("editor.markdownPreview")}
              >
                <Eye size={14} />
              </button>
            </div>
            <div class="btn-group" style={{ marginLeft: "auto" }}>
              {!isEncrypted && (
                <button class="btn-icon lock-tip" data-tip={t("editor.encryptNote")} onClick={handleEncrypt} disabled={encrypting} style={{ color: "#ff9f0a" }}>
                  <Lock size={14} />
                </button>
              )}
              <button class="btn-icon" onClick={toggleSharing} title={t("editor.sharing")}>
                <Share2 size={14} />
              </button>
              {confirmDelete ? (
                <>
                  <button class="btn-icon btn-danger" onClick={handleDelete} title={t("editor.confirmDelete")}>
                    <Check size={14} />
                  </button>
                  <button class="btn-icon" onClick={() => setConfirmDelete(false)} title={t("editor.cancelDelete")}>
                    <X size={14} />
                  </button>
                </>
              ) : (
                <button class="btn-icon btn-danger" onClick={handleDelete} title={t("editor.deleteNote")}>
                  <Trash2 size={14} />
                </button>
              )}
              <button class="btn-icon" onClick={() => (selectedNoteId.value = null)} title={t("editor.close")}>
                <X size={14} />
              </button>
            </div>
          </div>

          {/* ── Markdown toolbar (raw mode AND block mode) ── */}
          {(mode === "raw" || (noteType === "text" && schemaVersion >= 1)) && (
            <div class="note-panel-toolbar"
                 onMouseDown={(e) => e.preventDefault() /* keep block-content focus + selection */}>
              <button class="tb-btn" title="Bold (Ctrl+B)" onClick={() => applyFormat("**", "**", "bold")}><Bold size={13} /></button>
              <button class="tb-btn" title="Italic (Ctrl+I)" onClick={() => applyFormat("*", "*", "italic")}><Italic size={13} /></button>
              <button class="tb-btn" title="Strikethrough" onClick={() => applyFormat("~~", "~~", "text")}><Strikethrough size={13} /></button>
              <span class="tb-sep" />
              <button class="tb-btn" title="Heading 1" onClick={() => applyFormat("# ", "", "Heading")}><Heading1 size={13} /></button>
              <button class="tb-btn" title="Heading 2" onClick={() => applyFormat("## ", "", "Heading")}><Heading2 size={13} /></button>
              <button class="tb-btn" title="Heading 3" onClick={() => applyFormat("### ", "", "Heading")}><Heading3 size={13} /></button>
              <span class="tb-sep" />
              <button class="tb-btn" title="Inline code" onClick={() => applyFormat("`", "`", "code")}><Code size={13} /></button>
              <button class="tb-btn" title="Code block" onClick={() => applyToBlockSelection("```\n", "\n```", "code") || insertCodeBlock()}><Code2 size={13} /></button>
              <span class="tb-sep" />
              <button class="tb-btn" title="Blockquote" onClick={() => applyFormat("> ", "", "quote")}><Quote size={13} /></button>
              <button class="tb-btn" title="Bulleted list" onClick={() => applyFormat("- ", "", "item")}><List size={13} /></button>
              <button class="tb-btn" title="Numbered list" onClick={() => applyFormat("1. ", "", "item")}><ListOrdered size={13} /></button>
              <span class="tb-sep" />
              <button class="tb-btn" title="Link (Ctrl+K)" onClick={() => applyToBlockSelection("[", "](url)", "text") || insertLink()}><Link2 size={13} /></button>
              <button class="tb-btn" title="Horizontal rule" onClick={() => applyToBlockSelection("\n---\n", "", "") || insertHR()}><Minus size={13} /></button>
            </div>
          )}

          {/* ── Error ── */}
          {loadError && <div class="error-msg" style={{ margin: "0.5rem" }}>{loadError}</div>}

          {/* ── Body ── */}
          <div class="note-panel-body">
            {noteType === "text" && schemaVersion >= 1 && boardId && noteId ? (
              <BlockEditor noteId={noteId} boardId={boardId} />
            ) : mode === "raw" ? (
              <textarea
                ref={textareaRef}
                class="note-panel-textarea"
                value={draft}
                onInput={(e) => {
                  setDraft((e.target as HTMLTextAreaElement).value);
                  setDirty(true);
                }}
                onKeyDown={handleKeyDown}
                placeholder={t("editor.notePlaceholder")}
                spellcheck={false}
              />
            ) : (
              <div
                class="note-panel-preview"
                dangerouslySetInnerHTML={{ __html: html }}
              />
            )}
          </div>

          {/* ── Save bar ── */}
          {dirty && (
            <div class="note-panel-footer">
              <button class="btn-primary" onClick={save} disabled={saving}>
                <Save size={13} /> {saving ? t("editor.saving") : t("editor.save")}
              </button>
              <button onClick={() => { setDraft(content); setDirty(false); }}>
                <X size={13} /> {t("editor.discard")}
              </button>
            </div>
          )}

          {/* ── Sharing section ── */}
          {showSharing && (
            <div class="note-panel-sharing">
              <div class="sharing-title">
                <Share2 size={13} /> {t("editor.sharedWith")}
              </div>
              {shares.length === 0 ? (
                <p class="sharing-empty">{t("editor.notSharedYet")}</p>
              ) : (
                <ul class="sharing-list">
                  {shares.map((s) => (
                    <li key={s.shared_with_id} class="sharing-row">
                      <span class="sharing-name">
                        {s.shared_with_name ?? s.shared_with_id.slice(0, 8)}
                      </span>
                      <span class={`perm-badge perm-${s.permission ?? "read"}`}>
                        {s.permission ?? "read"}
                      </span>
                      <button class="btn-icon btn-danger" onClick={() => handleRevoke(s.shared_with_id)}>
                        <X size={12} />
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <form class="sharing-form" onSubmit={handleShare}>
                <input
                  type="text"
                  placeholder={t("editor.shareTargetPlaceholder")}
                  value={shareTarget}
                  onInput={(e) => setShareTarget((e.target as HTMLInputElement).value)}
                />
                <select
                  class="perm-select"
                  value={sharePermission}
                  onChange={(e) => setSharePermission((e.target as HTMLSelectElement).value as "read" | "write" | "delete")}
                >
                  <option value="read">read</option>
                  <option value="write">read+write</option>
                  <option value="delete">read+write+delete</option>
                </select>
                <button class="btn-primary" type="submit" disabled={!shareTarget.trim()}>
                  <UserPlus size={13} />
                </button>
              </form>
              {shareError && <p class="sharing-error">{shareError}</p>}
            </div>
          )}
        </>
      )}
    </aside>
  );
}
