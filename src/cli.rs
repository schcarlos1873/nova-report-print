//! Argumentos de linha de comando.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Parser)]
#[command(
    name = "nova-report-print",
    version,
    about = "Renderiza um relatório do nova-report-server e imprime (CUPS) e/ou salva em PDF.",
    after_help = "Exemplos:\n  \
        nova-report-print --report-server http://localhost:8080 --report \"Etiqueta Expedição\" \\\n      \
        --param cliente=ACME --param turnos=1 --param turnos=2 --print --printer HP_LaserJet --copies 2\n  \
        nova-report-print --report /Expedicao/Etiqueta --pdf-output ./etiqueta.pdf --pages 1-3,5\n  \
        nova-report-print --report Etiqueta --print --printer HP --dry-run\n\n\
        Token: NOVA_REPORT_TOKEN, --token-file ou o arquivo de configuração (nunca na linha de comando).\n\
        Códigos de saída: 0 ok, 1 outro erro, 2 uso, 3 autenticação, 4 relatório não encontrado,\n\
        5 renderização, 6 impressão, 7 tempo limite."
)]
pub struct Cli {
    /// URL do nova-report-server (ex.: http://localhost:8080). Também: NOVA_REPORT_SERVER ou config.
    #[arg(long = "report-server", value_name = "URL")]
    pub report_server: Option<String>,

    /// Nome do relatório, ou /Pasta/Nome para escolher a pasta.
    #[arg(long, value_name = "NOME", required_unless_present = "list_printers")]
    pub report: Option<String>,

    /// Pasta do relatório (quando há relatórios com o mesmo nome em pastas diferentes).
    #[arg(long, value_name = "PASTA")]
    pub folder: Option<String>,

    /// Imprime o relatório (exige --printer ou "printer" no config).
    #[arg(long)]
    pub print: bool,

    /// Nome da impressora (como em `lpstat -e`).
    #[arg(long, value_name = "IMPRESSORA")]
    pub printer: Option<String>,

    /// Parâmetro do relatório; repita para vários (a mesma chave repetida vira lista).
    #[arg(long = "param", value_name = "CHAVE=VALOR")]
    pub params: Vec<String>,

    /// Orientação; se omitida, a do relatório.
    #[arg(long, value_enum, ignore_case = true)]
    pub orientation: Option<Orientation>,

    /// Tamanho do papel; se omitido, o do relatório.
    #[arg(
        long = "paper-size",
        value_enum,
        ignore_case = true,
        value_name = "PAPEL"
    )]
    pub paper_size: Option<PaperSize>,

    /// Número de cópias impressas.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=999))]
    pub copies: u32,

    /// Salva o PDF (no nome sugerido pelo servidor, na pasta atual, se --pdf-output for omitido).
    #[arg(long)]
    pub pdf: bool,

    /// Caminho do PDF de saída (implica --pdf).
    #[arg(long = "pdf-output", value_name = "CAMINHO")]
    pub pdf_output: Option<PathBuf>,

    /// Páginas, ex.: 1-3,5. 0 = todas.
    #[arg(long, default_value = "0", value_name = "INTERVALO")]
    pub pages: String,

    /// Frente e verso.
    #[arg(long, value_enum, ignore_case = true, default_value_t = Duplex::None)]
    pub duplex: Duplex,

    /// Modo de cor.
    #[arg(long, value_enum, ignore_case = true, default_value_t = ColorMode::Auto)]
    pub color: ColorMode,

    /// Limite em segundos para renderizar e enviar à fila (padrão 30, ou "timeout_secs" do config).
    #[arg(long, value_name = "SEGUNDOS", value_parser = clap::value_parser!(u64).range(1..=3600))]
    pub timeout: Option<u64>,

    /// Valida, renderiza e mostra o que seria feito, sem gravar nem imprimir.
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// Mostra detalhes (debug) no stderr.
    #[arg(long, short, conflicts_with = "quiet")]
    pub verbose: bool,

    /// Só erros (sem o resumo no stdout).
    #[arg(long, short)]
    pub quiet: bool,

    /// Sem cores nos logs (também: variável NO_COLOR).
    #[arg(long = "no-color")]
    pub no_color: bool,

    /// Arquivo de configuração (padrão: ~/.config/nova-report-print/config.json, se existir).
    #[arg(long, value_name = "CAMINHO")]
    pub config: Option<PathBuf>,

    /// Arquivo com o token de API (alternativa a NOVA_REPORT_TOKEN).
    #[arg(long = "token-file", value_name = "CAMINHO")]
    pub token_file: Option<PathBuf>,

    /// Lista as impressoras disponíveis e sai.
    #[arg(long = "list-printers")]
    pub list_printers: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    pub fn api(self) -> &'static str {
        match self {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PaperSize {
    #[value(name = "A3")]
    A3,
    #[value(name = "A4")]
    A4,
    #[value(name = "A5")]
    A5,
    #[value(name = "Letter")]
    Letter,
    #[value(name = "Legal")]
    Legal,
}

impl PaperSize {
    /// Nome no servidor (`meta.paperSize`) e no CUPS (`media`).
    pub fn name(self) -> &'static str {
        match self {
            PaperSize::A3 => "A3",
            PaperSize::A4 => "A4",
            PaperSize::A5 => "A5",
            PaperSize::Letter => "Letter",
            PaperSize::Legal => "Legal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Duplex {
    None,
    Long,
    Short,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    Auto,
    Color,
    Grayscale,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("nova-report-print").chain(args.iter().copied()))
    }

    #[test]
    fn parses_all_options() {
        let c = parse(&[
            "--report-server",
            "http://h:8080",
            "--report",
            "R",
            "--print",
            "--printer",
            "HP",
            "--param",
            "a=1",
            "--param",
            "b=2",
            "--orientation",
            "LANDSCAPE",
            "--paper-size",
            "letter",
            "--copies",
            "3",
            "--pdf",
            "--pdf-output",
            "x.pdf",
            "--pages",
            "1-3,5",
            "--duplex",
            "long",
            "--color",
            "grayscale",
            "--timeout",
            "60",
            "--dry-run",
            "-v",
            "--no-color",
        ])
        .unwrap();
        assert_eq!(c.params, vec!["a=1", "b=2"]);
        assert_eq!(
            (c.orientation, c.paper_size),
            (Some(Orientation::Landscape), Some(PaperSize::Letter))
        );
        assert_eq!(
            (c.copies, c.duplex, c.color, c.timeout),
            (3, Duplex::Long, ColorMode::Grayscale, Some(60))
        );
    }

    #[test]
    fn rejects_invalid_values() {
        assert!(parse(&["--report", "R", "--copies", "0"]).is_err());
        assert!(parse(&["--report", "R", "--orientation", "portait"]).is_err());
        assert!(parse(&["--report", "R", "--paper-size", "Tabloid"]).is_err());
        assert!(parse(&["--report", "R", "-v", "-q"]).is_err());
        assert!(parse(&["--print"]).is_err(), "--report é obrigatório");
        assert!(parse(&["--list-printers"]).is_ok());
    }
}
