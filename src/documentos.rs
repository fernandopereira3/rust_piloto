//! Documentos para imprimir a partir de um modelo timbrado (≈ Funcoes/documentos.py do SisUni).
//!
//! O modelo `documentos/timbrado.docx` tem o corpo vazio: cabeçalho (clínica, logo) e
//! rodapé já vêm prontos e são editados no Word/LibreOffice. Aqui só se escreve o corpo.
//! O sistema devolve o .docx (sem converter para PDF): o usuário abre, imprime ou salva.

use std::io::{Cursor, Read, Write};

const TIMBRADO: &str = "documentos/timbrado.docx";
pub const MIME_DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

/// Um parágrafo do Word. `texto` é o que o usuário digitou: é escapado aqui.
/// Quebras de linha viram <w:br/> (a posologia pode ter várias linhas).
pub fn paragrafo(texto: &str, negrito: bool, tamanho_pt: u32, centralizado: bool) -> String {
    let escapado = texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let linhas: Vec<String> = escapado
        .lines()
        .map(|l| format!(r#"<w:t xml:space="preserve">{l}</w:t>"#))
        .collect();
    format!(
        r#"<w:p><w:pPr>{jc}</w:pPr><w:r><w:rPr>{b}<w:sz w:val="{sz}"/></w:rPr>{t}</w:r></w:p>"#,
        jc = if centralizado { r#"<w:jc w:val="center"/>"# } else { "" },
        b = if negrito { "<w:b/>" } else { "" },
        sz = tamanho_pt * 2, // o Word mede em meio-ponto
        t = linhas.join("<w:br/>"),
    )
}

/// Copia o timbrado trocando o corpo do documento por `corpo` (parágrafos do Word).
/// ≈ novo_documento_timbrado() + doc.save(buffer)
pub fn documento_timbrado(corpo: &str) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let modelo = std::fs::read(TIMBRADO)?; // ? devolve o erro se o arquivo não existir
    let mut entrada = zip::ZipArchive::new(Cursor::new(modelo))?;
    let mut saida = zip::ZipWriter::new(Cursor::new(Vec::new()));

    for i in 0..entrada.len() {
        let mut arquivo = entrada.by_index(i)?;
        if arquivo.name()? == "word/document.xml" {
            let mut xml = String::new();
            arquivo.read_to_string(&mut xml)?;
            // o corpo fica entre <w:body> e <w:sectPr> (que guarda página, cabeçalho e rodapé)
            let inicio = xml.find("<w:body>").ok_or("timbrado sem <w:body>")? + "<w:body>".len();
            let fim = xml.rfind("<w:sectPr").ok_or("timbrado sem <w:sectPr>")?;
            let novo = format!("{}{}{}", &xml[..inicio], corpo, &xml[fim..]);
            saida.start_file("word/document.xml", zip::write::SimpleFileOptions::default())?;
            saida.write_all(novo.as_bytes())?;
        } else {
            saida.raw_copy_file(arquivo)?; // cabeçalho, rodapé, logos: copiados sem mexer
        }
    }
    Ok(saida.finish()?.into_inner())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escapa_e_quebra_linhas() {
        let p = paragrafo("a < b & c\nlinha 2", false, 11, false);
        assert!(p.contains("a &lt; b &amp; c</w:t><w:br/><w:t"));
        assert!(p.contains(r#"<w:sz w:val="22"/>"#));
    }

    #[test]
    fn corpo_entra_no_timbrado() {
        let docx = documento_timbrado(&paragrafo("RECEITUÁRIO", true, 14, true)).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(docx)).unwrap();
        let mut xml = String::new();
        z.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();
        assert!(xml.contains("RECEITUÁRIO") && xml.contains("<w:sectPr"));
        assert!(z.by_name("word/header1.xml").is_ok()); // cabeçalho continua lá
    }
}
