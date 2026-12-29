//! Why a download failed. The person can read these texts.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("La URL no es válida: {0}")]
    InvalidUrl(String),
    #[error("Por seguridad solo se admiten URLs HTTPS")]
    UnsupportedScheme,
    #[error("La URL no puede contener credenciales")]
    Credentials,
    #[error("Solo se admite el puerto HTTPS 443")]
    UnsupportedPort,
    #[error("La URL apunta a una red local o reservada")]
    LocalDestination,
    #[error("El formato remoto no está admitido")]
    UnsupportedFormat,
    #[error("No se pudo resolver el servidor: {0}")]
    Dns(String),
    #[error("El servidor no tiene una dirección pública segura")]
    NoPublicAddress,
    #[error("La descarga respondió con HTTP {0}")]
    HttpStatus(u16),
    #[error("La descarga supera el límite de {limit} bytes")]
    TooLarge { limit: u64 },
    #[error("El servidor dio una respuesta que no se esperaba")]
    UnexpectedAnswer,
    #[error("Error de red: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Error de almacenamiento: {0}")]
    Io(#[from] std::io::Error),
}
