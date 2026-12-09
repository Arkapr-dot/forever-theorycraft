import { useEffect, useRef, useState, type MouseEvent } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  blankDraft,
  failure,
  library,
  toCharacter,
  toDraft,
  type Change,
  type Draft,
  type Profile,
  type Summary,
} from "./characters";
import { GameData, PackCompatibility, type Inspection } from "./GameData";
import { Statistics, type StatSource } from "./Statistics";
import type { Stat } from "./statResults";
import { Editor } from "./Editor";
import { Button, Confirm, Icon, type IconName, type Prompt } from "./ui";

const modules: [string, IconName][] = [
  ["Character Builder", "sheet"],
  ["Theorycraft", "theory"],
  ["FantasyCraft", "fantasy"],
  ["GearCraft", "gear"],
  ["RaidCraft", "raid"],
];
const date = (ms: number) =>
  new Date(ms).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
interface Edit {
  id: string;
  profile: Profile | null;
  draft: Draft;
  initial: string;
}
type Intent =
  | Exclude<Change, { kind: "duplicate" }>
  | Omit<Extract<Change, { kind: "duplicate" }>, "profileId">;

function EmptyLibrary({ create }: { create: () => void }) {
  return (
    <div className="empty">
      <div className="folio-art" aria-hidden="true">
        <div className="plot-grid" />
        <div className="folio-back" />
        <div className="folio">
          <i className="folio-spine" />
          <div className="folio-frame">
            <Icon name="user" size={40} />
            <i />
            <i />
            <i />
          </div>
          <b />
        </div>
        <span className="tick first" />
        <span className="tick last" />
      </div>
      <div className="empty-copy">
        <h3>Create your first character</h3>
        <p>
          Start with a name. Add the values you can see on your character sheet
          and leave anything unknown blank.
        </p>
        <Button tone="gold" icon="plus" onClick={create}>
          Create character
        </Button>
      </div>
    </div>
  );
}

export default function App() {
  const [rows, setRows] = useState<Summary[] | null>(null);
  const [edit, setEdit] = useState<Edit | null>(null);
  const [pack, setPack] = useState<Inspection | null>(null);
  const [statView, setStatView] = useState<"saved" | "demo" | null>(null);
  const [catalog, setCatalog] = useState<Stat[]>([]);
  const [packRefresh, setPackRefresh] = useState(0);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState<ReturnType<typeof failure> | null>(null);
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const [busy, setBusy] = useState(false);
  const working = useRef(false);
  const retry = useRef<{ signature: string; key: string } | null>(null);
  const dirty = edit !== null && JSON.stringify(edit.draft) !== edit.initial;
  const closeState = useRef({ dirty, busy });
  closeState.current = { dirty, busy };
  const top = () => document.querySelector("main")?.scrollTo(0, 0);

  const needsCatalog = !!edit || !!statView;
  useEffect(() => {
    if (!needsCatalog || catalog.length) return;
    let current = true;
    void invoke<Stat[]>("stat_catalog")
      .then((items) => {
        if (current) setCatalog(items);
      })
      .catch((e) => {
        if (current) setError(failure(e));
      });
    return () => {
      current = false;
    };
  }, [needsCatalog, statView, catalog.length]);

  async function work(action: () => Promise<void>) {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError(null);
    setNotice("");
    try {
      await action();
    } catch (e) {
      setError(failure(e));
      top();
    } finally {
      working.current = false;
      setBusy(false);
    }
  }
  async function refresh() {
    try {
      setRows(await library.list());
    } catch (e) {
      setRows(null);
      throw e;
    }
  }
  useEffect(() => {
    void work(refresh);
  }, []);
  useEffect(() => {
    const unload = (e: BeforeUnloadEvent) => {
      if (closeState.current.dirty || working.current) {
        e.preventDefault();
        e.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", unload);
    let disposed = false;
    let unlisten: (() => void) | undefined;
    if (isTauri()) {
      const win = getCurrentWindow();
      win
        .onCloseRequested((e) => {
          if (working.current) {
            e.preventDefault();
            return;
          }
          if (!closeState.current.dirty) return;
          e.preventDefault();
          setPrompt({
            title: "Discard unsaved changes?",
            body: "Closing the window will discard this draft.",
            confirm: "Discard and close",
            action: () => {
              setPrompt(null);
              closeState.current.dirty = false;
              void win.destroy().catch((reason) => setError(failure(reason)));
            },
          });
        })
        .then((stop) => {
          if (disposed) stop();
          else unlisten = stop;
        })
        .catch((reason) => setError(failure(reason)));
    }
    return () => {
      disposed = true;
      unlisten?.();
      window.removeEventListener("beforeunload", unload);
    };
  }, []);

  function guard(action: () => void, opener?: HTMLElement) {
    if (working.current) return;
    if (!dirty) {
      action();
      return;
    }
    setPrompt({
      title: "Discard unsaved changes?",
      opener,
      body: "Your last saved revision will remain available in the character library.",
      confirm: "Discard changes",
      action: () => {
        setPrompt(null);
        action();
      },
    });
  }
  function begin(profile: Profile | null = null) {
    setStatView(null);
    const draft = profile ? toDraft(profile.document) : blankDraft();
    setEdit({
      id: profile?.id ?? crypto.randomUUID(),
      profile,
      draft,
      initial: JSON.stringify(draft),
    });
    setNotice("");
    setError(null);
    top();
  }
  function home(event: MouseEvent<HTMLButtonElement>) {
    guard(() => {
      setStatView(null);
      setEdit(null);
      top();
      void work(refresh);
    }, event.currentTarget);
  }
  function open(id: string) {
    guard(() => void work(async () => begin(await library.open(id))));
  }
  async function mutate(intent: Intent) {
    const signature = JSON.stringify(intent);
    if (retry.current?.signature !== signature)
      retry.current = { signature, key: crypto.randomUUID() };
    const key = retry.current.key;
    const change =
      intent.kind === "duplicate" ? { ...intent, profileId: key } : intent;
    const result = await library.change(key, change);
    retry.current = null;
    return result;
  }
  function save() {
    if (!edit) return;
    void work(async () => {
      const document = toCharacter(edit.draft);
      await mutate({
        kind: "save",
        profileId: edit.id,
        expectedRevision: edit.profile?.revisionId ?? null,
        document,
      });
      setEdit(null);
      setNotice(document.name + " saved.");
      top();
      await refresh();
    });
  }
  function duplicate(row: Summary) {
    void work(async () => {
      const copy = await mutate({
        kind: "duplicate",
        sourceId: row.id,
        expectedRevision: row.revisionId,
      });
      setNotice((copy?.document.name ?? "Character copy") + " created.");
      await refresh();
    });
  }
  function remove(row: Summary) {
    setPrompt({
      title: "Delete " + row.name + "?",
      body: "This permanently deletes this character and its saved revisions from this device.",
      confirm: "Delete character",
      action: () => {
        setPrompt(null);
        void work(async () => {
          await mutate({
            kind: "delete",
            profileId: row.id,
            expectedRevision: row.revisionId,
          });
          setNotice(row.name + " deleted.");
          await refresh();
        });
      },
    });
  }
  function reloadStatInputs() {
    if (!edit?.profile) return;
    const id = edit.profile.id;
    void work(async () => {
      setPack(null);
      setPackRefresh((n) => n + 1);
      const profile = await library.open(id);
      begin(profile);
      setStatView("saved");
    });
  }
  const statSource: StatSource | null =
    statView === "demo"
      ? { kind: "demo" }
      : statView === "saved" && edit?.profile
        ? { kind: "saved", profile: edit.profile, pack }
        : null;
  const editingTitle = edit?.profile
    ? edit.profile.document.name
    : "New character";

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="wordmark">
          <span>Forever</span>
          <strong>Theorycraft</strong>
        </div>
        <div className="nav-caption">Workspace</div>
        <nav aria-label="Product modules">
          {modules.map(([label, icon], i) => (
            <button
              key={label}
              type="button"
              className={"nav-item" + (i === 0 ? " active" : "")}
              aria-current={i === 0 ? "page" : undefined}
              disabled={i !== 0 || busy}
              title={i === 0 ? label : label + " · Unavailable"}
              onClick={home}
            >
              <Icon name={icon} />
              <span>{label}</span>
              {i !== 0 && (
                <span className="lock">
                  <Icon name="lock" size={13} />
                  <span className="sr-only">Unavailable</span>
                </span>
              )}
            </button>
          ))}
        </nav>
        <div className="side-foot">
          <p>
            Your fantasy.
            <br />
            Your build.
            <br />
            <em>Your rules.</em>
          </p>
          <span>Version 0.2.0</span>
        </div>
      </aside>
      <main>
        <div className="topbar">
          <div className="crumb">
            <Icon name="library" size={15} />
            <span>Workspace</span>
            <i>/</i>Character Builder
          </div>
          <span className="local">
            <i /> Local workspace
          </span>
        </div>
        <div className="content">
          {(edit || statView) && (
            <button className="text-button back" disabled={busy} onClick={home}>
              <Icon name="back" size={15} />
              Character library
            </button>
          )}
          <header
            className={
              edit || statView ? "page-title editor-title" : "page-title"
            }
          >
            <div>
              <h1>
                {statView === "demo"
                  ? "Gigglex Manaflex"
                  : edit
                    ? editingTitle
                    : "Character Builder"}
              </h1>
              <p>
                {statView === "demo"
                  ? "Calculated statistics · Level 1 Gnome Mage"
                  : statView === "saved"
                    ? "Calculated statistics · Saved character revision"
                    : edit
                      ? "Manual character sheet"
                      : "Manage your characters and their observed stats."}
              </p>
            </div>
            <div className="actions">
              {statView === "demo" ? (
                <span className="demo-label">Synthetic demonstration</span>
              ) : statView === "saved" ? (
                <Button
                  icon="pen"
                  disabled={busy}
                  onClick={() => {
                    setStatView(null);
                    top();
                  }}
                >
                  Manual sheet
                </Button>
              ) : edit ? (
                <>
                  {edit.profile && (
                    <Button
                      icon="theory"
                      disabled={busy || dirty}
                      title={
                        dirty
                          ? "Save your changes to calculate this revision."
                          : undefined
                      }
                      onClick={() => {
                        setStatView("saved");
                        top();
                      }}
                    >
                      Calculated stats
                    </Button>
                  )}
                  <Button disabled={busy} onClick={home}>
                    Cancel
                  </Button>
                  <Button
                    icon="check"
                    tone="gold"
                    disabled={busy}
                    onClick={save}
                  >
                    Save character
                  </Button>
                </>
              ) : (
                <>
                  <Button
                    icon="theory"
                    disabled={busy}
                    onClick={() => {
                      setStatView("demo");
                      setNotice("");
                      setError(null);
                      top();
                    }}
                  >
                    Synthetic demo
                  </Button>
                  <Button
                    tone="gold"
                    icon="plus"
                    disabled={busy || rows === null}
                    onClick={() => begin()}
                  >
                    New character
                  </Button>
                </>
              )}
            </div>
          </header>
          {error && (
            <div role="alert" className="alert">
              <div>{error.message}</div>
              {edit &&
                (error.kind === "conflict" || error.kind === "missing") && (
                  <Button
                    onClick={() => {
                      setEdit({
                        ...edit,
                        id: crypto.randomUUID(),
                        profile: null,
                        initial: "",
                      });
                      setError(null);
                    }}
                  >
                    Keep draft as new character
                  </Button>
                )}
              {!edit && rows !== null && (
                <Button onClick={() => void work(refresh)}>
                  Refresh library
                </Button>
              )}
            </div>
          )}
          {notice && (
            <p role="status" className="notice">
              <Icon name="check" size={16} />
              {notice}
            </p>
          )}
          {edit && !statView && (
            <PackCompatibility
              build={pack?.manifest.build ?? null}
              characterBuild={edit.draft.context.gameBuild ?? ""}
            />
          )}
          {statSource ? (
            <Statistics
              key={
                statSource.kind === "demo"
                  ? "demo"
                  : [
                      statSource.profile.id,
                      statSource.profile.revisionId,
                      statSource.pack?.manifest.digest,
                      packRefresh,
                    ].join("/")
              }
              source={statSource}
              catalog={catalog}
              reload={reloadStatInputs}
            />
          ) : edit ? (
            <div className="editor-layout">
              <Editor
                catalog={catalog}
                draft={edit.draft}
                busy={busy}
                change={(draft) => setEdit({ ...edit, draft })}
              />
              <aside className="sheet-side">
                <h3>On this sheet</h3>
                <a href="#identity">Identity</a>
                <a href="#sheet">Sheet observations</a>
                <a href="#context">Observation context</a>
                <a href="#components">Component inventories</a>
                <hr />
                <span className="local">
                  <i />
                  {dirty
                    ? "Unsaved changes"
                    : edit.profile
                      ? "Saved locally"
                      : "New draft"}
                </span>
                {edit.profile && (
                  <dl>
                    <dt>Created</dt>
                    <dd>{date(edit.profile.createdMs)}</dd>
                    <dt>Last saved</dt>
                    <dd>{date(edit.profile.modifiedMs)}</dd>
                  </dl>
                )}
              </aside>
            </div>
          ) : (
            <section
              className="panel library-panel"
              aria-labelledby="library-title"
            >
              <header className="library-head">
                <div className="section-title">
                  <Icon name="library" />
                  <h2 id="library-title">Character library</h2>
                </div>
                {rows !== null && (
                  <span className="count">
                    {rows.length}{" "}
                    {rows.length === 1 ? "character" : "characters"}
                  </span>
                )}
              </header>
              {rows === null ? (
                <div className="pending">
                  {busy ? (
                    "Opening local library…"
                  ) : (
                    <Button onClick={() => void work(refresh)}>
                      Retry opening library
                    </Button>
                  )}
                </div>
              ) : rows.length === 0 ? (
                <EmptyLibrary create={() => begin()} />
              ) : (
                <ul className="roster">
                  {rows.map((row) => (
                    <li key={row.id}>
                      <button
                        className="entry"
                        disabled={busy}
                        onClick={() => open(row.id)}
                      >
                        <span className="initial">
                          {Array.from(row.name)[0]}
                        </span>
                        <span className="entry-name">
                          <strong>{row.name}</strong>
                          <small>
                            {[
                              row.race,
                              row.className,
                              row.level !== null ? "Level " + row.level : null,
                            ]
                              .filter(Boolean)
                              .join(" · ") || "Manual character"}
                          </small>
                        </span>
                        <span className="saved-date">
                          Saved {date(row.modifiedMs)}
                        </span>
                        <Icon name="chevron" size={15} />
                      </button>
                      <div className="row-actions">
                        <button
                          className="icon-btn"
                          disabled={busy}
                          aria-label={"Duplicate " + row.name}
                          title="Duplicate character"
                          onClick={() => duplicate(row)}
                        >
                          <Icon name="copy" />
                        </button>
                        <button
                          className="icon-btn"
                          disabled={busy}
                          aria-label={"Delete " + row.name}
                          title="Delete character"
                          onClick={() => remove(row)}
                        >
                          <Icon name="trash" />
                        </button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          )}
          {statView !== "demo" && (
            <GameData key={packRefresh} onActivePack={setPack} />
          )}
          {!edit && !statView && (
            <div className="local-foot">
              <Icon name="drive" size={16} /> Stored on this device
            </div>
          )}
        </div>
      </main>
      {prompt && <Confirm prompt={prompt} cancel={() => setPrompt(null)} />}
    </div>
  );
}
