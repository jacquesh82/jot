import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { t } from "../i18n";

interface Props {
  blockId: string;
  onClose: () => void;
}

interface Row {
  identity_id: string;
  permission: "read" | "write" | "delete";
}

export function BlockPermissionsModal({ blockId, onClose }: Props) {
  const [rows, setRows] = useState<Row[]>([]);
  const [identityDraft, setIdentityDraft] = useState("");
  const [permDraft, setPermDraft] = useState<"read" | "write" | "delete">("read");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const list = await api.listBlockPermissions(blockId);
      setRows(list.map((p) => ({ identity_id: p.identity_id, permission: p.permission })));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [blockId]);

  const add = async () => {
    if (!identityDraft.trim()) return;
    setError(null);
    try {
      await api.setBlockPermission(blockId, identityDraft.trim(), permDraft);
      setIdentityDraft("");
      await load();
    } catch (e) {
      setError(String(e));
    }
  };

  const remove = async (idn: string) => {
    setError(null);
    try {
      await api.removeBlockPermission(blockId, idn);
      await load();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div class="block-history-backdrop" onClick={onClose}>
      <div class="block-history-modal" onClick={(e) => e.stopPropagation()}>
        <header>
          <h3>{t("block.permissions.title")}</h3>
          <button onClick={onClose}>✕</button>
        </header>

        <p class="muted">{t("block.permissions.help")}</p>

        {loading && <p class="muted">{t("block.permissions.loading")}</p>}
        {!loading && rows.length === 0 && (
          <p class="muted">{t("block.permissions.empty")}</p>
        )}

        <ul class="block-perm-list">
          {rows.map((r) => (
            <li key={r.identity_id}>
              <span class="bp-identity">{r.identity_id.slice(0, 8)}…</span>
              <span class="bp-perm">{t(`block.permissions.level.${r.permission}`)}</span>
              <button onClick={() => remove(r.identity_id)} class="bp-remove">
                {t("block.permissions.remove")}
              </button>
            </li>
          ))}
        </ul>

        <div class="block-perm-add">
          <input
            type="text"
            placeholder={t("block.permissions.identityPlaceholder")}
            value={identityDraft}
            onInput={(e) => setIdentityDraft((e.target as HTMLInputElement).value)}
          />
          <select
            value={permDraft}
            onChange={(e) =>
              setPermDraft(
                (e.target as HTMLSelectElement).value as "read" | "write" | "delete",
              )
            }
          >
            <option value="read">{t("block.permissions.level.read")}</option>
            <option value="write">{t("block.permissions.level.write")}</option>
            <option value="delete">{t("block.permissions.level.delete")}</option>
          </select>
          <button onClick={add} disabled={!identityDraft.trim()}>
            {t("block.permissions.add")}
          </button>
        </div>

        {error && <p class="error">{error}</p>}
      </div>
    </div>
  );
}
