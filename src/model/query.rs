use std::{borrow::Cow, cmp::Ordering, ops::Range};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub field: String,
    pub op: Op,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Is,
    Not,
    Below,
    AtMost,
    Above,
    AtLeast,
}

const OPERATORS: [(&str, Op); 9] = [
    ("<=", Op::AtMost),
    ("=<", Op::AtMost),
    (">=", Op::AtLeast),
    ("=>", Op::AtLeast),
    ("!=", Op::Not),
    ("==", Op::Is),
    ("=", Op::Is),
    ("<", Op::Below),
    (">", Op::Above),
];

impl Op {
    pub fn compares(self) -> bool {
        !matches!(self, Self::Is | Self::Not)
    }

    pub fn allows(self, order: Ordering) -> bool {
        match self {
            Self::Is => order.is_eq(),
            Self::Not => order.is_ne(),
            Self::Below => order.is_lt(),
            Self::AtMost => order.is_le(),
            Self::Above => order.is_gt(),
            Self::AtLeast => order.is_ge(),
        }
    }
}

impl Term {
    pub fn fits(&self, value: &str) -> bool {
        let bare = if self.field.ends_with("_sec") {
            1_000.0
        } else {
            1.0
        };
        let order = compare(value, &self.value, bare);
        let same = || value.eq_ignore_ascii_case(&self.value) || order == Some(Ordering::Equal);
        match self.op {
            Op::Is => same(),
            Op::Not => !same(),
            op => order.is_some_and(|order| op.allows(order)),
        }
    }
}

const UNITS: [(&str, f64); 5] = [
    ("ns", 0.000_001),
    ("µs", 0.001),
    ("us", 0.001),
    ("ms", 1.0),
    ("s", 1_000.0),
];

fn number(text: &str, bare: f64) -> Option<f64> {
    let (digits, scale) = UNITS
        .iter()
        .find_map(|(unit, scale)| Some((text.strip_suffix(unit)?.trim_end(), *scale)))
        .unwrap_or((text, bare));
    let number: f64 = digits.parse().ok()?;
    number.is_finite().then_some(number * scale)
}

fn compare(left: &str, right: &str, bare: f64) -> Option<Ordering> {
    if let (Ok(left), Ok(right)) = (left.parse::<i128>(), right.parse::<i128>()) {
        return Some(left.cmp(&right));
    }
    number(left, bare)?.partial_cmp(&number(right, bare)?)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub terms: Vec<Term>,
    pub text: String,
}

pub fn about_message(field: &str) -> bool {
    matches!(field, "message" | "msg")
}

pub fn phrase(text: &str) -> Cow<'_, str> {
    let Some(rest) = text.strip_prefix('"') else {
        return Cow::Borrowed(text);
    };
    let mut inner = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(next @ ('"' | '\\')) => inner.push(next),
                next => {
                    inner.push(c);
                    inner.extend(next);
                }
            },
            '"' if chars.as_str().is_empty() => break,
            '"' => return Cow::Borrowed(text),
            c => inner.push(c),
        }
    }
    Cow::Owned(inner)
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
            Some(term) if term.field == field && term.op == Op::Is => {
                applied |= term.value.eq_ignore_ascii_case(value)
            }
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
        .any(|term| {
            term.field == field && term.op == Op::Is && term.value.eq_ignore_ascii_case(value)
        })
}

pub fn term_text(field: &str, value: &str) -> String {
    let odd = |c: char| c.is_whitespace() || c == '"';
    if value.is_empty() || value.contains(odd) || value.starts_with(['<', '>', '=']) {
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
    let end = word.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '@')))?;
    let (field, rest) = word.split_at(end);
    OPERATORS.iter().find_map(|&(sign, op)| {
        let term = term(field, op, rest.strip_prefix(sign)?)?;
        let usable = !op.compares() || field == "level" || number(&term.value, 1.0).is_some();
        usable.then_some(term)
    })
}

fn term(field: &str, op: Op, value: &str) -> Option<Term> {
    let quoted = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
    let value = if quoted {
        &value[1..value.len() - 1]
    } else {
        value
    };
    (!field.is_empty() && (quoted || !value.is_empty())).then(|| Term {
        field: field.into(),
        op,
        value: value.into(),
    })
}

fn words(input: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + input[at..].find(|c: char| !c.is_whitespace())?;
        let mut quoted = false;
        let mut escaped = false;
        let mut last = ' ';
        let mut end = input.len();
        for (ix, c) in input[start..].char_indices() {
            if escaped {
                escaped = false;
            } else if quoted && c == '\\' {
                escaped = true;
            } else if c == '"' && (quoted || last == '=' || ix == 0) {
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
                op: Op::Is,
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
    fn comparisons_read_numbers() {
        let read = |word: &str| parse_query(word, |_| true).terms.pop();
        for (word, op) in [
            ("ms<5", Op::Below),
            ("ms<=5", Op::AtMost),
            ("ms=<5", Op::AtMost),
            ("ms>5", Op::Above),
            ("ms>=5", Op::AtLeast),
            ("ms=>5", Op::AtLeast),
            ("ms!=5", Op::Not),
            ("ms==5", Op::Is),
            ("ms=5", Op::Is),
        ] {
            let term = read(word).unwrap();
            assert_eq!((term.field.as_str(), term.op), ("ms", op), "{word}");
            assert_eq!(term.value, "5", "{word}");
        }
        let fits = |word: &str, value: &str| read(word).unwrap().fits(value);
        assert!(fits("ms>500", "501") && !fits("ms>500", "500") && !fits("ms>500", "90"));
        assert!(fits("ms<-1.5", "-2") && fits("ms>=2.5e2", "250") && fits("ms=216", "216.0"));
        assert!(fits("ms!=5", "6") && !fits("ms!=5", "5.0") && fits("status!=ok", "failed"));
        assert!(!fits("ms>5", "fast") && !fits("ms<5", "") && !fits("ms<5", "s"));
        assert!(fits("took>100", "108.353092ms") && fits("took>100", "1.2s"));
        assert!(fits("took<1", "12µs") && !fits("took>100", "56 ms"));
        assert!(fits("took>=1s", "1000ms") && fits("took=1s", "1000") && fits("took<1s", "161"));
        assert!(fits("ttl_sec>100", "110s") && fits("ttl_sec<200", "110s"));
        assert!(fits("ttl_sec<2000ms", "1") && !fits("ttl_sec>110", "110s"));
        assert!(!fits("id=9007199254740993", "9007199254740992"));
        assert!(read("ms>").is_none() && read("ms>abc").is_none() && read(">5").is_none());
        assert_eq!(read("tag=<none>").unwrap().value, "<none>");
        assert_eq!(read("go=>next").unwrap().value, ">next");
        let arrow = term_text("msg", ">5");
        let back = read(&arrow).unwrap();
        assert_eq!((back.op, back.value.as_str()), (Op::Is, ">5"), "{arrow}");
        assert_eq!(toggle_term("ms>5", "ms", "9"), "ms>5 ms=9");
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
