//! Backend CUPS: `lpstat` para consultar impressoras e `lp` para enviar.

use std::path::Path;
use std::process::Command;

use super::{PrintBackend, PrintJob};
use crate::cli::{ColorMode, Duplex};
use crate::error::{AppError, Result};

pub struct Cups {
    lp: String,
    lpstat: String,
}

impl Default for Cups {
    fn default() -> Self {
        Self {
            lp: "lp".into(),
            lpstat: "lpstat".into(),
        }
    }
}

/// Argumentos do `lp` para o trabalho (sem o caminho do arquivo).
pub fn lp_args(job: &PrintJob) -> Vec<String> {
    let mut a = vec![
        "-d".into(),
        job.printer.clone(),
        "-n".into(),
        job.copies.to_string(),
        "-t".into(),
        job.title.clone(),
    ];
    let mut opt = |v: String| {
        a.push("-o".into());
        a.push(v);
    };
    if !job.pages.is_all() {
        opt(format!("page-ranges={}", job.pages.to_cups()));
    }
    opt(match job.duplex {
        Duplex::None => "sides=one-sided",
        Duplex::Long => "sides=two-sided-long-edge",
        Duplex::Short => "sides=two-sided-short-edge",
    }
    .into());
    match job.color {
        ColorMode::Auto => {}
        ColorMode::Color => opt("print-color-mode=color".into()),
        ColorMode::Grayscale => opt("print-color-mode=monochrome".into()),
    }
    if let Some(m) = job.media {
        opt(format!("media={}", m.name()));
    }
    if job.copies > 1 {
        opt("collate=true".into());
    }
    a
}

/// Id em "request id is HP_LaserJet-42 (1 file(s))".
pub fn parse_job_id(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("request id is "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
}

/// Nomes em `lpstat -e` (um por linha).
pub fn parse_destinations(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_=.,/:".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

impl Cups {
    fn run(&self, program: &str, args: &[String]) -> Result<std::process::Output> {
        Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .output()
            .map_err(|e| {
                AppError::Print(format!(
                    "não foi possível executar {program} (CUPS instalado?): {e}"
                ))
            })
    }
}

impl PrintBackend for Cups {
    fn list_printers(&self) -> Result<Vec<String>> {
        let out = self.run(&self.lpstat, &["-e".into()])?;
        // Sem impressoras o lpstat sai com erro e mensagem "No destinations added."
        Ok(parse_destinations(&String::from_utf8_lossy(&out.stdout)))
    }

    fn printer_exists(&self, name: &str) -> Result<bool> {
        Ok(self.list_printers()?.iter().any(|p| p == name))
    }

    fn describe(&self, job: &PrintJob, file: &Path) -> String {
        std::iter::once(self.lp.clone())
            .chain(lp_args(job))
            .chain(std::iter::once(file.display().to_string()))
            .map(|a| shell_quote(&a))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn submit(&self, job: &PrintJob, file: &Path) -> Result<Option<String>> {
        let mut args = lp_args(job);
        args.push("--".into());
        args.push(file.display().to_string());
        let out = self.run(&self.lp, &args)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(AppError::Print(format!(
                "lp falhou ({}): {err}",
                out.status
            )));
        }
        Ok(parse_job_id(&String::from_utf8_lossy(&out.stdout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::PaperSize;
    use crate::pages::PageRanges;

    fn job() -> PrintJob {
        PrintJob {
            printer: "HP_LaserJet".into(),
            title: "Etiqueta Expedição".into(),
            copies: 1,
            pages: PageRanges::default(),
            duplex: Duplex::None,
            color: ColorMode::Auto,
            media: None,
        }
    }

    #[test]
    fn lp_arguments_for_each_option() {
        assert_eq!(
            lp_args(&job()).join(" "),
            "-d HP_LaserJet -n 1 -t Etiqueta Expedição -o sides=one-sided"
        );
        let j = PrintJob {
            copies: 2,
            pages: PageRanges::parse("1-3,5").unwrap(),
            duplex: Duplex::Short,
            color: ColorMode::Grayscale,
            media: Some(PaperSize::Letter),
            ..job()
        };
        assert_eq!(
            lp_args(&j).join(" "),
            "-d HP_LaserJet -n 2 -t Etiqueta Expedição -o page-ranges=1-3,5 -o sides=two-sided-short-edge \
             -o print-color-mode=monochrome -o media=Letter -o collate=true"
        );
        let j = PrintJob {
            duplex: Duplex::Long,
            color: ColorMode::Color,
            ..job()
        };
        assert!(
            lp_args(&j)
                .join(" ")
                .ends_with("-o sides=two-sided-long-edge -o print-color-mode=color")
        );
        let d = Cups::default().describe(&job(), Path::new("/tmp/a b.pdf"));
        assert_eq!(
            d,
            "lp -d HP_LaserJet -n 1 -t 'Etiqueta Expedição' -o sides=one-sided '/tmp/a b.pdf'"
        );
    }

    #[test]
    fn parses_lp_and_lpstat_output() {
        assert_eq!(
            parse_job_id("request id is HP_LaserJet-42 (1 file(s))\n").as_deref(),
            Some("HP_LaserJet-42")
        );
        assert_eq!(parse_job_id("").as_deref(), None);
        assert_eq!(
            parse_destinations("HP\n  Zebra_ZT230 \n\n"),
            vec!["HP", "Zebra_ZT230"]
        );
    }
}
