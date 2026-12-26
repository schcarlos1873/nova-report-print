//! Resolve `--report` (`Nome` ou `/Pasta/Nome`, mais `--folder`) para um relatório do catálogo.

use crate::client::{Client, ReportSummary};
use crate::error::{AppError, Result};

/// Separa `/Pasta/Sub/Nome` em (`Some("/Pasta/Sub")`, `"Nome"`); `Nome` → (`folder`, `Nome`).
pub fn split(report: &str, folder: Option<&str>) -> Result<(Option<String>, String)> {
    let report = report.trim();
    let (from_path, name) = match report.rsplit_once('/') {
        Some((dir, name)) if report.starts_with('/') => (
            Some(if dir.is_empty() {
                "/".to_string()
            } else {
                dir.to_string()
            }),
            name.trim(),
        ),
        _ => (None, report),
    };
    if name.is_empty() {
        return Err(AppError::Usage(
            "--report: informe o nome do relatório".into(),
        ));
    }
    let folder = match (from_path, folder.map(normalize_folder)) {
        (Some(a), Some(b)) if !a.eq_ignore_ascii_case(&b) => {
            return Err(AppError::Usage(format!(
                "--report indica a pasta {a}, mas --folder indica {b}"
            )));
        }
        (a, b) => a.or(b),
    };
    Ok((folder, name.to_string()))
}

fn normalize_folder(f: &str) -> String {
    let f = f.trim().trim_matches('/');
    format!("/{f}")
}

/// Escolhe o relatório entre os resultados da busca: nome exato (sem diferenciar maiúsculas) e, se
/// informada, a pasta.
pub fn choose(
    found: Vec<ReportSummary>,
    folder: Option<&str>,
    name: &str,
) -> Result<ReportSummary> {
    let mut hits: Vec<ReportSummary> = found
        .into_iter()
        .filter(|r| r.name.trim().to_lowercase() == name.to_lowercase())
        .filter(|r| folder.is_none_or(|f| r.folder.eq_ignore_ascii_case(f)))
        .collect();
    match hits.len() {
        0 => Err(AppError::NotFound(match folder {
            Some(f) => format!("relatório \"{name}\" não encontrado na pasta {f}"),
            None => format!(
                "relatório \"{name}\" não encontrado (ou o usuário do token não tem acesso a ele)"
            ),
        })),
        1 => Ok(hits.remove(0)),
        _ => {
            let mut folders: Vec<String> = hits.iter().map(|r| r.folder.clone()).collect();
            folders.sort();
            Err(AppError::Usage(format!(
                "há {} relatórios chamados \"{name}\" (pastas: {}); use --report /Pasta/{name} ou --folder",
                hits.len(),
                folders.join(", ")
            )))
        }
    }
}

pub async fn resolve(client: &Client, report: &str, folder: Option<&str>) -> Result<ReportSummary> {
    let (folder, name) = split(report, folder)?;
    let found = client.search_reports(&name).await?;
    choose(found, folder.as_deref(), &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(name: &str, folder: &str) -> ReportSummary {
        ReportSummary {
            id: format!("{folder}{name}"),
            name: name.into(),
            folder: folder.into(),
        }
    }

    #[test]
    fn split_name_and_folder() {
        assert_eq!(split("Etiqueta", None).unwrap(), (None, "Etiqueta".into()));
        assert_eq!(
            split("/Expedicao/Etiqueta", None).unwrap(),
            (Some("/Expedicao".into()), "Etiqueta".into())
        );
        assert_eq!(
            split("/Etiqueta", None).unwrap(),
            (Some("/".into()), "Etiqueta".into())
        );
        assert_eq!(
            split("Etiqueta", Some("Expedicao/")).unwrap(),
            (Some("/Expedicao".into()), "Etiqueta".into())
        );
        assert_eq!(
            split("Vendas 1/2", None).unwrap(),
            (None, "Vendas 1/2".into()),
            "barra no meio do nome"
        );
        assert!(split("/A/R", Some("/B")).is_err());
        assert!(split("  ", None).is_err());
    }

    #[test]
    fn choose_exact_case_insensitive_and_ambiguity() {
        let all = vec![
            r("Etiqueta", "/A"),
            r("Etiqueta Grande", "/A"),
            r("etiqueta", "/B"),
        ];
        assert!(
            matches!(choose(all.clone(), None, "Etiqueta"), Err(AppError::Usage(m)) if m.contains("/A, /B"))
        );
        assert_eq!(
            choose(all.clone(), Some("/b"), "ETIQUETA").unwrap().id,
            "/Betiqueta"
        );
        assert_eq!(
            choose(all.clone(), None, "etiqueta grande").unwrap().id,
            "/AEtiqueta Grande"
        );
        assert!(matches!(
            choose(all, Some("/C"), "Etiqueta"),
            Err(AppError::NotFound(_))
        ));
    }
}
