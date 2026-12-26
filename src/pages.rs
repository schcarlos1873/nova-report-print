//! `--pages 1-3,5`: intervalos de páginas (1-based). `0` (padrão) = todas.

use crate::error::{AppError, Result};

/// Intervalos inclusivos, ordenados e sem sobreposição. Vazio = todas as páginas.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageRanges(pub Vec<(u32, u32)>);

impl PageRanges {
    pub fn parse(raw: &str) -> Result<Self> {
        let raw = raw.trim();
        if raw.is_empty() || raw == "0" {
            return Ok(Self::default());
        }
        let bad = || {
            AppError::Usage(format!(
                "--pages \"{raw}\": use números a partir de 1, ex.: 1-3,5 (0 = todas)"
            ))
        };
        let mut out = Vec::new();
        for part in raw.split(',').map(str::trim) {
            let (a, b) = match part.split_once('-') {
                Some((a, b)) => (
                    a.trim().parse::<u32>().map_err(|_| bad())?,
                    b.trim().parse::<u32>().map_err(|_| bad())?,
                ),
                None => {
                    let n = part.parse::<u32>().map_err(|_| bad())?;
                    (n, n)
                }
            };
            if a == 0 || b < a {
                return Err(bad());
            }
            out.push((a, b));
        }
        out.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::new();
        for (a, b) in out {
            match merged.last_mut() {
                Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        Ok(Self(merged))
    }

    pub fn is_all(&self) -> bool {
        self.0.is_empty()
    }

    /// Confere com o total de páginas do PDF.
    pub fn check(&self, total: u32) -> Result<()> {
        match self.0.last() {
            Some(&(_, end)) if end > total => Err(AppError::Usage(format!(
                "--pages {}: o relatório gerou {total} página(s)",
                self.to_cups()
            ))),
            _ => Ok(()),
        }
    }

    pub fn contains(&self, page: u32) -> bool {
        self.is_all() || self.0.iter().any(|&(a, b)| (a..=b).contains(&page))
    }

    pub fn count(&self, total: u32) -> u32 {
        if self.is_all() {
            total
        } else {
            self.0
                .iter()
                .map(|&(a, b)| b.min(total).saturating_sub(a) + 1)
                .sum()
        }
    }

    /// Formato do CUPS (`page-ranges`): `1-3,5`.
    pub fn to_cups(&self) -> String {
        self.0
            .iter()
            .map(|&(a, b)| {
                if a == b {
                    a.to_string()
                } else {
                    format!("{a}-{b}")
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_merge_and_format() {
        assert!(PageRanges::parse("0").unwrap().is_all());
        assert!(PageRanges::parse("").unwrap().is_all());
        let p = PageRanges::parse("5, 1-3,2-4,7-7").unwrap();
        assert_eq!(p.0, vec![(1, 5), (7, 7)]);
        assert_eq!(p.to_cups(), "1-5,7");
        assert_eq!(p.count(10), 6);
        assert!(p.contains(4) && !p.contains(6));
        assert!(p.check(7).is_ok() && p.check(6).is_err());
        for bad in ["0-2", "3-1", "a", "1,,2", "-1", "1-"] {
            assert!(PageRanges::parse(bad).is_err(), "{bad}");
        }
    }
}
