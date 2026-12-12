//! Deterministic text normalization and sentence splitting.
//!
//! The splitter returns slices of the input paragraph, never rewritten text,
//! so a read-along layer can map every sentence back to its character range.

/// Normalizes one paragraph: ligatures, quotes, dashes, soft hyphens,
/// hyphenated line breaks and whitespace.
pub fn normalize_paragraph(raw: &str) -> String {
    let mut output = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\u{00AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' => {}
            '\u{00A0}' | '\u{2007}' | '\u{202F}' => output.push(' '),
            '\u{FB00}' => output.push_str("ff"),
            '\u{FB01}' => output.push_str("fi"),
            '\u{FB02}' => output.push_str("fl"),
            '\u{FB03}' => output.push_str("ffi"),
            '\u{FB04}' => output.push_str("ffl"),
            '\u{FB05}' => output.push_str("st"),
            '\u{FB06}' => output.push_str("st"),
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => output.push('"'),
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => output.push('\''),
            '\u{2014}' | '\u{2013}' => output.push(' '),
            '\u{2026}' => output.push_str("..."),
            '\r' | '\n' | '\t' => output.push(' '),
            '-' if consumes_hyphenation(&mut chars) => {}
            other => output.push(other),
        }
    }
    collapse_whitespace(&output)
}

/// Consumes a hyphenated line break (`honor-\nable` -> `honorable`) and
/// reports whether the hyphen was removed.
fn consumes_hyphenation(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    let mut lookahead = chars.clone();
    let mut saw_break = false;
    while let Some(character) = lookahead.peek().copied() {
        if character.is_whitespace() {
            saw_break = true;
            lookahead.next();
        } else {
            break;
        }
    }
    if !saw_break {
        return false;
    }
    let resumes_word = lookahead.next().is_some_and(|c| c.is_lowercase());
    if resumes_word {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
    }
    resumes_word
}

fn collapse_whitespace(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            pending_space = !output.is_empty();
        } else {
            if pending_space {
                output.push(' ');
                pending_space = false;
            }
            output.push(character);
        }
    }
    output
}

/// Splits a paragraph into sentences for the given language.
///
/// Titles and abbreviations before numbers never close a sentence; decimals,
/// URLs, initials and ellipses are protected. The returned strings are
/// trimmed slices of the normalized paragraph.
pub fn split_sentences(paragraph: &str, language: &str) -> Vec<String> {
    split_sentences_with_offsets(paragraph, language)
        .into_iter()
        .map(|(text, _, _)| text)
        .collect()
}

/// Splits a paragraph and returns each sentence with its byte range in the
/// original paragraph. The offsets cover the trimmed sentence exactly.
pub fn split_sentences_with_offsets(
    paragraph: &str,
    language: &str,
) -> Vec<(String, usize, usize)> {
    let chars: Vec<(usize, char)> = paragraph.char_indices().collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut sentences = Vec::new();
    let mut start = 0_usize;
    let mut index = 0_usize;
    while index < chars.len() {
        let (_, character) = chars[index];
        if !is_terminator(character) {
            index += 1;
            continue;
        }
        let mut after = index + 1;
        while after < chars.len() && is_terminator(chars[after].1) {
            after += 1;
        }
        while after < chars.len() && is_closer(chars[after].1) {
            after += 1;
        }
        let mut next = after;
        while next < chars.len() && chars[next].1.is_whitespace() {
            next += 1;
        }
        let closes_sentence = next == chars.len() || starts_sentence(chars[next].1, language);
        let protected = is_protected_period(paragraph, &chars, index, next, language);
        if closes_sentence && !protected {
            let end = chars
                .get(after.saturating_sub(1))
                .map_or(paragraph.len(), |(b, c)| b + c.len_utf8());
            push_trimmed_range(&mut sentences, paragraph, start, end);
            start = chars.get(next).map_or(paragraph.len(), |(b, _)| *b);
            index = next.max(index + 1);
        } else {
            index = after.max(index + 1);
        }
    }
    if start < paragraph.len() {
        push_trimmed_range(&mut sentences, paragraph, start, paragraph.len());
    }
    sentences
}

/// Splits every paragraph of a chapter, flattening the result.
pub fn split_chapter(paragraphs: &[String], language: &str) -> Vec<String> {
    paragraphs
        .iter()
        .flat_map(|paragraph| split_sentences(paragraph, language))
        .collect()
}

fn push_trimmed_range(
    sentences: &mut Vec<(String, usize, usize)>,
    paragraph: &str,
    start: usize,
    end: usize,
) {
    let candidate = &paragraph[start..end];
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        return;
    }
    let leading = candidate.len() - candidate.trim_start().len();
    let trimmed_start = start + leading;
    sentences.push((
        trimmed.to_owned(),
        trimmed_start,
        trimmed_start + trimmed.len(),
    ));
}

fn is_terminator(character: char) -> bool {
    matches!(character, '.' | '!' | '?' | '…')
}

fn is_closer(character: char) -> bool {
    matches!(character, '"' | '\'' | ')' | ']' | '}' | '»' | '”' | '’')
}

fn starts_sentence(character: char, language: &str) -> bool {
    if character.is_uppercase() || character.is_numeric() {
        return true;
    }
    if matches!(
        character,
        '¡' | '¿' | '"' | '\'' | '«' | '(' | '[' | '—' | '-'
    ) {
        return true;
    }
    // Spanish dialogue lines can continue with a lowercase verb after an
    // opening dash, but a period followed by a lowercase word is never a
    // boundary worth trusting without a dash.
    let _ = language;
    false
}

fn is_protected_period(
    paragraph: &str,
    chars: &[(usize, char)],
    index: usize,
    next: usize,
    language: &str,
) -> bool {
    let (byte, character) = chars[index];
    if character != '.' {
        return false;
    }
    let previous = previous_char(chars, index);
    let following = chars.get(next).map(|(_, c)| *c);
    let sits_inside_token = chars
        .get(index + 1)
        .is_some_and(|(_, c)| !c.is_whitespace() && !is_closer(*c));
    if previous.is_some_and(|c| c.is_ascii_digit()) && following.is_some_and(|c| c.is_ascii_digit())
    {
        return true;
    }
    let token = previous_word(paragraph, byte);
    if token.is_empty() {
        return false;
    }
    if token.chars().count() == 1 && token.chars().all(char::is_uppercase) {
        return true;
    }
    let normalized = token.to_ascii_lowercase();
    if abbreviations(language).contains(&normalized.as_str()) {
        return true;
    }
    if number_abbreviations(language).contains(&normalized.as_str())
        && following.is_some_and(|c| c.is_ascii_digit())
    {
        return true;
    }
    if !sits_inside_token {
        return false;
    }
    let word_start = byte - token.len();
    let mut token_start = word_start;
    while token_start > 0 {
        let previous_byte = paragraph[..token_start].len();
        let Some(last) = paragraph[..previous_byte].chars().last() else {
            break;
        };
        if last.is_whitespace() || matches!(last, '(' | ')' | '"' | '\'' | '«' | '»') {
            break;
        }
        token_start -= last.len_utf8();
    }
    let full_token = &paragraph[token_start..byte];
    full_token.contains("://") || full_token.starts_with("www.") || full_token.contains('@')
}

fn previous_char(chars: &[(usize, char)], index: usize) -> Option<char> {
    index
        .checked_sub(1)
        .and_then(|position| chars.get(position))
        .map(|(_, c)| *c)
}

fn previous_word(paragraph: &str, byte: usize) -> &str {
    let prefix = &paragraph[..byte];
    let trimmed_len = prefix
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .len();
    let word = &prefix[..trimmed_len];
    let start = word
        .char_indices()
        .rev()
        .find(|(_, character)| !character.is_alphanumeric())
        .map_or(0, |(position, character)| position + character.len_utf8());
    &word[start..]
}

fn abbreviations(language: &str) -> &'static [&'static str] {
    if language.to_ascii_lowercase().starts_with("es") {
        &[
            "sr", "sra", "srta", "dr", "dra", "prof", "profa", "dña", "ud", "uds", "vds", "lm",
            "excm", "ilmo", "ilma",
        ]
    } else {
        &["mr", "mrs", "ms", "dr", "prof", "st", "jr", "sr"]
    }
}

fn number_abbreviations(language: &str) -> &'static [&'static str] {
    if language.to_ascii_lowercase().starts_with("es") {
        &["cap", "art", "núm", "num", "pág", "pag", "fig", "vol", "nº"]
    } else {
        &["no", "fig", "vol", "ch", "sec", "p"]
    }
}

/// Builds a filesystem-safe slug from a book title.
pub fn slugify(title: &str) -> String {
    let mut slug = String::with_capacity(title.len());
    for character in title.chars() {
        let mapped = match character {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        };
        if mapped.is_ascii_alphanumeric() {
            slug.push(mapped.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_owned();
    if slug.is_empty() {
        "book".to_owned()
    } else {
        slug.chars()
            .take(80)
            .collect::<String>()
            .trim_end_matches('-')
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_ligatures_quotes_and_soft_hyphens() {
        let raw = "La \u{FB01}esta \u{201C}secreta\u{201D} de la isla soft\u{00AD}ware.";
        assert_eq!(
            normalize_paragraph(raw),
            "La fiesta \"secreta\" de la isla software."
        );
    }

    #[test]
    fn joins_hyphenated_line_breaks_and_collapses_whitespace() {
        let raw = "Una pala-\nbra   partida\tpor la mitad.";
        assert_eq!(
            normalize_paragraph(raw),
            "Una palabra partida por la mitad."
        );
    }

    #[test]
    fn splits_simple_sentences() {
        let sentences = split_sentences("El sol salió. Luego se fue. ¿Volverá?", "es");
        assert_eq!(
            sentences,
            vec!["El sol salió.", "Luego se fue.", "¿Volverá?"]
        );
    }

    #[test]
    fn protects_titles_and_initials() {
        let text = "El Sr. García llamó a J. R. Tolkien. Después colgó.";
        let sentences = split_sentences(text, "es");
        assert_eq!(
            sentences,
            vec!["El Sr. García llamó a J. R. Tolkien.", "Después colgó."]
        );
    }

    #[test]
    fn protects_decimals_urls_and_emails() {
        let text = "Cuesta 3.14 euros. Mira https://example.com/a.b ahora. Escribe a ana@example.com. Fin.";
        let sentences = split_sentences(text, "es");
        assert_eq!(
            sentences,
            vec![
                "Cuesta 3.14 euros.",
                "Mira https://example.com/a.b ahora.",
                "Escribe a ana@example.com.",
                "Fin."
            ]
        );
    }

    #[test]
    fn protects_number_abbreviations_only_before_numbers() {
        assert_eq!(
            split_sentences("Cap. 3 empieza aquí. Y sigue.", "es"),
            vec!["Cap. 3 empieza aquí.", "Y sigue."]
        );
        assert_eq!(
            split_sentences("Lo dijo el cap. Del barco. Otra cosa.", "es"),
            vec!["Lo dijo el cap.", "Del barco.", "Otra cosa."]
        );
    }

    #[test]
    fn closes_after_etc_and_ellipsis() {
        assert_eq!(
            split_sentences("Compra pan, leche, etc. Luego vuelve.", "es"),
            vec!["Compra pan, leche, etc.", "Luego vuelve."]
        );
        assert_eq!(
            split_sentences("No sé... Quizá mañana.", "es"),
            vec!["No sé...", "Quizá mañana."]
        );
    }

    #[test]
    fn keeps_quoted_spans_together() {
        let sentences = split_sentences("Dijo: \"Vamos.\" Y se fue.", "es");
        assert_eq!(sentences, vec!["Dijo: \"Vamos.\"", "Y se fue."]);
    }

    #[test]
    fn previous_word_handles_multibyte_delimiters() {
        assert_eq!(previous_word("a «b", 5), "b");
        assert_eq!(previous_word("a \u{2060}b", 6), "b");
    }

    #[test]
    fn sentence_slices_preserve_the_original_text() {
        let paragraph = "Uno. Dos! Tres?";
        let joined = split_sentences(paragraph, "es").join(" ");
        assert_eq!(joined, paragraph);
    }

    #[test]
    fn slugifies_titles() {
        assert_eq!(slugify("Cien años de soledad"), "cien-anos-de-soledad");
        assert_eq!(slugify("  ¿Qué   pasa?  "), "que-pasa");
        assert_eq!(slugify(""), "book");
    }
}
