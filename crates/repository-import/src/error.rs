//! Everything that can go wrong with an import.

use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error(
        "No se pudo acceder al repositorio público. Comprueba la URL exacta: puede no existir, ser privado o requerir permisos. No se ha leído su mod.yml."
    )]
    RepositoryUnavailable,
    #[error("El mod.yml no declara un juego reconocido. Selecciona el juego antes de importar.")]
    GameSelectionRequired,
    #[error(
        "El mod.yml declara '{declared}', pero se seleccionó '{selected}'. No se cambiará el juego declarado."
    )]
    GameMismatch { declared: String, selected: String },
    #[error("The collection does not include the selected game '{selected}'.")]
    CollectionGameMismatch { selected: String },
    #[error("The selected collection game has no enabled, compatible assets.")]
    EmptyCollectionGame,
    #[error("La URL del repositorio no es válida: {0}")]
    InvalidUrl(String),
    #[error("Por seguridad solo se admiten repositorios Git HTTPS públicos")]
    UnsafeUrl,
    #[error("El servidor Git no tiene una dirección pública segura")]
    UnsafeHost,
    #[error("No se pudo resolver el servidor Git: {0}")]
    Dns(String),
    #[error("No se pudo clonar el repositorio: {0}")]
    Git(#[from] git2::Error),
    #[error("El repositorio no contiene mod.yml en su raíz")]
    MissingManifest,
    #[error("mod.yml exceeds the 16 MiB safety limit")]
    ManifestTooLarge,
    #[error("El mod.yml no es compatible: {0}")]
    Manifest(String),
    #[error("El repositorio usa submódulos, que no se importan automáticamente")]
    Submodules,
    #[error("La operación '{0}' todavía no es compatible; solo se admite 'copy'")]
    UnsupportedMethod(String),
    #[error("El recurso '{0}' debe declarar exactamente un archivo source")]
    InvalidSourceCount(String),
    #[error("Este archivo tiene varios mods. Extráelo e importa cada uno por separado.")]
    SeveralMods,
    #[error("Este mod es para {0} de DS, y esos mods todavía no se pueden usar.")]
    OtherDsGame(String),
    #[error("Este juego no puede usar '{0}'")]
    NotForThisGame(String),
    #[error("El archivo '{0}' del mod está dañado. Vuelve a descargar el mod.")]
    Damaged(String),
    #[error("La ruta declarada '{0}' no es segura")]
    UnsafePath(String),
    #[error("Falta el archivo declarado '{0}'")]
    MissingSource(String),
    #[error(
        "Los archivos que usa este mod no están en su repositorio. Mira en su página si hay que crearlos antes con un programa del autor."
    )]
    MissingFiles,
    #[error("El archivo '{0}' es un enlace simbólico o no es un archivo normal")]
    UnsupportedFile(String),
    #[error(
        "El archivo '{0}' es un puntero Git LFS; publica los objetos en el repositorio o una release"
    )]
    GitLfs(String),
    #[error("El repositorio supera los límites seguros de tamaño u objetos")]
    TooLarge,
    #[error("Legacy game identifier '{0}' does not have a declared mapping yet")]
    UnsupportedGame(String),
    #[error("No se pudo descargar el mod: {0}")]
    Download(#[from] moogle_source_download::DownloadError),
    #[error(transparent)]
    Release(#[from] moogle_source_download::ReleaseError),
    #[error("this mod downloads its files from GitHub: add it with the link of its repository")]
    OnlyFromGitHub,
    #[error("mod.yml: 'download' needs the game of the mod in 'game'")]
    DownloadNeedsGame,
    #[error("mod.yml: this game also needs the changes of the mod in 'assets'")]
    DownloadNeedsAssets,
    #[error("the download '{0}' has nothing for this game")]
    NothingForThisGame(String),
    #[error("this mod only has optional parts: choose one")]
    NothingChosen,
    #[error("not enough free space: need {required} bytes")]
    NoSpace { required: u64 },
    #[error("No se pudo leer el mod instalado: {0}")]
    Package(#[from] moogle_mod_package::PackageError),
    #[error("Error al leer o crear el paquete: {0}")]
    Io(#[from] io::Error),
    #[error("No se pudo crear el paquete ZIP: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("The legacy ZIP archive is not a regular file")]
    InvalidArchiveFile,
    #[error("The legacy ZIP archive exceeds the 4 GiB safety limit")]
    ArchiveTooLarge,
    #[error("The legacy ZIP archive contains an unsafe entry: {0}")]
    UnsafeArchiveEntry(String),
    #[error(
        "No se reconoce este mod. Debe tener un solo mod.yml, o las carpetas de un mod de 358/2 Days (PC), coded (PC) o Melody of Memory."
    )]
    InvalidArchiveLayout,
    #[error("this seed is not a mod yet")]
    SeedWithoutMod,
    #[error("this file has the seeds of several players")]
    SeveralSeeds,
    #[error("The legacy ZIP archive contains duplicate or case-colliding paths: {0}")]
    ArchivePathCollision(String),
    #[error("No se pudo serializar el paquete: {0}")]
    Toml(#[from] toml::ser::Error),
    #[error("BDX script compilation failed: {0}")]
    BdScript(#[from] moogle_formats_kh2_bdscript::BdScriptError),
    #[error("No se pudo cambiar un archivo BAR del mod: {0}")]
    Bar(#[from] moogle_formats_bar::BarError),
    #[error("KH2 image compilation failed: {0}")]
    Kh2Image(#[from] moogle_formats_kh2_image::ImageError),
}
