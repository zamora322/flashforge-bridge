use serde::Serialize;
use thiserror::Error;

/// Errores tipados del dominio para la inspeccion y conversion de archivos .3mf.
#[derive(Debug, Error)]
pub enum ConverterError {
    #[error("Error de lectura/escritura de archivos: {0}")]
    Io(#[from] std::io::Error),

    #[error("Error al procesar el contenedor ZIP .3mf: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("Error al analizar XML dentro del .3mf: {0}")]
    Xml(String),

    #[error("Error al analizar JSON de configuracion: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Archivo .3mf invalido o incompleto: {0}")]
    InvalidThreeMf(String),

    #[error("No se encontro el perfil solicitado: {0}")]
    ProfileNotFound(String),

    #[error("No se pudo ejecutar la accion en el sistema: {0}")]
    SystemCommand(String),
}

impl Serialize for ConverterError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
