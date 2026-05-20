import { useEffect, useState } from "preact/hooks";
import { Layout } from "./components/Layout";
import { NoteList } from "./components/NoteList";
import { DevicesPage } from "./components/DevicesPage";
import { WhoamiPage } from "./components/WhoamiPage";
import { StatsPage } from "./components/StatsPage";
import { SharedNotesPage } from "./components/SharedNotesPage";
import { Login } from "./components/Login";
import { OauthCallback } from "./components/OauthCallback";
import { TagPage } from "./components/TagPage";
import { JournalPage } from "./components/JournalPage";
import { LibraryPage } from "./components/LibraryPage";
import { NoteEditor } from "./components/NoteEditor";
import { selectedNoteId } from "./selectedNote";
import { loadAll as loadTitleIndex } from "./blocks/titleIndex";
import { loadTokens } from "./auth/tokens";

type RouteView = "journal" | "library" | "board" | "shared-board" | "devices" | "stats" | "whoami" | "shared" | "login" | "oauth-callback" | "tag";
interface Route { view: RouteView; boardId?: string; tagName?: string; journalDate?: string }

/** Return true if the user has a valid OAuth session OR a legacy device JWT. */
function isAuthenticated(): boolean {
  const stored = loadTokens();
  if (stored && (stored.access_token || stored.refresh_token)) return true;
  // Fallback: legacy device JWT still in localStorage.
  return !!localStorage.getItem("token");
}

function parseHash(): Route {
  const h = location.hash.replace(/^#\/?/, "");
  if (h === "login" || h === "register") return { view: "login" };
  if (h === "oauth-callback" || h.startsWith("oauth-callback")) return { view: "oauth-callback" };
  if (h === "devices")  return { view: "devices" };
  if (h === "stats")    return { view: "stats" };
  if (h === "whoami")   return { view: "whoami" };
  if (h === "shared")   return { view: "shared" };
  if (h === "library") return { view: "library" };
  if (h === "journal") return { view: "journal" };
  const m = h.match(/^journal\/(\d{4}-\d{2}-\d{2})$/);
  if (m) return { view: "journal", journalDate: m[1] };
  if (h.startsWith("board/")) return { view: "board", boardId: h.slice(6) };
  if (h.startsWith("shared-board/")) return { view: "shared-board", boardId: h.slice(13) };
  if (h.startsWith("tag/")) return { view: "tag", tagName: decodeURIComponent(h.slice(4)) };
  return { view: "journal" };
}

/**
 * Handle the /oauth/callback path-based redirect (OAuth server redirects to
 * window.location.origin + "/oauth/callback"). We detect it via pathname and
 * render OauthCallback directly, bypassing the hash router.
 */
function isOauthCallbackPath(): boolean {
  return window.location.pathname === "/oauth/callback";
}

function activeRouteKey(route: Route): string {
  if (route.view === "board" && route.boardId) return `board/${route.boardId}`;
  if (route.view === "shared-board" && route.boardId) return `shared-board/${route.boardId}`;
  if (route.view === "tag" && route.tagName) return `tag/${route.tagName}`;
  return route.view;
}

export function App() {
  // Handle OAuth callback at /oauth/callback (path-based, not hash-based).
  if (isOauthCallbackPath()) {
    return <OauthCallback />;
  }

  const [route, setRoute] = useState<Route>(parseHash);
  const [openNoteId, setOpenNoteId] = useState<string | null>(selectedNoteId.value);

  useEffect(() => {
    const off = selectedNoteId.subscribe((v) => setOpenNoteId(v));
    return () => off();
  }, []);

  useEffect(() => {
    const onChange = () => {
      // Sidebar navigation = close the currently open note.
      selectedNoteId.value = null;
      setRoute(parseHash());
    };
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);

  useEffect(() => {
    if (!isAuthenticated() && route.view !== "login" && route.view !== "oauth-callback") {
      location.hash = "#/login";
    }
  }, [route]);

  useEffect(() => {
    if (isAuthenticated()) {
      loadTitleIndex().catch((e) => console.warn("title index load failed", e));
    }
  }, []);

  if (route.view === "login" || !isAuthenticated()) {
    return <Login />;
  }

  return (
    <Layout activeRoute={activeRouteKey(route)}>
      {openNoteId ? (
        <NoteEditor />
      ) : route.view === "board" && route.boardId ? (
        <NoteList boardId={route.boardId} />
      ) : route.view === "shared-board" && route.boardId ? (
        <NoteList boardId={route.boardId} readOnly />
      ) : route.view === "devices" ? (
        <DevicesPage />
      ) : route.view === "stats" ? (
        <StatsPage />
      ) : route.view === "whoami" ? (
        <WhoamiPage />
      ) : route.view === "shared" ? (
        <SharedNotesPage />
      ) : route.view === "tag" && route.tagName ? (
        <TagPage name={route.tagName} />
      ) : route.view === "library" ? (
        <LibraryPage />
      ) : (
        <JournalPage date={route.journalDate} />
      )}
    </Layout>
  );
}
