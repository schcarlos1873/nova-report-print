//! Cliente da API do nova-report-server (`/api/v1`), autenticado por token de API.

use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{AppError, Result};

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ReportSummary {
    pub id: String,
    pub name: String,
    pub folder: String,
}

/// Parâmetro declarado no `.nrep` (`GET /reports/{id}/parameters`).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParamDef {
    pub name: String,
    #[serde(rename = "type", default = "default_type")]
    pub param_type: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default_value: Option<Value>,
    #[serde(default)]
    pub multi_value: bool,
}

fn default_type() -> String {
    "string".into()
}

/// PDF renderizado.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub bytes: Vec<u8>,
    /// Nome sugerido em `Content-Disposition` (já sem separadores de caminho).
    pub file_name: Option<String>,
    pub execution_id: Option<String>,
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Client {
    /// `server`: `http://host:8080`, com ou sem `/` ou `/api/v1` no fim.
    pub fn new(server: &str, token: &str, timeout: Duration) -> Result<Self> {
        let base = server.trim().trim_end_matches('/');
        let base = base.strip_suffix("/api/v1").unwrap_or(base).to_string();
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(timeout.min(Duration::from_secs(10)))
            .user_agent(concat!("nova-report-print/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| AppError::Other(format!("cliente HTTP: {e}")))?;
        Ok(Self {
            http,
            base,
            token: token.to_string(),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{path}", self.base)
    }

    async fn send(&self, req: reqwest::RequestBuilder, what: &str) -> Result<reqwest::Response> {
        let res = req
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|e| self.net_error(e, what))?;
        if res.status().is_success() {
            return Ok(res);
        }
        let status = res.status();
        let body: Value = res.json().await.unwrap_or(Value::Null);
        let msg = body["message"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| status.to_string());
        Err(match status {
            StatusCode::UNAUTHORIZED => AppError::Auth(format!(
                "token recusado pelo servidor ({msg}): verifique se não foi revogado ou expirou"
            )),
            StatusCode::FORBIDDEN => {
                AppError::Auth(format!("o usuário do token não tem permissão para {what}"))
            }
            StatusCode::NOT_FOUND => AppError::NotFound(format!("{what}: {msg}")),
            StatusCode::UNPROCESSABLE_ENTITY => AppError::Render(msg),
            StatusCode::BAD_REQUEST => AppError::Usage(msg),
            StatusCode::GATEWAY_TIMEOUT => AppError::Timeout(format!(
                "o servidor excedeu o tempo de renderização ({msg})"
            )),
            StatusCode::SERVICE_UNAVAILABLE => {
                AppError::Render(format!("servidor ocupado ({msg}); tente novamente"))
            }
            _ => AppError::Other(format!("{what}: HTTP {status}: {msg}")),
        })
    }

    fn net_error(&self, e: reqwest::Error, what: &str) -> AppError {
        if e.is_timeout() {
            AppError::Timeout(format!("tempo limite esgotado ao {what}"))
        } else if e.is_connect() {
            AppError::Other(format!(
                "não foi possível conectar em {}: {}",
                self.base,
                root_cause(&e)
            ))
        } else {
            AppError::Other(format!("falha ao {what}: {}", root_cause(&e)))
        }
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        what: &str,
    ) -> Result<T> {
        let res = self
            .send(self.http.get(self.url(path)).query(query), what)
            .await?;
        res.json()
            .await
            .map_err(|e| AppError::Other(format!("resposta inesperada ao {what}: {e}")))
    }

    /// Relatórios cujo nome/descrição/pasta contém `q`, em todas as pastas.
    pub async fn search_reports(&self, q: &str) -> Result<Vec<ReportSummary>> {
        self.get_json(
            "/reports",
            &[("q", q), ("recursive", "true"), ("limit", "500")],
            "buscar o relatório",
        )
        .await
    }

    pub async fn parameters(&self, report_id: &str) -> Result<Vec<ParamDef>> {
        self.get_json(
            &format!("/reports/{report_id}/parameters"),
            &[],
            "ler os parâmetros do relatório",
        )
        .await
    }

    /// `POST /reports/{id}/render` em PDF. `page`: `{paperSize?, orientation?}` ou `None`.
    pub async fn render_pdf(
        &self,
        report_id: &str,
        parameters: &Value,
        page: Option<Value>,
    ) -> Result<Rendered> {
        let mut body = serde_json::json!({ "format": "pdf", "parameters": parameters });
        if let Some(p) = page {
            body["page"] = p;
        }
        let what = "renderizar o relatório";
        let res = self
            .send(
                self.http
                    .post(self.url(&format!("/reports/{report_id}/render")))
                    .json(&body),
                what,
            )
            .await?;
        let header = |name: &str| {
            res.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let file_name = header("content-disposition")
            .as_deref()
            .and_then(disposition_file_name);
        let execution_id = header("x-execution-id");
        let bytes = res
            .bytes()
            .await
            .map_err(|e| self.net_error(e, what))?
            .to_vec();
        if !bytes.starts_with(b"%PDF") {
            return Err(AppError::Render("o servidor não devolveu um PDF".into()));
        }
        Ok(Rendered {
            bytes,
            file_name,
            execution_id,
        })
    }
}

fn root_cause(e: &(dyn std::error::Error + 'static)) -> String {
    let mut cur = e;
    while let Some(next) = cur.source() {
        cur = next;
    }
    cur.to_string()
}

/// `filename*=UTF-8''...` (preferido) ou `filename="..."`; remove separadores de caminho.
pub fn disposition_file_name(header: &str) -> Option<String> {
    let mut plain = None;
    for part in header.split(';').map(str::trim) {
        if let Some(v) = part.strip_prefix("filename*=") {
            let v = v.trim_matches('"');
            let v = v.split_once("''").map_or(v, |(_, rest)| rest);
            if let Some(decoded) = percent_decode(v) {
                return sanitize(&decoded);
            }
        } else if let Some(v) = part.strip_prefix("filename=") {
            plain = Some(v.trim_matches('"').to_string());
        }
    }
    plain.and_then(|p| sanitize(&p))
}

fn percent_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn sanitize(name: &str) -> Option<String> {
    let n: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_string();
    (!n.is_empty()).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_from_content_disposition() {
        assert_eq!(
            disposition_file_name(r#"attachment; filename="Etiqueta_.pdf"; filename*=UTF-8''Etiqueta%20Expedi%C3%A7%C3%A3o.pdf"#).as_deref(),
            Some("Etiqueta Expedição.pdf")
        );
        assert_eq!(
            disposition_file_name(r#"attachment; filename="../x.pdf""#).as_deref(),
            Some("_x.pdf")
        );
        assert_eq!(disposition_file_name("attachment").as_deref(), None);
    }

    #[test]
    fn base_url_normalization() {
        let t = Duration::from_secs(1);
        for s in [
            "http://h:8080",
            "http://h:8080/",
            "http://h:8080/api/v1",
            "http://h:8080/api/v1/",
        ] {
            assert_eq!(
                Client::new(s, "nrt_x", t).unwrap().url("/reports"),
                "http://h:8080/api/v1/reports",
                "{s}"
            );
        }
    }
}
