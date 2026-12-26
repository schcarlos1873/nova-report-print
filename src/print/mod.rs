//! Impressão: interface comum e o backend CUPS (macOS e Linux). Windows pode entrar como outro backend.

pub mod cups;

use std::path::Path;

use crate::cli::{ColorMode, Duplex, PaperSize};
use crate::error::Result;
use crate::pages::PageRanges;

/// Trabalho de impressão (o PDF já vem no papel/orientação pedidos: o servidor renderizou assim).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintJob {
    pub printer: String,
    pub title: String,
    pub copies: u32,
    pub pages: PageRanges,
    pub duplex: Duplex,
    pub color: ColorMode,
    /// Só quando `--paper-size` foi informado; senão a impressora usa o tamanho do PDF.
    pub media: Option<PaperSize>,
}

pub trait PrintBackend: Send + Sync {
    /// Impressoras disponíveis.
    fn list_printers(&self) -> Result<Vec<String>>;
    /// A impressora existe? (erro só se não for possível consultar)
    fn printer_exists(&self, name: &str) -> Result<bool>;
    /// Comando equivalente, para `--dry-run` e logs.
    fn describe(&self, job: &PrintJob, file: &Path) -> String;
    /// Envia o PDF à fila; devolve o id do trabalho, se informado.
    fn submit(&self, job: &PrintJob, file: &Path) -> Result<Option<String>>;
}
