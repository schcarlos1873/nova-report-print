//! nova-report-print: renderiza um relatório no nova-report-server e o imprime (CUPS) e/ou salva em PDF.

pub mod cli;
pub mod client;
pub mod config;
pub mod error;
pub mod pages;
pub mod params;
pub mod pdf;
pub mod print;
pub mod report;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::cli::Cli;
use crate::client::Client;
use crate::error::{AppError, Result};
use crate::pages::PageRanges;
use crate::print::{PrintBackend, PrintJob};

/// O que foi (ou, em `--dry-run`, seria) feito. Vai para o stdout.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Summary {
    pub report: String,
    pub pages: u32,
    pub bytes: usize,
    pub execution_id: Option<String>,
    pub pdf_path: Option<PathBuf>,
    pub print_command: Option<String>,
    pub job_id: Option<String>,
    pub dry_run: bool,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kb = (self.bytes as f64 / 1024.0).max(0.1);
        write!(
            f,
            "Relatório: {} ({} página(s), {kb:.1} KB",
            self.report, self.pages
        )?;
        if let Some(id) = &self.execution_id {
            write!(f, ", execução {id}")?;
        }
        writeln!(f, ")")?;
        let verb = |done: &str, would: &str| {
            if self.dry_run {
                would.to_string()
            } else {
                done.to_string()
            }
        };
        if let Some(p) = &self.pdf_path {
            writeln!(
                f,
                "{} {}",
                verb("PDF salvo em", "PDF seria salvo em"),
                p.display()
            )?;
        }
        if let Some(cmd) = &self.print_command {
            if self.dry_run {
                writeln!(f, "Impressão (não enviada): {cmd}")?;
            } else {
                writeln!(
                    f,
                    "Enviado para impressão: {}",
                    self.job_id
                        .as_deref()
                        .unwrap_or("(sem id informado pelo CUPS)")
                )?;
            }
        }
        if self.dry_run {
            writeln!(f, "--dry-run: nada foi gravado nem impresso.")?;
        }
        Ok(())
    }
}

/// Regras entre opções que o clap não expressa.
fn check_actions(cli: &Cli) -> Result<()> {
    if !(cli.print || cli.pdf || cli.pdf_output.is_some() || cli.dry_run) {
        return Err(AppError::Usage(
            "nada a fazer: use --print, --pdf/--pdf-output ou --dry-run".into(),
        ));
    }
    Ok(())
}

/// Executa o comando. `env` lê variáveis de ambiente (injetável nos testes).
pub async fn run(
    cli: &Cli,
    env: &dyn Fn(&str) -> Option<String>,
    backend: Arc<dyn PrintBackend>,
) -> Result<Summary> {
    check_actions(cli)?;
    let ranges = PageRanges::parse(&cli.pages)?;
    let settings = config::resolve(cli, env)?;
    let printer = if cli.print {
        let p = settings.printer.clone().ok_or_else(|| {
            AppError::Usage(
                "--print exige --printer <impressora> (ou \"printer\" no config)".into(),
            )
        })?;
        check_printer(backend.as_ref(), &p)?;
        Some(p)
    } else {
        None
    };
    let client = Client::new(&settings.server, &settings.token, settings.timeout)?;
    let secs = settings.timeout.as_secs();
    match tokio::time::timeout(
        settings.timeout,
        execute(cli, &client, &ranges, printer, backend),
    )
    .await
    {
        Ok(r) => r,
        Err(_) => Err(AppError::Timeout(format!(
            "tempo limite de {secs} s esgotado (aumente com --timeout)"
        ))),
    }
}

fn check_printer(backend: &dyn PrintBackend, name: &str) -> Result<()> {
    if backend.printer_exists(name)? {
        return Ok(());
    }
    let list = backend.list_printers().unwrap_or_default();
    Err(AppError::Print(if list.is_empty() {
        format!("impressora \"{name}\" não encontrada; nenhuma impressora está configurada no CUPS")
    } else {
        format!(
            "impressora \"{name}\" não encontrada; disponíveis: {}",
            list.join(", ")
        )
    }))
}

async fn execute(
    cli: &Cli,
    client: &Client,
    ranges: &PageRanges,
    printer: Option<String>,
    backend: Arc<dyn PrintBackend>,
) -> Result<Summary> {
    let report_name = cli.report.as_deref().unwrap_or_default();
    let report = report::resolve(client, report_name, cli.folder.as_deref()).await?;
    let full_name = format!("{}/{}", report.folder.trim_end_matches('/'), report.name);
    tracing::debug!(id = %report.id, relatorio = %full_name, "relatório encontrado");
    let defs = client.parameters(&report.id).await?;
    let parameters = params::build(&defs, &cli.params)?;
    tracing::debug!(parametros = %parameters, "parâmetros");
    let rendered = client
        .render_pdf(&report.id, &parameters, page_override(cli))
        .await?;
    let total = pdf::page_count(&rendered.bytes)?;
    ranges.check(total)?;
    let mut summary = Summary {
        report: full_name,
        pages: ranges.count(total),
        bytes: rendered.bytes.len(),
        execution_id: rendered.execution_id.clone(),
        dry_run: cli.dry_run,
        ..Summary::default()
    };

    if cli.pdf || cli.pdf_output.is_some() {
        let path = pdf_path(cli, rendered.file_name.as_deref(), &report.name)?;
        if !cli.dry_run {
            let bytes = pdf::select_pages(&rendered.bytes, ranges)?;
            write_atomic(&path, &bytes)?;
            summary.bytes = bytes.len();
        }
        summary.pdf_path = Some(path);
    }

    if let Some(printer) = printer {
        let job = PrintJob {
            printer,
            title: report.name.clone(),
            copies: cli.copies,
            pages: ranges.clone(),
            duplex: cli.duplex,
            color: cli.color,
            media: cli.paper_size,
        };
        if cli.dry_run {
            summary.print_command =
                Some(backend.describe(&job, Path::new("<arquivo-temporario>.pdf")));
        } else {
            let file = tempfile::Builder::new()
                .prefix("nova-report-print-")
                .suffix(".pdf")
                .tempfile()
                .map_err(|e| AppError::Other(format!("arquivo temporário: {e}")))?;
            std::fs::write(file.path(), &rendered.bytes)
                .map_err(|e| AppError::Other(format!("arquivo temporário: {e}")))?;
            summary.print_command = Some(backend.describe(&job, file.path()));
            tracing::debug!(
                comando = summary.print_command.as_deref().unwrap_or_default(),
                "enviando à fila"
            );
            let path = file.path().to_path_buf();
            let b = backend.clone();
            let j = job.clone();
            summary.job_id = tokio::task::spawn_blocking(move || b.submit(&j, &path))
                .await
                .map_err(|e| AppError::Print(format!("falha ao enviar à fila: {e}")))??;
            drop(file);
        }
    }
    Ok(summary)
}

fn page_override(cli: &Cli) -> Option<Value> {
    if cli.paper_size.is_none() && cli.orientation.is_none() {
        return None;
    }
    let mut p = json!({});
    if let Some(s) = cli.paper_size {
        p["paperSize"] = json!(s.name());
    }
    if let Some(o) = cli.orientation {
        p["orientation"] = json!(o.api());
    }
    Some(p)
}

/// `--pdf-output`, ou o nome sugerido pelo servidor na pasta atual, ou `<relatório>.pdf`.
fn pdf_path(cli: &Cli, suggested: Option<&str>, report: &str) -> Result<PathBuf> {
    if let Some(p) = &cli.pdf_output {
        if p.as_os_str().is_empty() || p.is_dir() {
            return Err(AppError::Usage(format!(
                "--pdf-output {}: informe o caminho de um arquivo",
                p.display()
            )));
        }
        return Ok(p.clone());
    }
    let name = suggested.map(str::to_owned).unwrap_or_else(|| {
        let safe: String = report
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\') || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        format!("{safe}.pdf")
    });
    Ok(PathBuf::from(name))
}

/// Grava num temporário da mesma pasta e renomeia: nunca deixa um PDF pela metade.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if !dir.is_dir() {
        return Err(AppError::Usage(format!(
            "a pasta {} não existe",
            dir.display()
        )));
    }
    let err = |e: std::io::Error| {
        AppError::Other(format!("não foi possível gravar {}: {e}", path.display()))
    };
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
    std::io::Write::write_all(&mut tmp, bytes).map_err(err)?;
    tmp.persist(path).map_err(|e| err(e.error))?;
    Ok(())
}
