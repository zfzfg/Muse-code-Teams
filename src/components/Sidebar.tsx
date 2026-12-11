import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Activity, Bot, ChevronDown, LayoutDashboard, Plus, Settings } from "lucide-react";
import { useAppStore, type Page } from "../stores/useAppStore";
import AgentTree from "./AgentTree";
import i18n from "../i18n";

const WIDTH_KEY = "mct-sidebar-width";

function loadWidth(): number {
  try {
    const raw = window.localStorage.getItem(WIDTH_KEY);
    const parsed = raw ? Number.parseInt(raw, 10) : NaN;
    if (Number.isFinite(parsed)) return Math.min(480, Math.max(240, parsed));
  } catch {
    // storage unavailable
  }
  return 320;
}

export default function Sidebar({ showTree }: { showTree: boolean }) {
  const { t } = useTranslation();
  const page = useAppStore((s) => s.page);
  const setPage = useAppStore((s) => s.setPage);
  const setSpawnSheet = useAppStore((s) => s.setSpawnSheet);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);
  const agents = useAppStore((s) => s.agents);
  const [width, setWidth] = useState<number>(() => loadWidth());
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  const isEn = (i18n.language ?? "de").startsWith("en");
  const mod = isEn ? "Ctrl" : "Strg";
  const shift = isEn ? "Shift" : "Umschalt";

  const activeCount = Object.values(agents).filter(
    (a) => a.status === "running" || a.status === "starting",
  ).length;

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (e: PointerEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [menuOpen]);

  if (collapsed) return null;

  const navItems: Array<{ page: Page; label: string; hint: string; Icon: typeof LayoutDashboard }> = [
    { page: "dashboard", label: t("nav.dashboard"), hint: `${mod}+1`, Icon: LayoutDashboard },
    { page: "activity", label: t("nav.activity"), hint: `${mod}+2`, Icon: Activity },
    { page: "settings", label: t("nav.settings"), hint: `${mod}+,`, Icon: Settings },
  ];

  const startResize = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = width;
    const onMove = (ev: MouseEvent) => {
      const next = Math.min(480, Math.max(240, startWidth + (ev.clientX - startX)));
      setWidth(next);
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    // Persist the final width via a second listener capturing the
    // last value from state at mouse-up time.
    const onUpPersist = (ev: MouseEvent) => {
      const next = Math.min(480, Math.max(240, startWidth + (ev.clientX - startX)));
      try {
        window.localStorage.setItem(WIDTH_KEY, String(next));
      } catch {
        // storage unavailable
      }
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mousemove", onUpPersist);
    window.addEventListener(
      "mouseup",
      () => {
        window.removeEventListener("mousemove", onUpPersist);
      },
      { once: true },
    );
    window.addEventListener("mouseup", onUp, { once: true });
  };

  return (
    <aside
      className="relative flex shrink-0 flex-col border-r border-border bg-panel"
      style={{ width }}
      aria-label={t("app.title")}
    >
      <div className="border-b border-border px-3 py-2.5">
        <div className="leading-tight">
          <div className="text-base font-bold tracking-tight">{t("app.title")}</div>
          <div className="text-xs text-fg-muted max-[1199px]:hidden">{t("app.subtitle")}</div>
        </div>
        <nav className="mt-2 flex flex-col gap-0.5" aria-label="Primary">
          {navItems.map(({ page: target, label, hint, Icon }) => (
            <button
              key={target}
              type="button"
              title={`${label} (${hint})`}
              onClick={() => setPage(target)}
              aria-current={page === target ? "page" : undefined}
              className={`flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm font-medium ${
                page === target
                  ? "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900"
                  : "text-zinc-600 hover:bg-zinc-200 hover:text-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
              }`}
            >
              <Icon size={16} strokeWidth={1.75} className="shrink-0" aria-hidden />
              <span className="min-w-0 flex-1 truncate max-[1199px]:hidden">{label}</span>
              <span className="font-mono text-xs text-fg-muted max-[1199px]:hidden">{hint}</span>
            </button>
          ))}
        </nav>
      </div>

      {showTree ? (
        <>
          <div className="flex items-center justify-between px-3 pb-1 pt-2">
            <h2 className="text-xs font-bold uppercase tracking-wider text-fg-muted">
              {t("tree.teams")}
              <span className="ml-2 font-medium normal-case tracking-normal">
                · {t("header.agentsActive", { count: activeCount })}
              </span>
            </h2>
            <div className="relative" ref={menuRef}>
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={menuOpen}
                onClick={() => setMenuOpen((v) => !v)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") setMenuOpen(false);
                }}
                className="flex items-center gap-1 rounded-md border border-zinc-300 px-2 py-1 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800 max-[1199px]:px-1.5"
                title={t("shortcuts.newAgent")}
              >
                <Plus size={14} strokeWidth={1.75} aria-hidden />
                <span className="max-[1199px]:hidden">{t("spawn.title").split(" ").slice(0, 2).join(" ")}</span>
                <ChevronDown size={14} strokeWidth={1.75} aria-hidden className="max-[1199px]:hidden" />
              </button>
              {menuOpen ? (
                <div
                  role="menu"
                  className="absolute right-0 z-30 mt-1 w-64 rounded-lg border border-border bg-panel p-1 shadow-xl"
                >
                  <button
                    type="button"
                    role="menuitem"
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-zinc-100 dark:hover:bg-zinc-800"
                    onClick={() => {
                      setMenuOpen(false);
                      setSpawnSheet("agent");
                    }}
                  >
                    <Bot size={16} strokeWidth={1.75} aria-hidden />
                    <span className="flex-1">{t("shortcuts.newAgent")}</span>
                    <span className="font-mono text-xs text-fg-muted">{mod}+N</span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-zinc-100 dark:hover:bg-zinc-800"
                    onClick={() => {
                      setMenuOpen(false);
                      setSpawnSheet("delegate");
                    }}
                  >
                    <Plus size={16} strokeWidth={1.75} aria-hidden />
                    <span className="flex-1">{t("shortcuts.newDelegation")}</span>
                    <span className="font-mono text-xs text-fg-muted">
                      {mod}+{shift}+N
                    </span>
                  </button>
                </div>
              ) : null}
            </div>
          </div>
          <AgentTree />
        </>
      ) : null}

      <button
        type="button"
        aria-label={t("dashboard.toggleSidebar")}
        title={t("dashboard.toggleSidebar")}
        onMouseDown={startResize}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
            e.preventDefault();
            const next = Math.min(
              480,
              Math.max(240, width + (e.key === "ArrowRight" ? 16 : -16)),
            );
            setWidth(next);
            try {
              window.localStorage.setItem(WIDTH_KEY, String(next));
            } catch {
              // storage unavailable
            }
          }
        }}
        className="absolute inset-y-0 -right-1 w-2 cursor-col-resize touch-none border-0 bg-transparent p-0"
      />
    </aside>
  );
}
