use std::io::IsTerminal;
use std::sync::Arc;

use clap::Parser;
use nova_report_print::cli::Cli;
use nova_report_print::print::{PrintBackend, cups::Cups};

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    init_logs(&cli);
    let backend: Arc<dyn PrintBackend> = Arc::new(Cups::default());

    if cli.list_printers {
        match backend.list_printers() {
            Ok(list) if list.is_empty() => eprintln!("nenhuma impressora configurada no CUPS"),
            Ok(list) => list.iter().for_each(|p| println!("{p}")),
            Err(e) => exit_with(&e),
        }
        return;
    }

    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    match nova_report_print::run(&cli, &env, backend).await {
        Ok(summary) => {
            if !cli.quiet {
                print!("{summary}");
            }
        }
        Err(e) => exit_with(&e),
    }
}

fn exit_with(e: &nova_report_print::error::AppError) -> ! {
    tracing::error!("{e}");
    std::process::exit(e.exit_code());
}

fn init_logs(cli: &Cli) {
    let level = if cli.verbose {
        "nova_report_print=debug,info"
    } else if cli.quiet {
        "error"
    } else {
        "warn"
    };
    let filter = tracing_subscriber::EnvFilter::try_from_env("NOVA_PRINT_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(level));
    let color =
        !cli.no_color && std::env::var_os("NO_COLOR").is_none() && std::io::stderr().is_terminal();
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(color)
        .with_target(false)
        .without_time()
        .init();
}
