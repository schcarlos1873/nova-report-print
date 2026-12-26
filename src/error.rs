//! Erros do CLI com o código de saída de cada categoria (ver README).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    /// Uso ou validação de argumentos/parâmetros (código 2, como o clap).
    #[error("{0}")]
    Usage(String),
    /// Token ausente, inválido, revogado ou sem permissão (código 3).
    #[error("{0}")]
    Auth(String),
    /// Relatório não encontrado (código 4).
    #[error("{0}")]
    NotFound(String),
    /// Falha do servidor ao renderizar (código 5).
    #[error("{0}")]
    Render(String),
    /// Impressora inexistente ou falha ao enviar à fila (código 6).
    #[error("{0}")]
    Print(String),
    /// Tempo limite de renderização + envio à fila (código 7).
    #[error("{0}")]
    Timeout(String),
    /// Demais falhas (rede, disco, PDF inválido...) (código 1).
    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn exit_code(&self) -> i32 {
        match self {
            AppError::Other(_) => 1,
            AppError::Usage(_) => 2,
            AppError::Auth(_) => 3,
            AppError::NotFound(_) => 4,
            AppError::Render(_) => 5,
            AppError::Print(_) => 6,
            AppError::Timeout(_) => 7,
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
