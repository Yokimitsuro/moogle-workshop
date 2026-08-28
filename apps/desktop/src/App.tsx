import {
  Boxes,
  ChevronRight,
  CircleAlert,
  FileArchive,
  FolderOpen,
  Gamepad2,
  HardDrive,
  Layers3,
  LibraryBig,
  PackagePlus,
  RefreshCw,
  Search,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  chooseInstallationRoot,
  chooseModPackage,
  discoverInstallations,
  importModPackage,
  loadModLibrary,
  removeModPackage,
  validateManualInstallation,
} from "./api";
import type {
  DiscoveryResponse,
  InstallationCandidate,
  ModSummary,
  ProductSlot,
} from "./types";
import { useControllerNavigation } from "./useControllerNavigation";

const gameLabels: Record<string, string> = {
  "kh1-final-mix": "KINGDOM HEARTS FINAL MIX",
  "kh-re-chain-of-memories": "Re:Chain of Memories",
  "kh2-final-mix": "KINGDOM HEARTS II FINAL MIX",
  "kh-birth-by-sleep-final-mix": "Birth by Sleep FINAL MIX",
  "kh-dream-drop-distance-hd": "Dream Drop Distance HD",
  "kh-0.2-birth-by-sleep": "Birth by Sleep 0.2",
  "kh3-remind": "KINGDOM HEARTS III + Re Mind",
};

function App() {
  const [data, setData] = useState<DiscoveryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyProduct, setBusyProduct] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [mods, setMods] = useState<ModSummary[]>([]);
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
  }, [refresh]);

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

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            KH
          </div>
          <div>
            <strong>KH Mod Manager</strong>
            <span>Independent Edition</span>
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
          <button className="nav-item" type="button" disabled>
            <SlidersHorizontal size={18} />
            Perfiles
            <span className="soon">Pronto</span>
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

function ModRow({
  mod,
  onRemove,
}: {
  mod: ModSummary;
  onRemove: () => void;
}) {
  const operations = mod.variants.reduce(
    (total, variant) => total + variant.operationCount,
    0,
  );
  const games = Array.from(
    new Set(mod.variants.flatMap((variant) => variant.games)),
  );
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
