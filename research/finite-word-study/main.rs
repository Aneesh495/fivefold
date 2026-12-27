//! Offline command line for the standalone integer-symbol study.
#[path = "../../crates/fivefold-core/src/word_study.rs"]
mod word_study;

use std::fmt::Write as _;
use std::io::{self, Read};
use word_study::{WordAutomaton, WordCertificate, WordStudyError};

const HEADER: &str = "FINITE-WORD-CERTIFICATE-V1";
const MAX_RECEIPT: u64 = 20_000_000;
type CliResult<T> = Result<T, String>;

fn number<T: std::str::FromStr>(s: &str) -> CliResult<T> {
    s.parse().map_err(|_| "invalid integer".to_owned())
}

fn word(s: &str) -> CliResult<Vec<u8>> {
    if s == "-" {
        return Ok(Vec::new());
    }
    if s.is_empty() || s.len() > 60 {
        return Err("invalid word length".into());
    }
    s.bytes()
        .map(|b| match b {
            b'0'..=b'3' => Ok(b - b'0'),
            _ => Err("expected integer symbols 0..3".into()),
        })
        .collect()
}

fn render_word(xs: &[u8]) -> String {
    if xs.is_empty() {
        "-".into()
    } else {
        xs.iter().map(|&x| char::from(b'0' + x)).collect()
    }
}

fn patterns(s: &str) -> CliResult<Vec<Vec<u8>>> {
    if s == "-" {
        Ok(Vec::new())
    } else {
        let rules: Vec<_> = s.split(',').map(word).collect::<CliResult<_>>()?;
        if rules.len() > 16 || rules.iter().any(|p| p.is_empty() || p.len() > 8) {
            return Err("invalid pattern family".into());
        }
        Ok(rules)
    }
}

fn domain<T>(r: Result<T, WordStudyError>) -> CliResult<T> {
    r.map_err(|_| "outside finite study domain or invalid certificate".into())
}

fn polynomial(xs: &[u128]) -> String {
    xs.iter().map(u128::to_string).collect::<Vec<_>>().join(" ")
}

fn encode(c: &WordCertificate) -> String {
    let mut s = String::new();
    writeln!(&mut s, "{HEADER}").unwrap();
    writeln!(&mut s, "{} {} {} {}", c.alphabet, c.length, c.distinguished, c.patterns.len()).unwrap();
    for p in &c.patterns {
        writeln!(&mut s, "{}", render_word(p)).unwrap();
    }
    writeln!(&mut s, "{}", c.prefixes.len()).unwrap();
    for p in &c.prefixes {
        writeln!(&mut s, "{}", render_word(p)).unwrap();
    }
    for row in &c.transitions {
        let fields: Vec<_> = row.iter().map(|v| match v {
            Some(n) => n.to_string(),
            None => "-".into(),
        }).collect();
        writeln!(&mut s, "{}", fields.join(" ")).unwrap();
    }
    for stage in &c.stages {
        for row in stage {
            writeln!(&mut s, "{}", polynomial(row)).unwrap();
        }
    }
    s
}

fn token<'a>(it: &mut impl Iterator<Item = &'a str>) -> CliResult<&'a str> {
    it.next().ok_or_else(|| "truncated certificate".into())
}

fn decode(input: &str) -> CliResult<WordCertificate> {
    let mut it = input.split_whitespace();
    if token(&mut it)? != HEADER {
        return Err("invalid certificate header".into());
    }
    let alphabet: u8 = number(token(&mut it)?)?;
    let length: usize = number(token(&mut it)?)?;
    let distinguished: u8 = number(token(&mut it)?)?;
    let rule_count: usize = number(token(&mut it)?)?;
    if !(2..=4).contains(&alphabet) || length > 60 || distinguished >= alphabet || rule_count > 16 {
        return Err("invalid certificate dimensions".into());
    }
    let mut patterns = Vec::with_capacity(rule_count);
    for _ in 0..rule_count {
        let p = word(token(&mut it)?)?;
        if p.is_empty() || p.len() > 8 {
            return Err("invalid certificate pattern".into());
        }
        patterns.push(p);
    }
    let states: usize = number(token(&mut it)?)?;
    if states == 0 || states > 113 {
        return Err("invalid certificate state count".into());
    }
    let mut prefixes = Vec::with_capacity(states);
    for _ in 0..states {
        let p = word(token(&mut it)?)?;
        if p.len() > 7 {
            return Err("invalid certificate prefix".into());
        }
        prefixes.push(p);
    }
    let mut transitions = Vec::with_capacity(states);
    for _ in 0..states {
        let mut row = Vec::with_capacity(alphabet as usize);
        for _ in 0..alphabet {
            let t = token(&mut it)?;
            if t == "-" {
                row.push(None);
            } else {
                let target: usize = number(t)?;
                if target >= states {
                    return Err("invalid certificate transition".into());
                }
                row.push(Some(target));
            }
        }
        transitions.push(row);
    }
    let mut stages = Vec::with_capacity(length + 1);
    for _ in 0..=length {
        let mut stage = Vec::with_capacity(states);
        for _ in 0..states {
            let mut row = Vec::with_capacity(length + 1);
            for _ in 0..=length {
                row.push(number::<u128>(token(&mut it)?)?);
            }
            stage.push(row);
        }
        stages.push(stage);
    }
    if it.next().is_some() {
        return Err("trailing certificate fields".into());
    }
    let c = WordCertificate { alphabet, patterns, length, distinguished, prefixes, transitions, stages };
    if encode(&c) != input {
        return Err("noncanonical certificate representation".into());
    }
    Ok(c)
}

fn read_receipt() -> CliResult<String> {
    let mut bytes = Vec::new();
    io::stdin().take(MAX_RECEIPT + 1).read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_RECEIPT {
        return Err("certificate exceeds finite byte bound".into());
    }
    String::from_utf8(bytes).map_err(|_| "certificate must be UTF-8".into())
}

fn run(args: &[String]) -> CliResult<String> {
    match args {
        [op] if op == "verify" => {
            let receipt = read_receipt()?;
            let cert = decode(&receipt)?;
            Ok(polynomial(&domain(cert.verify())?))
        }
        [op, a, p, n, d] if op == "count" || op == "certify" => {
            let (alphabet, rules, length, distinguished) =
                (number(a)?, patterns(p)?, number(n)?, number(d)?);
            if op == "certify" {
                let cert = domain(WordCertificate::produce(alphabet, &rules, length, distinguished))?;
                domain(cert.verify())?;
                Ok(encode(&cert))
            } else {
                let automaton = domain(WordAutomaton::new(alphabet, &rules))?;
                Ok(polynomial(&domain(automaton.count_polynomial(length, distinguished))?))
            }
        }
        [op, a, p, d, k, w] if op == "rank" => {
            let automaton = domain(WordAutomaton::new(number(a)?, &patterns(p)?))?;
            Ok(domain(automaton.rank_word(&word(w)?, number(d)?, number(k)?))?
                .map_or_else(|| "none".into(), |n| n.to_string()))
        }
        [op, a, p, n, d, k, i] if op == "unrank" => {
            let automaton = domain(WordAutomaton::new(number(a)?, &patterns(p)?))?;
            Ok(domain(automaton.unrank_word(number(n)?, number(d)?, number(k)?, number(i)?))?
                .map_or_else(|| "none".into(), |w| render_word(&w)))
        }
        _ => Err("usage: count|certify ALPHABET PATTERNS LENGTH DISTINGUISHED; rank ALPHABET PATTERNS DISTINGUISHED COUNT WORD; unrank ALPHABET PATTERNS LENGTH DISTINGUISHED COUNT ORDINAL; verify (stdin)".into())
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(result) => {
            if result.ends_with('\n') {
                print!("{result}");
            } else {
                println!("{result}");
            }
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}
