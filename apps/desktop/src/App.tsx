import {
  ArrowDown,
  ArrowUp,
  Boxes,
  CheckCircle2,
  ChevronRight,
  CircleAlert,
  FileArchive,
  FolderOpen,
  Gamepad2,
  HardDrive,
  Layers3,
  LibraryBig,
  ListTree,
  PackagePlus,
  Plus,
  Power,
  RefreshCw,
  Search,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  TriangleAlert,
  DownloadCloud,
  X,
} from "lucide-react";
import { PRODUCT_NAME, PRODUCT_TAGLINE } from "./branding";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  activateModProfile,
  assignModToProfile,
  chooseInstallationRoot,
  chooseModPackage,
  createModProfile,
  discoverInstallations,
  importModPackage,
  loadModLibrary,
  loadProfileState,
  moveProfileMod,
  previewProfilePlan,
  removeModPackage,
  resolveModProfile,
  setProfileModEnabled,
  validateManualInstallation,
} from "./api";
import type {
  DiscoveryResponse,
  InstallationCandidate,
  ModSummary,
  PatchOperationPreview,
  PatchPlanPreview,
  ProfileState,
  ProfileSummary,
  ResolutionIssue,
  ResolutionReport,
  ProductSlot,
} from "./types";
import { useControllerNavigation } from "./useControllerNavigation";
import {
  checkForClientUpdate,
  downloadPercent,
  installClientUpdate,
  type ClientUpdateInfo,
  type DownloadProgress,
} from "./updates";

const gameLabels: Record<string, string> = {
  "kh1-final-mix": "KINGDOM HEARTS FINAL MIX",
  "kh-re-chain-of-memories": "Re:Chain of Memories",
  "kh2-final-mix": "KINGDOM HEARTS II FINAL MIX",
  "kh-birth-by-sleep-final-mix": "Birth by Sleep FINAL MIX",
  "kh-dream-drop-distance-hd": "Dream Drop Distance HD",
  "kh-0.2-birth-by-sleep": "Birth by Sleep 0.2",
  "kh3-remind": "KINGDOM HEARTS III + Re Mind",
};

const emptyProfileState: ProfileState = {
  activeProfile: null,
  profiles: [],
};

function App() {
  const [data, setData] = useState<DiscoveryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyProduct, setBusyProduct] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [mods, setMods] = useState<ModSummary[]>([]);
  const [profileState, setProfileState] =
    useState<ProfileState>(emptyProfileState);
  const [profileBusy, setProfileBusy] = useState(false);
  const [resolution, setResolution] = useState<ResolutionReport | null>(null);
  const [planPreview, setPlanPreview] = useState<PatchPlanPreview | null>(null);
  const [planning, setPlanning] = useState(false);
  const [clientUpdate, setClientUpdate] = useState<ClientUpdateInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<DownloadProgress | null>(null);
  const [updating, setUpdating] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const goBack = useCallback(() => {
    if (error) {
      setError(null);
      return;
    }
    const home = document.querySelector<HTMLButtonElement>(
      "[data-controller-home]",
    );
    home?.focus();
    document.querySelector<HTMLElement>(".content")?.scrollTo({
      top: 0,
      behavior: "smooth",
    });
  }, [error]);
  const controllerConnected = useControllerNavigation(goBack);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await discoverInstallations());
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    void loadModLibrary()
      .then(setMods)
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : String(reason)),
      );
    void loadProfileState()
      .then(setProfileState)
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : String(reason)),
      );
  }, [refresh]);

  useEffect(() => {
    if (
      import.meta.env.DEV &&
      new URLSearchParams(window.location.search).has("preview-update")
    ) {
      setClientUpdate({
        currentVersion: "0.1.0",
        version: "0.1.42",
        notes: "Mejoras de compatibilidad, estabilidad y navegación con mando.",
        date: "2026-08-29T00:00:00Z",
      });
      return;
    }

    let cancelled = false;
    void checkForClientUpdate()
      .then((update) => {
        if (!cancelled) setClientUpdate(update);
      })
      .catch(() => {
        // Development builds may intentionally have no updater endpoint.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function installAvailableUpdate() {
    setUpdating(true);
    setUpdateError(null);
    try {
      await installClientUpdate(setUpdateProgress);
    } catch (reason) {
      setUpdateError(reason instanceof Error ? reason.message : String(reason));
      setUpdating(false);
    }
  }

  const activeProfile = useMemo(
    () =>
      profileState.profiles.find(
        (profile) => profile.id === profileState.activeProfile,
      ) ?? null,
    [profileState],
  );

  useEffect(() => {
    setPlanPreview(null);
    if (!profileState.activeProfile) {
      setResolution(null);
      return;
    }
    let cancelled = false;
    void resolveModProfile(profileState.activeProfile)
      .then((report) => {
        if (!cancelled) setResolution(report);
      })
      .catch((reason: unknown) => {
        if (!cancelled) {
          setError(reason instanceof Error ? reason.message : String(reason));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [profileState]);

  async function generatePlanPreview(profileId: string) {
    setPlanning(true);
    setProfileBusy(true);
    setPlanPreview(null);
    setError(null);
    try {
      setPlanPreview(await previewProfilePlan(profileId));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setPlanning(false);
      setProfileBusy(false);
    }
  }

  const validatedCount = useMemo(
    () =>
      data?.products.filter((product) =>
        product.installations.some(
          (installation) => installation.validation.state === "validated",
        ),
      ).length ?? 0,
    [data],
  );

  async function selectManualRoot(product: ProductSlot) {
    setBusyProduct(product.id);
    setError(null);
    try {
      const root = await chooseInstallationRoot();
      if (!root) {
        return;
      }
      const result = await validateManualInstallation(product.id, root);
      const manual: InstallationCandidate = {
        store: "Manual",
        version: "Selección local",
        root: result.root,
        validation: result.validation,
      };
      setData((current) => {
        if (!current) {
          return current;
        }
        const products = current.products.map((slot) =>
          slot.id === product.id
            ? {
                ...slot,
                installations: [
                  ...slot.installations.filter(
                    (installation) => installation.store !== "Manual",
                  ),
                  manual,
                ],
              }
            : slot,
        );
        return {
          ...current,
          detectedCount: products.filter(
            (slot) => slot.installations.length > 0,
          ).length,
          products,
        };
      });
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyProduct(null);
    }
  }

  async function importMod() {
    setImporting(true);
    setError(null);
    try {
      const path = await chooseModPackage();
      if (!path) {
        return;
      }
      const summary = await importModPackage(path);
      setMods((current) => [
        ...current.filter((item) => item.path !== summary.path),
        summary,
      ]);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setImporting(false);
    }
  }

  async function removeMod(mod: ModSummary) {
    setError(null);
    try {
      setMods(await removeModPackage(mod.id, mod.version));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  async function changeProfiles(action: () => Promise<ProfileState>) {
    setProfileBusy(true);
    setError(null);
    try {
      setProfileState(await action());
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setProfileBusy(false);
    }
  }

  function addModToActiveProfile(mod: ModSummary) {
    if (!activeProfile) {
      setError("Crea o selecciona un perfil antes de añadir mods");
      return;
    }
    const variant = compatibleVariant(mod, activeProfile);
    if (!variant) {
      setError("Este mod no contiene una variante compatible con el perfil");
      return;
    }
    void changeProfiles(() =>
      assignModToProfile(
        activeProfile.id,
        mod.id,
        mod.version,
        variant.id,
      ),
    );
  }

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            MW
          </div>
          <div>
            <strong>{PRODUCT_NAME}</strong>
            <span>{PRODUCT_TAGLINE}</span>
          </div>
        </div>

        <nav className="primary-nav" aria-label="Navegación principal">
          <button
            className="nav-item active"
            type="button"
            data-controller-home
            onClick={() =>
              document.querySelector<HTMLElement>(".content")?.scrollTo({
                top: 0,
                behavior: "smooth",
              })
            }
          >
            <LibraryBig size={18} />
            Biblioteca
          </button>
          <button
            className="nav-item"
            type="button"
            onClick={() =>
              document.getElementById("mods")?.scrollIntoView({
                behavior: "smooth",
              })
            }
          >
            <Boxes size={18} />
            Mis mods
            <span className="nav-count">{mods.length}</span>
          </button>
          <button
            className="nav-item"
            type="button"
            onClick={() =>
              document.getElementById("profiles")?.scrollIntoView({
                behavior: "smooth",
              })
            }
          >
            <SlidersHorizontal size={18} />
            Perfiles
            <span className="nav-count">{profileState.profiles.length}</span>
          </button>
        </nav>

        <div className="sidebar-footer">
          <div className="safety-note">
            <ShieldCheck size={18} />
            <div>
              <strong>Modo seguro</strong>
              <span>Las escrituras están desactivadas</span>
            </div>
          </div>
          <button className="nav-item settings" type="button" disabled>
            <Settings2 size={18} />
            Ajustes
          </button>
        </div>
      </aside>

      <main className="content">
        <header className="topbar">
          <div className="search-shell" aria-hidden="true">
            <Search size={17} />
            <span>Buscar juegos y mods…</span>
            <kbd>Ctrl K</kbd>
          </div>
          <div className="topbar-actions">
            <span
              className={
                "controller-badge " + (controllerConnected ? "connected" : "")
              }
              aria-live="polite"
            >
              <Gamepad2 size={14} />
              {controllerConnected ? "Mando conectado" : "Mando listo"}
            </span>
            <span className="local-badge">
              <span className="status-dot" />
              Solo local
            </span>
            <button
              className="icon-button"
              type="button"
              onClick={() => void refresh()}
              disabled={loading}
              aria-label="Volver a detectar instalaciones"
              title="Volver a detectar"
            >
              <RefreshCw className={loading ? "spinning" : ""} size={18} />
            </button>
          </div>
        </header>

        <div className="page">
          {clientUpdate && (
            <UpdateBanner
              update={clientUpdate}
              progress={updateProgress}
              busy={updating}
              error={updateError}
              onInstall={() => void installAvailableUpdate()}
            />
          )}
          <section className="hero">
            <div>
              <div className="eyebrow">
                <Sparkles size={15} />
                Biblioteca local
              </div>
              <h1>Tus juegos, listos para los mods.</h1>
              <p>
                Detectamos las tres instalaciones de PC sin extraer el juego.
                Selecciona una carpeta manualmente si no aparece.
              </p>
            </div>
            <div className="hero-stats" aria-label="Resumen de instalaciones">
              <div>
                <strong>{data?.detectedCount ?? "—"}</strong>
                <span>detectadas</span>
              </div>
              <div>
                <strong>{validatedCount}</strong>
                <span>validadas</span>
              </div>
              <div>
                <strong>3</strong>
                <span>productos</span>
              </div>
            </div>
          </section>

          <section className="milestone-banner">
            <div className="milestone-icon">
              <ShieldCheck size={19} />
            </div>
            <div>
              <strong>Hito de detección en modo lectura</strong>
              <span>
                El gestor aún no modifica instalaciones. Primero verificamos
                cada build de forma independiente.
              </span>
            </div>
            <span className="phase-pill">Fase 1</span>
          </section>

          {error && (
            <div className="error-banner" role="alert">
              <CircleAlert size={19} />
              <span>{error}</span>
              <button type="button" onClick={() => setError(null)}>
                Cerrar
              </button>
            </div>
          )}

          <div className="section-heading">
            <div>
              <h2>Instalaciones</h2>
              <p>Steam, Epic y carpetas seleccionadas manualmente.</p>
            </div>
            <button
              className="secondary-button"
              type="button"
              onClick={() => void refresh()}
              disabled={loading}
            >
              <RefreshCw className={loading ? "spinning" : ""} size={16} />
              Detectar de nuevo
            </button>
          </div>

          <section className="product-grid" aria-busy={loading}>
            {loading && !data
              ? Array.from({ length: 3 }, (_, index) => (
                  <div className="product-card skeleton-card" key={index}>
                    <div className="skeleton art-skeleton" />
                    <div className="skeleton line wide" />
                    <div className="skeleton line" />
                    <div className="skeleton panel-skeleton" />
                  </div>
                ))
              : data?.products.map((product, index) => (
                  <ProductCard
                    key={product.id}
                    product={product}
                    index={index}
                    busy={busyProduct === product.id}
                    onSelect={() => void selectManualRoot(product)}
                  />
                ))}
          </section>

          <section className="mods-section" id="mods">
            <div className="section-heading mods-heading">
              <div>
                <h2>Mods importados</h2>
                <p>
                  Lectura segura de metadatos. El contenido no se extrae ni se
                  instala.
                </p>
              </div>
              <button
                className="primary-button"
                type="button"
                onClick={() => void importMod()}
                disabled={importing}
              >
                {importing ? (
                  <RefreshCw className="spinning" size={16} />
                ) : (
                  <PackagePlus size={16} />
                )}
                Importar .khmod
              </button>
            </div>

            {mods.length ? (
              <div className="mod-list">
                {mods.map((mod) => (
                  <ModRow
                    key={mod.path}
                    mod={mod}
                    activeProfile={activeProfile}
                    busy={profileBusy}
                    onAssign={() => addModToActiveProfile(mod)}
                    onRemove={() => void removeMod(mod)}
                  />
                ))}
              </div>
            ) : (
              <div className="empty-mods">
                <div className="empty-mod-icon">
                  <FileArchive size={23} />
                </div>
                <div>
                  <strong>Aún no has importado mods</strong>
                  <span>
                    Abre un paquete .khmod para revisar su autor, versión,
                    juegos y operaciones.
                  </span>
                </div>
                <button
                  className="secondary-button"
                  type="button"
                  onClick={() => void importMod()}
                  disabled={importing}
                >
                  Seleccionar paquete
                </button>
              </div>
            )}
          </section>

          <section className="profiles-section" id="profiles">
            <div className="section-heading profiles-heading">
              <div>
                <h2>Perfiles</h2>
                <p>
                  Agrupa mods por colección. Todavía no se escribirá nada en el
                  juego.
                </p>
              </div>
              <div className="profile-create-actions">
                {data?.products.map((product) => (
                  <button
                    className="secondary-button"
                    type="button"
                    key={product.id}
                    disabled={profileBusy}
                    onClick={() =>
                      void changeProfiles(() => createModProfile(product.id))
                    }
                  >
                    <Plus size={15} />
                    {shortProductName(product.id)}
                  </button>
                ))}
              </div>
            </div>

            {profileState.profiles.length ? (
              <div className="profile-grid">
                {profileState.profiles.map((profile) => (
                  <ProfileCard
                    key={profile.id}
                    profile={profile}
                    active={profile.id === profileState.activeProfile}
                    busy={profileBusy}
                    onActivate={() =>
                      void changeProfiles(() =>
                        activateModProfile(profile.id),
                      )
                    }
                    onToggle={(modId, enabled) =>
                      void changeProfiles(() =>
                        setProfileModEnabled(profile.id, modId, enabled),
                      )
                    }
                    onMove={(modId, direction) =>
                      void changeProfiles(() =>
                        moveProfileMod(profile.id, modId, direction),
                      )
                    }
                  />
                ))}
              </div>
            ) : (
              <div className="empty-profiles">
                <SlidersHorizontal size={23} />
                <div>
                  <strong>Crea tu primer perfil</strong>
                  <span>
                    Elige una de las tres colecciones. Podrás manejarlo con
                    D-pad, A y B.
                  </span>
                </div>
              </div>
            )}
            {activeProfile && resolution && (
              <ResolutionPanel
                report={resolution}
                busy={planning}
                hasPreview={planPreview !== null}
                onPreview={() => void generatePlanPreview(activeProfile.id)}
              />
            )}
            {planPreview && <PlanPreviewPanel preview={planPreview} />}
          </section>

          {!!data?.warnings.length && (
            <details className="warning-panel">
              <summary>
                <CircleAlert size={17} />
                {data.warnings.length} avisos de detección
              </summary>
              <ul>
                {data.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
            </details>
          )}
        </div>
      </main>
    </div>
  );
}

function UpdateBanner({
  update,
  progress,
  busy,
  error,
  onInstall,
}: {
  update: ClientUpdateInfo;
  progress: DownloadProgress | null;
  busy: boolean;
  error: string | null;
  onInstall: () => void;
}) {
  const percent = progress ? downloadPercent(progress) : null;
  return (
    <section className="update-banner" role="alert" aria-live="polite">
      <div className="update-icon" aria-hidden="true">
        <DownloadCloud size={22} />
      </div>
      <div className="update-copy">
        <span>ACTUALIZACIÓN DISPONIBLE</span>
        <strong>
          {PRODUCT_NAME} {update.version} ya está listo
        </strong>
        <p>
          {error ??
            update.notes ??
            `Versión instalada: ${update.currentVersion}. Descarga firmada y verificada por Tauri.`}
        </p>
        {busy && (
          <div className="update-progress" aria-label="Progreso de actualización">
            <span style={{ width: `${percent ?? 12}%` }} />
          </div>
        )}
      </div>
      <button type="button" disabled={busy} onClick={onInstall}>
        {busy ? (
          <RefreshCw className="spinning" size={16} />
        ) : (
          <DownloadCloud size={16} />
        )}
        {busy
          ? percent === null
            ? "Descargando…"
            : `Descargando ${percent}%`
          : error
            ? "Reintentar"
            : "Actualizar ahora"}
      </button>
    </section>
  );
}

function ModRow({
  mod,
  activeProfile,
  busy,
  onAssign,
  onRemove,
}: {
  mod: ModSummary;
  activeProfile: ProfileSummary | null;
  busy: boolean;
  onAssign: () => void;
  onRemove: () => void;
}) {
  const operations = mod.variants.reduce(
    (total, variant) => total + variant.operationCount,
    0,
  );
  const games = Array.from(
    new Set(mod.variants.flatMap((variant) => variant.games)),
  );
  const alreadyAssigned =
    activeProfile?.mods.some((selection) => selection.id === mod.id) ?? false;
  const canAssign = !!activeProfile && !!compatibleVariant(mod, activeProfile);
  return (
    <article className="mod-row">
      <div className="mod-file-icon">
        <FileArchive size={20} />
      </div>
      <div className="mod-main">
        <div className="mod-title">
          <strong>{mod.name}</strong>
          <span>{mod.version}</span>
          <span className="inspected-pill">
            <ShieldCheck size={12} />
            Verificado
          </span>
        </div>
        <p>{mod.authors.join(", ")}</p>
        <small title={mod.path}>{mod.path}</small>
      </div>
      <div className="mod-metrics">
        <div>
          <strong>{games.length}</strong>
          <span>juegos</span>
        </div>
        <div>
          <strong>{mod.variants.length}</strong>
          <span>variantes</span>
        </div>
        <div>
          <strong>{operations}</strong>
          <span>operaciones</span>
        </div>
      </div>
      <button
        className="assign-mod"
        type="button"
        onClick={onAssign}
        disabled={busy || !canAssign || alreadyAssigned}
      >
        <Plus size={15} />
        {alreadyAssigned ? "Añadido" : "Añadir"}
      </button>
      <button
        className="remove-mod"
        type="button"
        onClick={onRemove}
        aria-label={"Quitar " + mod.name}
        title="Quitar de la biblioteca"
      >
        <X size={16} />
      </button>
    </article>
  );
}

function ProfileCard({
  profile,
  active,
  busy,
  onActivate,
  onToggle,
  onMove,
}: {
  profile: ProfileSummary;
  active: boolean;
  busy: boolean;
  onActivate: () => void;
  onToggle: (modId: string, enabled: boolean) => void;
  onMove: (modId: string, direction: "earlier" | "later") => void;
}) {
  const enabledCount = profile.mods.filter((mod) => mod.enabled).length;
  return (
    <article className={"profile-card " + (active ? "active" : "")}>
      <div className="profile-card-header">
        <div>
          <span>{shortProductName(profile.productId)}</span>
          <h3>{profile.name}</h3>
        </div>
        <button
          className={active ? "active-profile-button" : "secondary-button"}
          type="button"
          disabled={busy || active}
          onClick={onActivate}
        >
          {active ? "Activo" : "Usar perfil"}
        </button>
      </div>
      <div className="profile-summary">
        <span>{profile.mods.length} mods</span>
        <span>{enabledCount} activos</span>
        <span>{profile.edition}</span>
      </div>
      {profile.mods.length ? (
        <div className="profile-mod-list">
          {profile.mods.map((mod, index) => (
            <div className="profile-mod-row" key={mod.id}>
              <div className="priority-controls">
                <button
                  type="button"
                  disabled={busy || index === 0}
                  onClick={() => onMove(mod.id, "earlier")}
                  aria-label={"Mover " + mod.name + " antes"}
                >
                  <ArrowUp size={14} />
                </button>
                <button
                  type="button"
                  disabled={busy || index === profile.mods.length - 1}
                  onClick={() => onMove(mod.id, "later")}
                  aria-label={"Mover " + mod.name + " después"}
                >
                  <ArrowDown size={14} />
                </button>
              </div>
              <div>
                <strong>{mod.name}</strong>
                <span>
                  Prioridad {mod.priority + 1} · {mod.version} · {mod.variantId}
                </span>
              </div>
              <button
                className={"power-button " + (mod.enabled ? "enabled" : "")}
                type="button"
                disabled={busy}
                onClick={() => onToggle(mod.id, !mod.enabled)}
                aria-label={
                  (mod.enabled ? "Desactivar " : "Activar ") + mod.name
                }
              >
                <Power size={15} />
                {mod.enabled ? "Activo" : "Inactivo"}
              </button>
            </div>
          ))}
        </div>
      ) : (
        <p className="profile-empty-copy">
          Selecciona “Añadir” en un mod compatible.
        </p>
      )}
    </article>
  );
}

function ResolutionPanel({
  report,
  busy,
  hasPreview,
  onPreview,
}: {
  report: ResolutionReport;
  busy: boolean;
  hasPreview: boolean;
  onPreview: () => void;
}) {
  const ready = report.issues.length === 0;
  return (
    <div
      className={"resolution-panel " + (ready ? "ready" : "blocked")}
      role={ready ? "status" : "alert"}
    >
      <div className="resolution-title">
        {ready ? <CheckCircle2 size={19} /> : <TriangleAlert size={19} />}
        <div>
          <strong>
            {ready
              ? "Perfil listo para generar el plan"
              : `${report.issues.length} problemas bloquean el plan`}
          </strong>
          <span>
            {report.ordered.length} mods activos en orden determinista
          </span>
        </div>
      </div>
      {!ready && (
        <ul>
          {report.issues.map((issue, index) => (
            <li key={issue.kind + index}>{describeIssue(issue)}</li>
          ))}
        </ul>
      )}
      {ready && (
        <button
          className="plan-preview-button"
          type="button"
          disabled={busy}
          onClick={onPreview}
        >
          {busy ? (
            <RefreshCw className="spinning" size={15} />
          ) : (
            <ListTree size={15} />
          )}
          {busy
            ? "Verificando paquetes…"
            : hasPreview
              ? "Regenerar vista previa"
              : "Generar vista previa"}
        </button>
      )}
    </div>
  );
}

function PlanPreviewPanel({ preview }: { preview: PatchPlanPreview }) {
  return (
    <section className="plan-preview-panel" aria-labelledby="plan-preview-title">
      <div className="plan-preview-heading">
        <div>
          <span className="section-kicker">PATCHPLAN VERIFICADO</span>
          <h3 id="plan-preview-title">Vista previa determinista</h3>
        </div>
        <div className="plan-metrics">
          <span>
            <strong>{preview.operationCount}</strong> operaciones
          </span>
          <span>
            <strong>{formatBytes(preview.requiredStagingBytes)}</strong> staging
          </span>
          <span>
            <strong>{preview.verifiedPackages}</strong> paquetes verificados
          </span>
        </div>
      </div>

      {!preview.installationBound && (
        <div className="plan-boundary-note">
          Esta es una vista lógica y no instalable: aún no está vinculada a una
          instalación ni puede escribir en el juego.
        </div>
      )}

      {preview.conflictCount > 0 && (
        <div className="plan-conflicts">
          <strong>{preview.conflictCount} colisiones requieren revisión</strong>
          {preview.conflicts.map((conflict) => (
            <div
              className="plan-conflict-row"
              key={`${conflict.target.kind}:${conflict.target.value}`}
            >
              <code>{conflict.target.value}</code>
              <span>{conflict.mods.join(" → ")}</span>
            </div>
          ))}
          {preview.conflictsTruncated && (
            <small>Se muestran únicamente las primeras 200 colisiones.</small>
          )}
        </div>
      )}

      <div className="plan-operation-list">
        {preview.operations.length ? (
          preview.operations.map((operation) => (
            <div className="plan-operation-row" key={operation.order}>
              <span className="plan-operation-order">
                {String(operation.order).padStart(3, "0")}
              </span>
              <span className={`plan-action action-${operation.action}`}>
                {actionLabel(operation.action)}
              </span>
              <div>
                <code>{operation.target.value}</code>
                <span>
                  {operation.sourceMod}
                  {operation.contentPath ? ` · ${operation.contentPath}` : ""}
                </span>
              </div>
              <span className="plan-operation-size">
                {operation.size === null ? "—" : formatBytes(operation.size)}
              </span>
            </div>
          ))
        ) : (
          <p className="plan-empty">El perfil no contiene operaciones activas.</p>
        )}
      </div>
      {preview.operationsTruncated && (
        <p className="plan-truncated">
          Se muestran las primeras 200 de {preview.operationCount} operaciones.
        </p>
      )}
    </section>
  );
}

function actionLabel(action: PatchOperationPreview["action"]): string {
  if (action === "replace") return "Reemplazar";
  if (action === "add") return "Añadir";
  return "Eliminar";
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[unit]}`;
}

function describeIssue(issue: ResolutionIssue): string {
  switch (issue.kind) {
    case "missingDependency":
      return `${issue.source} necesita ${issue.dependency} ${issue.requirement}`;
    case "disabledDependency":
      return `${issue.source} necesita que actives ${issue.dependency}`;
    case "incompatibleDependencyVersion":
      return `${issue.dependency} ${issue.actual} no cumple ${issue.requirement} para ${issue.source}`;
    case "declaredConflict":
      return `${issue.first} entra en conflicto con ${issue.second}`;
    case "dependencyCycle":
      return `Ciclo de dependencias: ${issue.mods.join(" → ")}`;
  }
}

function compatibleVariant(mod: ModSummary, profile: ProfileSummary) {
  return mod.variants.find(
    (variant) =>
      variant.editions.length === 0 ||
      variant.editions.includes(profile.edition),
  );
}

function shortProductName(productId: string) {
  if (productId === "kh-1.5-2.5") return "KH 1.5+2.5";
  if (productId === "kh-2.8") return "KH 2.8";
  if (productId === "kh3") return "KH3";
  return "Kingdom Hearts";
}

interface ProductCardProps {
  product: ProductSlot;
  index: number;
  busy: boolean;
  onSelect: () => void;
}

function ProductCard({ product, index, busy, onSelect }: ProductCardProps) {
  const isInstalled = product.installations.length > 0;
  const isValidated = product.installations.some(
    (installation) => installation.validation.state === "validated",
  );
  return (
    <article className={"product-card product-" + (index + 1)}>
      <div className="game-art">
        <span className="art-number">0{index + 1}</span>
        <div className="art-symbol" aria-hidden="true">
          {product.id === "kh3" ? <Layers3 /> : <Gamepad2 />}
        </div>
        <div className="art-glow" />
      </div>

      <div className="card-body">
        <div className="card-title-row">
          <div>
            <span className="collection-label">Colección PC</span>
            <h3>{product.displayName}</h3>
          </div>
          <span
            className={
              "state-pill " +
              (isValidated ? "valid" : isInstalled ? "warning" : "empty")
            }
          >
            {isValidated
              ? "Validada"
              : isInstalled
                ? "Revisar"
                : "No encontrada"}
          </span>
        </div>

        <div className="games-list">
          {product.games.map((game) => (
            <span key={game}>{gameLabels[game] ?? game}</span>
          ))}
        </div>

        <div className="installations">
          {product.installations.length ? (
            product.installations.map((installation) => (
              <InstallationRow
                installation={installation}
                key={installation.store + "-" + installation.root}
              />
            ))
          ) : (
            <div className="empty-installation">
              <HardDrive size={20} />
              <div>
                <strong>No detectado</strong>
                <span>Busca automáticamente o elige su carpeta.</span>
              </div>
            </div>
          )}
        </div>

        <div className="card-actions">
          <button
            className="secondary-button select-button"
            type="button"
            onClick={onSelect}
            disabled={busy}
          >
            {busy ? (
              <RefreshCw className="spinning" size={16} />
            ) : (
              <FolderOpen size={16} />
            )}
            Elegir carpeta
          </button>
          <button className="manage-button" type="button" disabled={!isValidated}>
            Gestionar mods
            <ChevronRight size={16} />
          </button>
        </div>
      </div>
    </article>
  );
}

function InstallationRow({
  installation,
}: {
  installation: InstallationCandidate;
}) {
  const valid = installation.validation.state === "validated";
  return (
    <div
      className={
        "installation-row " + (valid ? "validated" : "needs-review")
      }
    >
      <div className="store-icon">
        {installation.store === "Manual" ? (
          <FolderOpen size={17} />
        ) : (
          <Gamepad2 size={17} />
        )}
      </div>
      <div className="installation-copy">
        <div>
          <strong>{installation.store}</strong>
          <span>{installation.version}</span>
        </div>
        <p title={installation.root}>{installation.root}</p>
        {!valid && installation.validation.issues[0] && (
          <small>{installation.validation.issues[0]}</small>
        )}
      </div>
      <div
        className={"validation-icon " + (valid ? "valid" : "warning")}
      >
        {valid ? <ShieldCheck size={18} /> : <CircleAlert size={18} />}
      </div>
    </div>
  );
}

export default App;
