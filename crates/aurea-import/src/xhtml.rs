use aurea_core::text::normalize_paragraph;
use quick_xml::events::Event;

use super::xml;

/// Plain text extracted from one XHTML document.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Extracted {
    pub paragraphs: Vec<String>,
    pub title: Option<String>,
}

/// Extracts paragraphs and the first heading from an XHTML chapter.
pub(super) fn extract(document: &str) -> Extracted {
    let mut extractor = Extractor::default();
    let mut reader = xml::reader(document);
    let mut skip_depth = 0_usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if skip_depth > 0 {
                    skip_depth += 1;
                    continue;
                }
                let name = element.local_name().as_ref().to_owned();
                if is_skipped(&name) {
                    skip_depth = 1;
                    continue;
                }
                if is_block(&name) {
                    extractor.flush();
                }
                if is_heading(&name) {
                    extractor.start_heading();
                }
            }
            Ok(Event::End(element)) => {
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }
                let name = element.local_name().as_ref().to_owned();
                if is_heading(&name) {
                    extractor.end_heading();
                }
                if is_block(&name) {
                    extractor.flush();
                }
            }
            Ok(Event::Eof) => break,
            Ok(event) => {
                if skip_depth == 0 {
                    if let Some(text) = xml::text_of(&event) {
                        extractor.push_text(&text);
                    }
                }
            }
            Err(_) => {
                // Real EPUBs contain broken markup. Keep what was read so far
                // instead of losing the whole chapter.
                break;
            }
        }
    }
    extractor.flush();
    Extracted {
        paragraphs: extractor.paragraphs,
        title: extractor.title,
    }
}

#[derive(Default)]
struct Extractor {
    paragraph: String,
    paragraphs: Vec<String>,
    title: Option<String>,
    heading: Option<String>,
}

impl Extractor {
    fn push_text(&mut self, text: &str) {
        self.paragraph.push_str(text);
        if let Some(heading) = &mut self.heading {
            heading.push_str(text);
        }
    }

    fn flush(&mut self) {
        let normalized = normalize_paragraph(&self.paragraph);
        if !normalized.is_empty() {
            self.paragraphs.push(normalized);
        }
        self.paragraph.clear();
    }

    fn start_heading(&mut self) {
        if self.heading.is_none() {
            self.heading = Some(String::new());
        }
    }

    fn end_heading(&mut self) {
        if let Some(heading) = self.heading.take() {
            if self.title.is_none() {
                let normalized = normalize_paragraph(&heading);
                if !normalized.is_empty() {
                    self.title = Some(normalized);
                }
            }
        }
    }
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3")
}

fn is_skipped(name: &str) -> bool {
    matches!(name, "head" | "script" | "style" | "title")
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "br"
            | "li"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "blockquote"
            | "section"
            | "article"
            | "td"
            | "tr"
            | "table"
            | "ul"
            | "ol"
            | "pre"
            | "hr"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_paragraphs_and_title() {
        let html = r#"<html><head><title>x</title><style>.a{}</style></head>
            <body><h1>Capítulo uno</h1><p>Hola&nbsp;mundo &amp; adiós.</p>
            <p>Segunda <b>frase</b>.</p><script>alert(1)</script></body></html>"#;
        let extracted = extract(html);
        assert_eq!(extracted.title.as_deref(), Some("Capítulo uno"));
        assert_eq!(
            extracted.paragraphs,
            vec!["Capítulo uno", "Hola mundo & adiós.", "Segunda frase."]
        );
    }

    #[test]
    fn breaks_paragraphs_on_br_and_nested_blocks() {
        let html = "<body><div>Uno<br/>Dos</div><ul><li>Tres</li><li>Cuatro</li></ul></body>";
        assert_eq!(
            extract(html).paragraphs,
            vec!["Uno", "Dos", "Tres", "Cuatro"]
        );
    }

    #[test]
    fn keeps_unknown_entities_as_text() {
        let html = "<body><p>Raro &foo; aquí.</p></body>";
        assert_eq!(extract(html).paragraphs, vec!["Raro &foo; aquí."]);
    }

    #[test]
    fn tolerates_broken_markup() {
        let html = "<body><p>Sin cerrar <b>negrita</p><p>Otra";
        let extracted = extract(html);
        assert!(!extracted.paragraphs.is_empty());
        assert!(extracted
            .paragraphs
            .iter()
            .any(|p| p.contains("Sin cerrar")));
    }
}
