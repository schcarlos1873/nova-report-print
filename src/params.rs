//! `--param chave=valor` → objeto `parameters` do render, convertido pelo tipo declarado no `.nrep`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::client::ParamDef;
use crate::error::{AppError, Result};

/// Agrupa `k=v` mantendo a ordem dos valores; a mesma chave repetida acumula.
pub fn parse_pairs(raw: &[String]) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in raw {
        let (k, v) = p
            .split_once('=')
            .ok_or_else(|| AppError::Usage(format!("--param \"{p}\": use chave=valor")))?;
        let k = k.trim();
        if k.is_empty() {
            return Err(AppError::Usage(format!("--param \"{p}\": chave vazia")));
        }
        out.entry(k.to_string()).or_default().push(v.to_string());
    }
    Ok(out)
}

/// Valida contra a declaração e converte. Parâmetros omitidos ficam de fora: o servidor aplica o padrão.
pub fn build(defs: &[ParamDef], raw: &[String]) -> Result<Value> {
    let pairs = parse_pairs(raw)?;
    let mut out = Map::new();
    for (key, values) in pairs {
        let def = defs
            .iter()
            .find(|d| d.name.eq_ignore_ascii_case(&key))
            .ok_or_else(|| {
                let known: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
                AppError::Usage(if known.is_empty() {
                    format!("--param {key}: o relatório não tem parâmetros")
                } else {
                    format!(
                        "--param {key}: parâmetro desconhecido (disponíveis: {})",
                        known.join(", ")
                    )
                })
            })?;
        let value = if def.multi_value {
            let mut items = Vec::new();
            for v in &values {
                for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    items.push(convert(def, part)?);
                }
            }
            Value::Array(items)
        } else {
            if values.len() > 1 {
                return Err(AppError::Usage(format!(
                    "--param {}: informado {} vezes, mas o parâmetro aceita um único valor",
                    def.name,
                    values.len()
                )));
            }
            convert(def, &values[0])?
        };
        out.insert(def.name.clone(), value);
    }
    let missing: Vec<String> = defs
        .iter()
        .filter(|d| {
            d.required
                && d.default_value.as_ref().is_none_or(Value::is_null)
                && !out.contains_key(&d.name)
        })
        .map(|d| {
            if d.label.is_empty() || d.label == d.name {
                d.name.clone()
            } else {
                format!("{} ({})", d.name, d.label)
            }
        })
        .collect();
    if !missing.is_empty() {
        return Err(AppError::Usage(format!(
            "parâmetro obrigatório não informado: {}",
            missing.join(", ")
        )));
    }
    Ok(Value::Object(out))
}

fn convert(def: &ParamDef, raw: &str) -> Result<Value> {
    let v = raw.trim();
    let bad = |what: &str| {
        AppError::Usage(format!(
            "--param {}={raw}: valor inválido para {what}",
            def.name
        ))
    };
    Ok(match def.param_type.as_str() {
        "int" => Value::from(v.parse::<i64>().map_err(|_| bad("inteiro"))?),
        "float" => {
            let f: f64 = v
                .replace(',', ".")
                .parse()
                .map_err(|_| bad("número decimal"))?;
            serde_json::Number::from_f64(f)
                .map(Value::Number)
                .ok_or_else(|| bad("número decimal"))?
        }
        "bool" => Value::Bool(match v.to_lowercase().as_str() {
            "true" | "1" | "sim" | "s" | "yes" | "y" => true,
            "false" | "0" | "nao" | "não" | "n" | "no" => false,
            _ => return Err(bad("booleano (true/false)")),
        }),
        "date" => {
            if !is_date(v) {
                return Err(bad("data (AAAA-MM-DD ou DD/MM/AAAA)"));
            }
            Value::String(v.to_string())
        }
        "datetime" => {
            let (d, _) = v.split_once(['T', ' ']).unwrap_or((v, ""));
            if !is_date(d) {
                return Err(bad("data e hora (AAAA-MM-DDTHH:MM:SS)"));
            }
            Value::String(v.to_string())
        }
        _ => Value::String(raw.to_string()),
    })
}

fn is_date(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
        || chrono::NaiveDate::parse_from_str(s, "%d/%m/%Y").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn def(name: &str, ty: &str, required: bool, multi: bool) -> ParamDef {
        ParamDef {
            name: name.into(),
            param_type: ty.into(),
            label: String::new(),
            required,
            default_value: None,
            multi_value: multi,
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn converts_by_declared_type() {
        let defs = vec![
            def("cliente", "string", true, false),
            def("qtd", "int", false, false),
            def("peso", "float", false, false),
            def("ativo", "bool", false, false),
            def("start", "date", false, false),
            def("turnos", "int", false, true),
        ];
        let v = build(
            &defs,
            &s(&[
                "cliente=ACME = Ltda",
                "QTD=3",
                "peso=1,5",
                "ativo=sim",
                "start=2026-12-01",
                "turnos=1",
                "turnos=2,3",
            ]),
        )
        .unwrap();
        assert_eq!(
            v,
            json!({"cliente": "ACME = Ltda", "qtd": 3, "peso": 1.5, "ativo": true, "start": "2026-12-01", "turnos": [1, 2, 3]})
        );
    }

    #[test]
    fn validation_errors() {
        let defs = vec![
            def("cliente", "string", true, false),
            def("qtd", "int", false, false),
            def("d", "date", false, false),
        ];
        let err = |raw: &[&str]| build(&defs, &s(raw)).unwrap_err().to_string();
        assert!(err(&["qtd=1"]).contains("obrigatório não informado: cliente"));
        assert!(err(&["cliente=a", "x=1"]).contains("desconhecido (disponíveis: cliente, qtd, d)"));
        assert!(err(&["cliente=a", "qtd=abc"]).contains("inteiro"));
        assert!(err(&["cliente=a", "qtd=1", "qtd=2"]).contains("único valor"));
        assert!(err(&["cliente=a", "d=2026-13-01"]).contains("data"));
        assert!(err(&["semigual"]).contains("chave=valor"));
        assert!(build(&defs, &s(&["cliente=a", "d=01/12/2026"])).is_ok());
        // obrigatório com padrão pode ser omitido
        let mut with_default = defs.clone();
        with_default[0].default_value = Some(json!("X"));
        assert_eq!(build(&with_default, &[]).unwrap(), json!({}));
    }
}
