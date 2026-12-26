//! Contagem e recorte de páginas do PDF renderizado.

use lopdf::Document;

use crate::error::{AppError, Result};
use crate::pages::PageRanges;

pub fn page_count(bytes: &[u8]) -> Result<u32> {
    let doc = Document::load_mem(bytes)
        .map_err(|e| AppError::Render(format!("PDF inválido recebido do servidor: {e}")))?;
    Ok(doc.get_pages().len() as u32)
}

/// Mantém só as páginas de `ranges` (todas, se vazio).
pub fn select_pages(bytes: &[u8], ranges: &PageRanges) -> Result<Vec<u8>> {
    if ranges.is_all() {
        return Ok(bytes.to_vec());
    }
    let mut doc =
        Document::load_mem(bytes).map_err(|e| AppError::Render(format!("PDF inválido: {e}")))?;
    let remove: Vec<u32> = doc
        .get_pages()
        .keys()
        .copied()
        .filter(|p| !ranges.contains(*p))
        .collect();
    doc.delete_pages(&remove);
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| AppError::Other(format!("falha ao gravar o PDF recortado: {e}")))?;
    Ok(out)
}

/// PDF mínimo com `n` páginas A4 (para testes).
#[doc(hidden)]
pub fn sample(n: u32) -> Vec<u8> {
    use lopdf::{Object, Stream, dictionary};
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for i in 1..=n {
        let content = doc.add_object(Stream::new(
            dictionary! {},
            format!("% pagina {i}").into_bytes(),
        ));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        kids.push(Object::Reference(page));
    }
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n as i64 }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_selects_pages() {
        let pdf = sample(6);
        assert_eq!(page_count(&pdf).unwrap(), 6);
        let cut = select_pages(&pdf, &PageRanges::parse("1-2,5").unwrap()).unwrap();
        assert_eq!(page_count(&cut).unwrap(), 3);
        let doc = Document::load_mem(&cut).unwrap();
        let texts: Vec<String> = doc
            .get_pages()
            .values()
            .map(|id| String::from_utf8_lossy(&doc.get_page_content(*id).unwrap()).into_owned())
            .collect();
        assert_eq!(texts, vec!["% pagina 1", "% pagina 2", "% pagina 5"]);
        assert_eq!(select_pages(&pdf, &PageRanges::default()).unwrap(), pdf);
        assert!(page_count(b"nao e pdf").is_err());
    }
}
