import { useEffect, useState } from "preact/hooks";
import { Layout } from "./components/Layout";
import { NoteList } from "./components/NoteList";
import { DevicesPage } from "./components/DevicesPage";
import { WhoamiPage } from "./components/WhoamiPage";
import { StatsPage } from "./components/StatsPage";
import { SharedNotesPage } from "./components/SharedNotesPage";
import { DeviceRegister } from "./components/DeviceRegister";
import { TagPage } from "./components/TagPage";
import { JournalPage } from "./components/JournalPage";
import { LibraryPage } from "./components/LibraryPage";
import { NoteEditor } from "./components/NoteEditor";
import { selectedNoteId } from "./selectedNote";
import { loadAll as loadTitleIndex } from "./blocks/titleIndex";

type RouteView = "journal" | "library" | "board" | "shared-board" | "devices" | "stats" | "whoami" | "shared" | "register" | "tag";
interface Route { view: RouteView; boardId?: string; tagName?: string; journalDate?: string }

function parseHash(): Route {
  const h = location.hash.replace(/^#\/?/, "");
  if (h === "register") return { view: "register" };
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

function activeRouteKey(route: Route): string {
  if (route.view === "board" && route.boardId) return `board/${route.boardId}`;
  if (route.view === "shared-board" && route.boardId) return `shared-board/${route.boardId}`;
  if (route.view === "tag" && route.tagName) return `tag/${route.tagName}`;
  return route.view;
}

export function App() {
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
    if (!localStorage.getItem("token") && route.view !== "register") {
      location.hash = "#/register";
    }
  }, [route]);

  useEffect(() => {
    if (localStorage.getItem("token")) {
      loadTitleIndex().catch((e) => console.warn("title index load failed", e));
    }
  }, []);

  if (route.view === "register" || !localStorage.getItem("token")) {
    return <DeviceRegister />;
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
