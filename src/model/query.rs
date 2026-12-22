use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub field: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub terms: Vec<Term>,
    pub text: String,
}

pub fn parse_query(input: &str, is_field: impl Fn(&str) -> bool) -> Query {
    let mut query = Query::default();
    let mut text = String::new();
    let mut at = 0;
    for (range, word) in words(input) {
        match as_term(word) {
            Some(term) if is_field(&term.field) => {
                text.push_str(&input[at..range.start]);
                query.terms.push(term);
                at = range.end;
            }
            _ => {}
        }
    }
    text.push_str(&input[at..]);
    query.text = text.trim().to_string();
    query
}

pub fn toggle_term(input: &str, field: &str, value: &str) -> String {
    let mut applied = false;
    let mut kept: Vec<&str> = Vec::new();
    for (_, word) in words(input) {
        match as_term(word) {
            Some(term) if term.field == field => applied |= term.value.eq_ignore_ascii_case(value),
            _ => kept.push(word),
        }
    }
    let mut out = kept.join(" ");
    if !applied {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&term_text(field, value));
    }
    out
}

pub fn has_term(input: &str, field: &str, value: &str) -> bool {
    words(input)
        .filter_map(|(_, word)| as_term(word))
        .any(|term| term.field == field && term.value.eq_ignore_ascii_case(value))
}

pub fn term_text(field: &str, value: &str) -> String {
    if value.is_empty() || value.contains(|c: char| c.is_whitespace() || c == '"') {
        format!("{field}=\"{}\"", value.replace('"', ""))
    } else {
        format!("{field}={value}")
    }
}

pub fn find_all(haystack: &str, needle: &str, match_case: bool) -> Vec<Range<usize>> {
    if needle.is_empty() {
        return Vec::new();
    }
    if match_case {
        return haystack
            .match_indices(needle)
            .map(|(at, hit)| at..at + hit.len())
            .collect();
    }
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let chars: Vec<(usize, char)> = haystack.char_indices().collect();
    let mut out = Vec::new();
    let mut ix = 0;
    while ix < chars.len() {
        let mut want = needle.iter();
        let mut next = want.next();
        let mut end = ix;
        'hit: while next.is_some() && end < chars.len() {
            for c in chars[end].1.to_lowercase() {
                if next != Some(&c) {
                    break 'hit;
                }
                next = want.next();
            }
            end += 1;
        }
        if next.is_none() && end > ix {
            let stop = chars.get(end).map_or(haystack.len(), |c| c.0);
            out.push(chars[ix].0..stop);
            ix = end;
        } else {
            ix += 1;
        }
    }
    out
}

fn as_term(word: &str) -> Option<Term> {
    let (field, value) = word.split_once('=')?;
    let ok = !field.is_empty()
        && field
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '@'));
    let quoted = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
    let value = if quoted {
        &value[1..value.len() - 1]
    } else {
        value
    };
    (ok && (quoted || !value.is_empty())).then(|| Term {
        field: field.into(),
        value: value.into(),
    })
}

fn words(input: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + input[at..].find(|c: char| !c.is_whitespace())?;
        let mut quoted = false;
        let mut last = ' ';
        let mut end = input.len();
        for (ix, c) in input[start..].char_indices() {
            if c == '"' && (quoted || last == '=') {
                quoted = !quoted;
            } else if c.is_whitespace() && !quoted {
                end = start + ix;
                break;
            }
            last = c;
        }
        at = end;
        Some((start..end, &input[start..end]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_from_filters() {
        let q = parse_query("timed out  level=Error a=b", |f| f == "level");
        assert_eq!(
            q.terms,
            [Term {
                field: "level".into(),
                value: "Error".into()
            }]
        );
        assert_eq!(q.text, "timed out   a=b");
        let q = parse_query("host=\"web 02\" up", |_| true);
        assert_eq!(
            (q.terms[0].value.as_str(), q.text.as_str()),
            ("web 02", "up")
        );
        assert_eq!(
            parse_query("say \"hello there\"", |_| true).text,
            "say \"hello there\""
        );
    }

    #[test]
    fn toggling_twice_gets_back() {
        let on = toggle_term("gateway", "level", "Error");
        assert_eq!(on, "gateway level=Error");
        assert!(has_term(&on, "level", "error"));
        assert_eq!(toggle_term(&on, "level", "Error"), "gateway");
        assert_eq!(toggle_term(&on, "level", "Warn"), "gateway level=Warn");
        let spaced = toggle_term("", "job", "two words");
        assert_eq!(spaced, "job=\"two words\"");
        assert_eq!(toggle_term(&spaced, "job", "two words"), "");
    }

    #[test]
    fn finds_matches_safely() {
        assert_eq!(find_all("Gateway gateway", "gateway", false), [0..7, 8..15]);
        assert_eq!(
            find_all("Gateway gateway", "gateway", true),
            std::slice::from_ref(&(8..15))
        );
        let text = "é É x";
        for hit in find_all(text, "É", false) {
            assert_eq!(text[hit].to_lowercase(), "é");
        }
        assert_eq!(find_all(text, "é", false).len(), 2);
        for hit in find_all("İstanbul", "i", false) {
            let _ = &"İstanbul"[hit];
        }
        assert!(find_all("abc", "", false).is_empty());
    }
}
