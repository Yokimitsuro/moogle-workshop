import { useEffect, useMemo, useRef, useState } from "react";
import { useControllerNavigation } from "../controller/useControllerNavigation";
import { ModCatalog } from "../features/catalog/ModCatalog";
import { CreateModView } from "../features/creator/CreateModView";
import { useModCreator } from "../features/creator/useModCreator";
import { preferredInstallation } from "../features/installations/products";
import { useInstallations } from "../features/installations/useInstallations";
import { usePortSetup } from "../features/installations/usePortSetup";
import { useKhMelonMix } from "../features/khmelonmix/useKhMelonMix";
import { LibraryView } from "../features/library/LibraryView";
import { ModProfileActions } from "../features/mods/ModProfileActions";
import { ModsView } from "../features/mods/ModsView";
import { ProfileModPicker } from "../features/mods/ProfileModPicker";
import { useModUpdates } from "../features/mods/useModUpdates";
import { GameRecovery } from "../features/play/GameRecovery";
import { ProfilePlay } from "../features/play/ProfilePlay";
import { useGameLaunch } from "../features/play/useGameLaunch";
import { allFolderMods } from "../features/profiles/folderMods";
import { ProfilesView } from "../features/profiles/ProfilesView";
import { useFolderMods } from "../features/profiles/useFolderMods";
import { useModProfiles } from "../features/profiles/useModProfiles";
import { ReportDialog } from "../features/reports/ReportDialog";
import { useReport } from "../features/reports/useReport";
import { GlobalSearch } from "../features/search/GlobalSearch";
import { SaveEditorView } from "../features/saves/SaveEditorView";
import { useSaveEditor } from "../features/saves/useSaveEditor";
import { SettingsView } from "../features/settings/SettingsView";
import { ImportProgressPanel } from "../features/sources/importOperation";
import { NeededModsDialog } from "../features/sources/NeededModsDialog";
import { SourceView } from "../features/sources/SourceView";
import { useModLinks } from "../features/sources/useModLinks";
import { useSourceImport } from "../features/sources/useSourceImport";
import { useTheme } from "../features/themes/themes";
import { ToolsView } from "../features/tools/ToolsView";
import { useTools } from "../features/tools/useTools";
import { NewsDialog } from "../features/updates/NewsDialog";
import { UpdateBanner } from "../features/updates/UpdateBanner";
import { useClientUpdate } from "../features/updates/useClientUpdate";
import { useNews } from "../features/updates/useNews";
import { useLocale } from "../i18n";
import { gameLabels } from "../shared/gameLabels";
import { backAction } from "./backAction";
import { ErrorBanner } from "./ErrorBanner";
import { ScreenGuard } from "./ScreenGuard";
import { Sidebar } from "./Sidebar";
import { Topbar } from "./Topbar";
import { useNavigation } from "./useNavigation";

export default function App() {
  // A new language or theme redraws the whole application.
  useLocale();
  useTheme();
  const [error, setError] = useState<string | null>(null);
  /** Folder whose original files are being restored. */
  const [restoring, setRestoring] = useState<string | null>(null);
  const launchLock = useRef(false);
  const navigation = useNavigation();
  const installations = useInstallations(setError);
  const profiles = useModProfiles(launchLock, setError);
  const launch = useGameLaunch(profiles, launchLock, setError);
  const update = useClientUpdate();
  const news = useNews();

  const { products } = installations;
  const mainCollection = products.find((product) => product.id === "kh-1.5-2.5");
  const report = useReport(update.currentVersion, (game) => {
    const product = products.find(({ games }) => games.includes(game));
    return product ? preferredInstallation(product)?.store ?? null : null;
  });
  const melonMix = useKhMelonMix(
    mainCollection ? preferredInstallation(mainCollection)?.root ?? null : null,
    navigation.activeView === "settings", setError);
  const source = useSourceImport({
    profiles,
    isPlayable: (game) => melonMix.games.includes(game)
      || products.some((product) => product.games.includes(game) && preferredInstallation(product) !== null),
    showSource: () => navigation.openView("source"),
    setError,
  });
  useModLinks(source);
  const modUpdates = useModUpdates({
    profiles, run: source.operation.run, busy: !!source.operation.progress,
    modsOpen: navigation.activeView === "mods", setError,
  });
  const tools = useTools({
    run: source.operation.run, busy: source.working || !!source.operation.progress,
    toolsOpen: navigation.activeView === "tools", setError,
  });
  const saves = useSaveEditor(products, navigation.activeView === "saves");
  const portSetup = usePortSetup({
    products, run: source.operation.run, refresh: installations.refresh,
    isChoosing: installations.busyProduct !== null, setError,
  });
  const creator = useModCreator({ products, profiles, needed: source.needed, run: source.operation.run });
  const folderMods = useFolderMods(products, profiles, launch);
  const listedFolderMods = useMemo(() => allFolderMods(folderMods), [folderMods]);

  const controllerConnected = useControllerNavigation(() => backAction({
    dismissDialog: profiles.dismissDialog,
    dismissLaunch: launch.dismiss,
    dismissError: () => {
      setError(null);
      return error !== null;
    },
    goHome: navigation.goHome,
  }));

  const { activeView, openView } = navigation;
  const { operation } = source;
  const { clearNotice } = operation;
  useEffect(() => { clearNotice(); }, [activeView, clearNotice]);
  const { modAction, picker } = profiles;
  return (
    <div className="app-shell">
      <Sidebar
        activeView={activeView}
        modCount={profiles.mods.length + listedFolderMods.length}
        hasModUpdates={modUpdates.outdated.length > 0}
        toolCount={tools.installed.length}
        hasToolUpdates={tools.outdated.length > 0}
        profileCount={profiles.all.length}
        onReport={report.open}
        onOpen={(view) => view === "library" ? navigation.openLibrary() : openView(view)}
      />

      <main className="workspace">
        <Topbar controllerConnected={controllerConnected}>
          <GlobalSearch
            products={products}
            mods={profiles.mods}
            folderMods={listedFolderMods}
            profiles={profiles.all}
            onNavigate={navigation.openSearchResult}
          />
        </Topbar>

        <div className="content">
          <div className="page page-view" tabIndex={-1}>
            {operation.progress && <ImportProgressPanel
              progress={operation.progress}
              cancelling={operation.cancelling}
              cancel={operation.cancel}
            />}
            {operation.notice && <p className="operation-notice" role="status">{operation.notice}</p>}
            {update.available && <UpdateBanner
              update={update.available}
              progress={update.progress}
              busy={update.updating}
              error={update.error}
              onInstall={() => void update.install()}
            />}
            {error && <ErrorBanner error={error} onClose={() => setError(null)} />}

            <ScreenGuard page={activeView}>
              {activeView === "library" && <LibraryView
                products={products}
                loading={installations.loading}
                collection={navigation.collection}
                onCollection={navigation.setCollection}
                profiles={profiles}
                launch={launch}
                melonMix={melonMix}
                onShowMods={navigation.openMods}
                onConfigure={() => openView("settings")}
              />}
              {activeView === "catalog" && <ModCatalog
                library={profiles.mods}
                busy={source.working}
                filters={navigation.catalogFilters}
                onFilters={navigation.setCatalogFilters}
                onAdd={source.addFromCatalog}
                onAddFile={() => openView("source")}
                onError={setError}
              />}
              {activeView === "source" && <SourceView
                source={source}
                products={products}
                onShowMods={() => openView("mods")}
                onShowProfile={({ id, gameId }) =>
                  navigation.openSearchResult({ kind: "profile", profileId: id, gameId })}
              />}
              {activeView === "create" && <CreateModView
                creator={creator}
                products={products}
                onShowMods={() => openView("mods")}
              />}
              {activeView === "tools" && <ToolsView
                tools={tools}
                filters={navigation.toolFilters}
                onFilters={navigation.setToolFilters}
              />}
              {activeView === "saves" && <SaveEditorView saves={saves} />}
              {activeView === "mods" && <ModsView
                products={products}
                melonMixGames={melonMix.games}
                profiles={profiles}
                updates={modUpdates}
                folderMods={listedFolderMods}
                locked={launch.locked}
                selectedGame={navigation.selectedGame}
                onSelectGame={navigation.setSelectedGame}
                onlyFavorites={navigation.onlyFavoriteMods}
                onOnlyFavorites={navigation.setOnlyFavoriteMods}
                focusedMod={navigation.focusedMod}
                onFocusMod={navigation.setFocusedMod}
                onAddMods={() => openView("source")}
                onOpenCatalog={navigation.openCatalog}
                onShowProfiles={navigation.openProfiles}
              />}
              {activeView === "profiles" && <ProfilesView
                products={products}
                melonMixGames={melonMix.games}
                profiles={profiles}
                folderMods={folderMods}
                launch={launch}
                selectedGame={navigation.selectedGame}
                onSelectGame={navigation.setSelectedGame}
                choosingGame={navigation.choosingProfileGame}
                onChoosingGame={navigation.setChoosingProfileGame}
              />}
              {activeView === "settings" && <SettingsView
                update={update}
                onShowNews={news.show}
                installations={installations}
                portSetup={portSetup}
                melonMix={melonMix}
                working={launch.locked || tools.busy}
                runOperation={operation.run}
                onModsMoved={profiles.reloadMods}
                onToolsMoved={tools.reload}
                onError={setError}
                onRestore={setRestoring}
                onShowGames={navigation.openLibrary}
              />}
            </ScreenGuard>
          </div>
        </div>
      </main>

      {picker && <ProfileModPicker
        profile={picker}
        mods={profiles.mods}
        busy={profiles.busy}
        error={profiles.dialogError}
        onAssign={(mod) => profiles.addMod(mod, picker)}
        onClose={profiles.closePicker}
        onBrowse={() => {
          profiles.closePicker();
          navigation.openMods(picker.gameId ?? "all");
        }}
      />}
      {modAction && <ModProfileActions
        key={`${modAction.kind} ${modAction.mod.id}`}
        kind={modAction.kind}
        mod={modAction.mod}
        profiles={profiles.all}
        busy={profiles.busy}
        error={profiles.dialogError}
        onClose={profiles.closeModAction}
        onAssign={(profile) => profiles.addMod(modAction.mod, profile, modAction.options)}
        onRemove={() => void profiles.removeMod(modAction.mod)}
      />}
      {source.needed.question && <NeededModsDialog question={source.needed.question} />}
      {news.shown && <NewsDialog version={update.currentVersion} news={news.shown} onClose={news.close} />}
      {report.isOpen && <ReportDialog report={report} />}
      {restoring && <GameRecovery root={restoring} onClose={() => setRestoring(null)} />}
      {launch.pending && <ProfilePlay
        root={launch.pending.root}
        productId={launch.pending.product.id}
        gameId={launch.pending.gameId}
        profile={launch.pending.profile}
        gameName={gameLabels[launch.pending.gameId] ?? launch.pending.gameId}
        onClose={launch.close}
      />}
    </div>
  );
}
