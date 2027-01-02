import {
  Boxes,
  Bug,
  Compass,
  Hammer,
  LibraryBig,
  PackagePlus,
  Save,
  Settings2,
  SlidersHorizontal,
  Wrench,
  type LucideIcon,
} from "lucide-react";
import moogleLogo from "../assets/logo-mw.png";
import { t } from "../i18n";
import { PRODUCT_NAME } from "../shared/branding";
import { reportUrl } from "../shared/reportUrl";
import type { ActiveView } from "./navigation";

function NavItem({ view, icon: Icon, label, count, notice, active, onOpen }: {
  view: ActiveView;
  icon: LucideIcon;
  label: string;
  count?: number;
  /** Something new is waiting there. */
  notice?: string | undefined;
  active: boolean;
  onOpen: (view: ActiveView) => void;
}) {
  return (
    <button
      className={"nav-item " + (active ? "active" : "")}
      aria-current={active ? "page" : undefined}
      type="button"
      data-controller-home={view === "library" ? true : undefined}
      onClick={() => onOpen(view)}
    >
      <Icon size={18} />
      {label}
      {notice && <span className="nav-notice" title={notice}><span className="sr-only">{notice}</span></span>}
      {count !== undefined && <span className="nav-count">{count}</span>}
    </button>
  );
}

export function Sidebar({ activeView, modCount, hasModUpdates, profileCount, toolCount, hasToolUpdates, version, onOpen }: {
  activeView: ActiveView;
  modCount: number;
  hasModUpdates: boolean;
  profileCount: number;
  toolCount: number;
  hasToolUpdates: boolean;
  version: string;
  onOpen: (view: ActiveView) => void;
}) {
  const item = (view: ActiveView) => ({ view, active: activeView === view, onOpen });
  return (
    <aside className="sidebar">
      <div className="brand">
        <img className="brand-mark" src={moogleLogo} alt="" />
        <div>
          <strong>{PRODUCT_NAME}</strong>
          <span>{t("Gestor de mods KH")}</span>
        </div>
      </div>

      <nav className="primary-nav" aria-label={t("Navegación principal")}>
        <NavItem {...item("library")} icon={LibraryBig} label={t("Biblioteca")} />
        <NavItem {...item("mods")} icon={Boxes} label={t("Mis mods")} count={modCount}
          notice={hasModUpdates ? t("Hay mods con una versión nueva") : undefined} />
        <NavItem {...item("profiles")} icon={SlidersHorizontal} label={t("Perfiles")} count={profileCount} />
        <NavItem {...item("catalog")} icon={Compass} label={t("Catálogo")} />
        <NavItem {...item("source")} icon={PackagePlus} label={t("Añadir mods")} />
        <hr />
        <NavItem {...item("create")} icon={Hammer} label={t("Crear mods")} />
        <NavItem {...item("tools")} icon={Wrench} label={t("Herramientas")} count={toolCount}
          notice={hasToolUpdates ? t("Hay herramientas con una versión nueva") : undefined} />
        <hr />
        <NavItem {...item("saves")} icon={Save} label={t("Editor de partidas")} />
      </nav>

      <div className="sidebar-footer">
        <a className="nav-item" href={reportUrl(version)} target="_blank" rel="noopener noreferrer" title={t("Se abre en GitHub")}>
          <Bug size={18} />
          {t("Informar de un fallo")}
        </a>
        <NavItem {...item("settings")} icon={Settings2} label={t("Ajustes")} />
      </div>
    </aside>
  );
}
