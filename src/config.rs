//! Configuração: CLI > variáveis de ambiente > arquivo de configuração > padrões.
//!
//! O arquivo guarda o que não deve ir na linha de comando (o token aparece no histórico do shell e no
//! `ps`) e o que se repete em toda chamada (servidor, impressora padrão, tempo limite).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::cli::Cli;
use crate::error::{AppError, Result};

pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
pub const ENV_SERVER: &str = "NOVA_REPORT_SERVER";
pub const ENV_TOKEN: &str = "NOVA_REPORT_TOKEN";

/// `config.json`. Todos os campos são opcionais.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    /// URL do servidor (ex.: `http://localhost:8080`).
    pub server: Option<String>,
    /// Token de API (`nrt_...`). Prefira `token_file` ou `NOVA_REPORT_TOKEN`.
    pub token: Option<String>,
    /// Arquivo com o token (relativo à pasta do config).
    pub token_file: Option<PathBuf>,
    /// Impressora padrão de `--print`.
    pub printer: Option<String>,
    /// Tempo limite padrão, em segundos.
    pub timeout_secs: Option<u64>,
}

/// Configuração efetiva de uma execução.
#[derive(Debug, Clone)]
pub struct Settings {
    pub server: String,
    pub token: String,
    pub printer: Option<String>,
    pub timeout: Duration,
}

/// `$XDG_CONFIG_HOME/nova-report-print/config.json` ou `~/.config/nova-report-print/config.json`.
pub fn default_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = env("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))?;
    Some(base.join("nova-report-print").join("config.json"))
}

/// Lê o config indicado (obrigatório existir) ou o padrão (opcional). Devolve o conteúdo e a pasta dele.
pub fn load(
    explicit: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(FileConfig, Option<PathBuf>)> {
    let (path, required) = match explicit {
        Some(p) => (p.to_path_buf(), true),
        None => match default_path(env) {
            Some(p) => (p, false),
            None => return Ok((FileConfig::default(), None)),
        },
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if !required && e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((FileConfig::default(), None));
        }
        Err(e) => {
            return Err(AppError::Usage(format!(
                "não foi possível ler o config {}: {e}",
                path.display()
            )));
        }
    };
    let cfg: FileConfig = serde_json::from_str(&text)
        .map_err(|e| AppError::Usage(format!("config {} inválido: {e}", path.display())))?;
    if cfg.token.is_some() {
        warn_if_readable_by_others(&path);
    }
    tracing::debug!(config = %path.display(), "configuração carregada");
    Ok((cfg, path.parent().map(Path::to_path_buf)))
}

/// Combina CLI, ambiente e arquivo.
pub fn resolve(cli: &Cli, env: &dyn Fn(&str) -> Option<String>) -> Result<Settings> {
    let (file, dir) = load(cli.config.as_deref(), env)?;
    let server = cli
        .report_server
        .clone()
        .or_else(|| env(ENV_SERVER))
        .or(file.server.clone())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Usage(format!(
                "informe o servidor: --report-server <url>, {ENV_SERVER} ou \"server\" no config"
            ))
        })?;
    if !(server.starts_with("http://") || server.starts_with("https://")) {
        return Err(AppError::Usage(format!(
            "--report-server deve começar com http:// ou https:// (recebido: {server})"
        )));
    }
    let token = token(cli, &file, dir.as_deref(), env)?;
    let printer = cli
        .printer
        .clone()
        .or(file.printer.clone())
        .filter(|p| !p.trim().is_empty());
    let secs = cli
        .timeout
        .or(file.timeout_secs)
        .unwrap_or(DEFAULT_TIMEOUT_SECS);
    if secs == 0 || secs > 3600 {
        return Err(AppError::Usage(
            "timeout deve estar entre 1 e 3600 segundos".into(),
        ));
    }
    Ok(Settings {
        server,
        token,
        printer,
        timeout: Duration::from_secs(secs),
    })
}

/// Ordem: `--token-file` > `NOVA_REPORT_TOKEN` > `token_file` do config > `token` do config.
fn token(
    cli: &Cli,
    file: &FileConfig,
    dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<String> {
    let from_file = |p: &Path| -> Result<String> {
        let t = std::fs::read_to_string(p).map_err(|e| {
            AppError::Usage(format!(
                "não foi possível ler o token em {}: {e}",
                p.display()
            ))
        })?;
        warn_if_readable_by_others(p);
        Ok(t.trim().to_string())
    };
    let raw = if let Some(p) = &cli.token_file {
        from_file(p)?
    } else if let Some(t) = env(ENV_TOKEN) {
        t.trim().to_string()
    } else if let Some(p) = &file.token_file {
        let p = if p.is_relative() {
            dir.map(|d| d.join(p)).unwrap_or_else(|| p.clone())
        } else {
            p.clone()
        };
        from_file(&p)?
    } else {
        file.token.clone().unwrap_or_default().trim().to_string()
    };
    if raw.is_empty() {
        return Err(AppError::Auth(format!(
            "token de API não informado: use {ENV_TOKEN}, --token-file ou \"token_file\" no config \
             (crie o token no servidor em Usuários → Tokens de API)"
        )));
    }
    if !raw.starts_with("nrt_") {
        return Err(AppError::Auth(
            "token de API inválido: deve começar com nrt_".into(),
        ));
    }
    Ok(raw)
}

/// Unix: avisa se o arquivo com o token puder ser lido por grupo/outros (esperado 0600).
fn warn_if_readable_by_others(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::metadata(path) {
            let mode = m.permissions().mode() & 0o777;
            if mode & 0o077 != 0 {
                tracing::warn!(
                    arquivo = %path.display(),
                    "o arquivo com o token pode ser lido por outros usuários (permissão {mode:o}); use chmod 600"
                );
            }
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::collections::HashMap;

    const TOKEN: &str = "nrt_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn cli(args: &[&str]) -> Cli {
        Cli::try_parse_from(
            std::iter::once("x")
                .chain(["--report", "R"])
                .chain(args.iter().copied()),
        )
        .unwrap()
    }

    fn env_of(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let m: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k: &str| m.get(k).cloned()
    }

    fn tmp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn cli_beats_env_beats_file() {
        let d = tmp_dir();
        let cfg = d.path().join("config.json");
        std::fs::write(
            &cfg,
            r#"{"server":"http://arquivo:1","printer":"Arq","timeout_secs":45}"#,
        )
        .unwrap();
        let env = env_of(&[(ENV_SERVER, "http://env:2"), (ENV_TOKEN, TOKEN)]);
        let c = cli(&["--config", cfg.to_str().unwrap()]);
        let s = resolve(&c, &env).unwrap();
        assert_eq!(
            (s.server.as_str(), s.printer.as_deref(), s.timeout.as_secs()),
            ("http://env:2", Some("Arq"), 45)
        );
        let c = cli(&[
            "--config",
            cfg.to_str().unwrap(),
            "--report-server",
            "http://cli:3",
            "--printer",
            "P",
            "--timeout",
            "5",
        ]);
        let s = resolve(&c, &env).unwrap();
        assert_eq!(
            (s.server.as_str(), s.printer.as_deref(), s.timeout.as_secs()),
            ("http://cli:3", Some("P"), 5)
        );
        assert_eq!(s.token, TOKEN);
    }

    #[test]
    fn token_file_relative_to_config_and_errors() {
        let d = tmp_dir();
        std::fs::write(d.path().join("svc.token"), format!("{TOKEN}\n")).unwrap();
        let cfg = d.path().join("config.json");
        std::fs::write(&cfg, r#"{"server":"http://h","token_file":"svc.token"}"#).unwrap();
        let nada = d.path().join("nada");
        let none = env_of(&[("XDG_CONFIG_HOME", nada.to_str().unwrap())]);
        assert_eq!(
            resolve(&cli(&["--config", cfg.to_str().unwrap()]), &none)
                .unwrap()
                .token,
            TOKEN
        );
        // sem token: erro de autenticação; servidor ausente/sem esquema: erro de uso
        std::fs::write(&cfg, r#"{"server":"http://h"}"#).unwrap();
        assert!(matches!(
            resolve(&cli(&["--config", cfg.to_str().unwrap()]), &none),
            Err(AppError::Auth(_))
        ));
        assert!(matches!(
            resolve(
                &cli(&[]),
                &env_of(&[(ENV_TOKEN, TOKEN), ("XDG_CONFIG_HOME", "/nao/existe")])
            ),
            Err(AppError::Usage(_))
        ));
        assert!(matches!(
            resolve(
                &cli(&["--report-server", "localhost:8080"]),
                &env_of(&[(ENV_TOKEN, TOKEN)])
            ),
            Err(AppError::Usage(_))
        ));
        assert!(matches!(
            resolve(
                &cli(&["--report-server", "http://h"]),
                &env_of(&[(ENV_TOKEN, "eyJabc")])
            ),
            Err(AppError::Auth(_))
        ));
        // config explícito inexistente ou com campo desconhecido
        assert!(matches!(
            resolve(&cli(&["--config", "/nao/existe.json"]), &none),
            Err(AppError::Usage(_))
        ));
        std::fs::write(&cfg, r#"{"servidor":"http://h"}"#).unwrap();
        assert!(matches!(
            resolve(&cli(&["--config", cfg.to_str().unwrap()]), &none),
            Err(AppError::Usage(_))
        ));
    }
}
