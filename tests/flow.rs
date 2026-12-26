//! Fluxo completo contra um servidor simulado (wiremock) e um backend de impressão falso.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use clap::Parser;
use nova_report_print::cli::{Cli, ColorMode, Duplex, PaperSize};
use nova_report_print::error::{AppError, Result};
use nova_report_print::print::{PrintBackend, PrintJob};
use nova_report_print::{pdf, run};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "nrt_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const RID: &str = "6f0a2c1e-0000-4000-8000-000000000001";

#[derive(Default)]
struct FakePrinter {
    printers: Vec<String>,
    jobs: Mutex<Vec<(PrintJob, u32)>>,
}

impl PrintBackend for FakePrinter {
    fn list_printers(&self) -> Result<Vec<String>> {
        Ok(self.printers.clone())
    }
    fn printer_exists(&self, name: &str) -> Result<bool> {
        Ok(self.printers.iter().any(|p| p == name))
    }
    fn describe(&self, job: &PrintJob, file: &Path) -> String {
        format!("fake {} {}", job.printer, file.display())
    }
    fn submit(&self, job: &PrintJob, file: &Path) -> Result<Option<String>> {
        let pages = pdf::page_count(&std::fs::read(file).unwrap())?;
        self.jobs.lock().unwrap().push((job.clone(), pages));
        Ok(Some(format!("{}-7", job.printer)))
    }
}

fn printer() -> Arc<FakePrinter> {
    Arc::new(FakePrinter {
        printers: vec!["HP".into(), "Zebra".into()],
        ..Default::default()
    })
}

fn cli(server: &MockServer, args: &[&str]) -> Cli {
    let base = server.uri();
    // sem --config: o arquivo padrão fica desligado por XDG_CONFIG_HOME em `env`
    let mut all = vec!["nova-report-print", "--report-server", base.as_str()];
    all.extend_from_slice(args);
    Cli::try_parse_from(all).unwrap()
}

fn env(k: &str) -> Option<String> {
    match k {
        "NOVA_REPORT_TOKEN" => Some(TOKEN.into()),
        "XDG_CONFIG_HOME" => Some("/nao/existe".into()),
        _ => None,
    }
}

async fn server() -> MockServer {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/reports"))
        .and(query_param("recursive", "true"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "id": RID, "name": "Etiqueta", "folder": "/Expedicao" },
            { "id": "outro", "name": "Etiqueta Grande", "folder": "/Expedicao" }
        ])))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/api/v1/reports/{RID}/parameters")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "name": "cliente", "type": "string", "label": "Cliente", "required": true },
            { "name": "turnos", "type": "int", "multiValue": true },
            { "name": "start", "type": "date", "defaultValue": "2026-12-01" }
        ])))
        .mount(&s)
        .await;
    s
}

fn pdf_response(pages: u32) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "application/pdf")
        .insert_header("content-disposition", "attachment; filename=\"Etiqueta.pdf\"; filename*=UTF-8''Etiqueta%20Expedi%C3%A7%C3%A3o.pdf")
        .insert_header("x-execution-id", "exec-1")
        .set_body_bytes(pdf::sample(pages))
}

#[tokio::test]
async fn saves_pdf_with_page_override_typed_params_and_page_cut() {
    let s = server().await;
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/reports/{RID}/render")))
        .and(body_partial_json(json!({
            "format": "pdf",
            "parameters": { "cliente": "ACME", "turnos": [1, 2] },
            "page": { "paperSize": "Letter", "orientation": "landscape" }
        })))
        .respond_with(pdf_response(5))
        .expect(1)
        .mount(&s)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("saida.pdf");
    let c = cli(
        &s,
        &[
            "--report",
            "/Expedicao/Etiqueta",
            "--param",
            "cliente=ACME",
            "--param",
            "turnos=1",
            "--param",
            "turnos=2",
            "--paper-size",
            "Letter",
            "--orientation",
            "landscape",
            "--pdf-output",
            out.to_str().unwrap(),
            "--pages",
            "2-3",
        ],
    );
    let summary = run(&c, &env, printer()).await.unwrap();
    assert_eq!(pdf::page_count(&std::fs::read(&out).unwrap()).unwrap(), 2);
    assert_eq!(
        (summary.pages, summary.report.as_str()),
        (2, "/Expedicao/Etiqueta")
    );
    assert_eq!(summary.execution_id.as_deref(), Some("exec-1"));
    assert!(summary.to_string().contains("PDF salvo em"));
}

#[tokio::test]
async fn prints_with_all_options_and_keeps_full_pdf_for_lp() {
    let s = server().await;
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/reports/{RID}/render")))
        .respond_with(pdf_response(4))
        .mount(&s)
        .await;
    let p = printer();
    let c = cli(
        &s,
        &[
            "--report",
            "etiqueta",
            "--param",
            "cliente=ACME",
            "--print",
            "--printer",
            "Zebra",
            "--copies",
            "3",
            "--duplex",
            "long",
            "--color",
            "grayscale",
            "--pages",
            "1,3",
            "--paper-size",
            "A4",
        ],
    );
    let summary = run(&c, &env, p.clone()).await.unwrap();
    let jobs = p.jobs.lock().unwrap();
    assert_eq!(jobs.len(), 1);
    let (job, pdf_pages) = &jobs[0];
    assert_eq!(
        *pdf_pages, 4,
        "o lp recebe o PDF inteiro e recorta com page-ranges"
    );
    assert_eq!(
        (job.printer.as_str(), job.copies, job.duplex, job.color),
        ("Zebra", 3, Duplex::Long, ColorMode::Grayscale)
    );
    assert_eq!(
        (job.pages.to_cups(), job.media, job.title.as_str()),
        ("1,3".into(), Some(PaperSize::A4), "Etiqueta")
    );
    assert_eq!(summary.job_id.as_deref(), Some("Zebra-7"));
    assert_eq!(summary.pdf_path, None);
}

#[tokio::test]
async fn dry_run_renders_but_does_not_write_or_print() {
    let s = server().await;
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/reports/{RID}/render")))
        .respond_with(pdf_response(2))
        .expect(1)
        .mount(&s)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.pdf");
    let p = printer();
    let c = cli(
        &s,
        &[
            "--report",
            "Etiqueta",
            "--param",
            "cliente=A",
            "--print",
            "--printer",
            "HP",
            "--pdf-output",
            out.to_str().unwrap(),
            "--dry-run",
        ],
    );
    let summary = run(&c, &env, p.clone()).await.unwrap();
    assert!(!out.exists());
    assert!(p.jobs.lock().unwrap().is_empty());
    let text = summary.to_string();
    assert!(
        text.contains("PDF seria salvo em") && text.contains("Impressão (não enviada): fake HP"),
        "{text}"
    );
}

#[tokio::test]
async fn validation_errors_before_calling_the_server() {
    let s = MockServer::start().await; // nenhuma rota: qualquer chamada falharia com 404
    let cases: Vec<(Vec<&str>, i32, &str)> = vec![
        (vec!["--report", "Etiqueta"], 2, "nada a fazer"),
        (
            vec!["--report", "Etiqueta", "--print"],
            2,
            "--print exige --printer",
        ),
        (
            vec!["--report", "Etiqueta", "--print", "--printer", "Canon"],
            6,
            "disponíveis: HP, Zebra",
        ),
        (
            vec!["--report", "Etiqueta", "--pdf", "--pages", "3-1"],
            2,
            "--pages",
        ),
    ];
    for (args, code, msg) in cases {
        let err = run(&cli(&s, &args), &env, printer()).await.unwrap_err();
        assert_eq!(err.exit_code(), code, "{args:?}: {err}");
        assert!(err.to_string().contains(msg), "{args:?}: {err}");
    }
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn server_errors_map_to_exit_codes() {
    let s = server().await;
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/reports/{RID}/render")))
        .respond_with(
            ResponseTemplate::new(422)
                .set_body_json(json!({"error":"render_failed","message":"sem dados"})),
        )
        .mount(&s)
        .await;
    let pdf = ["--pdf-output", "/nao/existe/x.pdf"];
    let mut args = vec!["--report", "Etiqueta", "--param", "cliente=A"];
    args.extend(pdf);
    let err = run(&cli(&s, &args), &env, printer()).await.unwrap_err();
    assert!(
        matches!(&err, AppError::Render(m) if m == "sem dados"),
        "{err}"
    );

    let err = run(
        &cli(&s, &["--report", "Inexistente", "--pdf"]),
        &env,
        printer(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.exit_code(), 4, "{err}");

    let err = run(
        &cli(&s, &["--report", "Etiqueta", "--pdf"]),
        &env,
        printer(),
    )
    .await
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("obrigatório não informado: cliente (Cliente)"),
        "{err}"
    );

    let err = run(
        &cli(
            &s,
            &[
                "--report",
                "Etiqueta",
                "--pdf",
                "--param",
                "x=1",
                "--param",
                "cliente=A",
            ],
        ),
        &env,
        printer(),
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("desconhecido"), "{err}");

    let bad_token = |k: &str| {
        if k == "NOVA_REPORT_TOKEN" {
            Some("nrt_revogado".to_string())
        } else {
            env(k)
        }
    };
    let s401 = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(json!({"error":"unauthorized","message":"não autenticado"})),
        )
        .mount(&s401)
        .await;
    let err = run(
        &cli(&s401, &["--report", "Etiqueta", "--pdf"]),
        &bad_token,
        printer(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.exit_code(), 3, "{err}");
}

#[tokio::test]
async fn timeout_covers_rendering() {
    let s = server().await;
    Mock::given(method("POST"))
        .and(path(format!("/api/v1/reports/{RID}/render")))
        .respond_with(pdf_response(1).set_delay(Duration::from_secs(3)))
        .mount(&s)
        .await;
    let started = std::time::Instant::now();
    let err = run(
        &cli(
            &s,
            &[
                "--report",
                "Etiqueta",
                "--param",
                "cliente=A",
                "--pdf",
                "--dry-run",
                "--timeout",
                "1",
            ],
        ),
        &env,
        printer(),
    )
    .await
    .unwrap_err();
    assert_eq!(err.exit_code(), 7, "{err}");
    assert!(started.elapsed() < Duration::from_secs(3));
}
