//! Glob estilo `fnmatch` com padrão preparado.
//!
//! O padrão é analisado uma vez em `PreparedGlob::new` (tokens);
//! `matches` não aloca: percorre os tokens e os caracteres do texto
//! por deslocamento de bytes, com retrocesso só para o último `*`.
//! Semântica igual à do `fnmatch_case` do núcleo do PC
//! (`rust/recomp-sync/src/sync_core.rs`): `*` casa com qualquer
//! texto (incluindo `/`), `?` com um caractere, `[seq]` e `[!seq]`
//! com intervalos e `[` sem fechar é literal. Inclusive a
//! particularidade antiga de um `]` logo no início da classe ser
//! consumido sem entrar no conjunto, para não mudar comportamento
//! numa otimização.

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Literal(char),
    AnyChar,
    Star,
    Class {
        negate: bool,
        ranges: Vec<(char, char)>,
    },
}

impl Token {
    fn matches_char(&self, ch: char) -> bool {
        match self {
            Token::Literal(c) => *c == ch,
            Token::AnyChar => true,
            Token::Star => false,
            Token::Class { negate, ranges } => {
                let inside = ranges.iter().any(|(lo, hi)| *lo <= ch && ch <= *hi);
                inside != *negate
            }
        }
    }
}

/// Padrão glob analisado uma vez, reutilizável para muitos textos.
/// A preparação aloca os tokens; cada `matches` não aloca nada.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedGlob {
    tokens: Vec<Token>,
}

impl PreparedGlob {
    pub fn new(pattern: &str) -> Self {
        let chars: Vec<char> = pattern.chars().collect();
        let mut tokens: Vec<Token> = Vec::with_capacity(chars.len());
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '*' => {
                    // Estrelas seguidas valem uma só.
                    if !matches!(tokens.last(), Some(Token::Star)) {
                        tokens.push(Token::Star);
                    }
                    i += 1;
                }
                '?' => {
                    tokens.push(Token::AnyChar);
                    i += 1;
                }
                '[' => match parse_class(&chars, i) {
                    Some((token, next)) => {
                        tokens.push(token);
                        i = next;
                    }
                    None => {
                        // `[` sem fechar: literal, como no núcleo do PC.
                        tokens.push(Token::Literal('['));
                        i += 1;
                    }
                },
                c => {
                    tokens.push(Token::Literal(c));
                    i += 1;
                }
            }
        }
        PreparedGlob { tokens }
    }

    /// Casa o texto sem alocar. Algoritmo guloso clássico de
    /// wildcard: ao falhar depois de um `*`, volta ao `*` e faz a
    /// estrela consumir mais um caractere.
    pub fn matches(&self, text: &str) -> bool {
        let tokens = &self.tokens;
        let mut ti = 0usize;
        let mut pos = 0usize; // deslocamento em bytes no texto
                              // Último `*` visto: (índice do token, posição no texto a
                              // partir da qual a estrela ainda pode consumir mais).
        let mut star: Option<(usize, usize)> = None;
        while pos < text.len() {
            let ch = text[pos..].chars().next().unwrap();
            if ti < tokens.len() {
                if matches!(tokens[ti], Token::Star) {
                    star = Some((ti, pos));
                    ti += 1;
                    continue;
                }
                if tokens[ti].matches_char(ch) {
                    ti += 1;
                    pos += ch.len_utf8();
                    continue;
                }
            }
            match star {
                Some((star_ti, star_pos)) => {
                    let consumed = text[star_pos..].chars().next().unwrap();
                    let next = star_pos + consumed.len_utf8();
                    star = Some((star_ti, next));
                    ti = star_ti + 1;
                    pos = next;
                }
                None => return false,
            }
        }
        while ti < tokens.len() && matches!(tokens[ti], Token::Star) {
            ti += 1;
        }
        ti == tokens.len()
    }
}

/// Lê a classe que começa em `chars[start] == '['`. Devolve o token
/// e o índice logo depois do `]` que fecha, ou `None` se não fechar.
fn parse_class(chars: &[char], start: usize) -> Option<(Token, usize)> {
    let mut i = start + 1;
    let negate = i < chars.len() && chars[i] == '!';
    if negate {
        i += 1;
    }
    let mut ranges: Vec<(char, char)> = Vec::new();
    // Um `]` logo no início é consumido sem entrar no conjunto:
    // paridade exata com o `glob_match` antigo do núcleo do PC,
    // que saltava esse `]` sem o marcar como correspondido.
    if i < chars.len() && chars[i] == ']' {
        i += 1;
    }
    while i < chars.len() {
        if chars[i] == ']' {
            return Some((Token::Class { negate, ranges }, i + 1));
        }
        if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] != ']' {
            ranges.push((chars[i], chars[i + 2]));
            i += 3;
        } else {
            ranges.push((chars[i], chars[i]));
            i += 1;
        }
    }
    None
}

/// Casa `text` com um padrão glob, preparando o padrão na hora.
/// Para o mesmo padrão contra muitos textos, prefira
/// `PreparedGlob` ou `PreparedInclude`.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    PreparedGlob::new(pattern).matches(text)
}

/// Padrões `include` do perfil, preparados uma vez por plano.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedInclude {
    match_all: bool,
    patterns: Vec<PreparedGlob>,
}

impl PreparedInclude {
    pub fn new(include: Option<&[String]>) -> Self {
        match include {
            None => PreparedInclude {
                match_all: true,
                patterns: Vec::new(),
            },
            Some(list) if list.is_empty() || (list.len() == 1 && list[0] == "*") => {
                PreparedInclude {
                    match_all: true,
                    patterns: Vec::new(),
                }
            }
            Some(list) => PreparedInclude {
                match_all: false,
                patterns: list.iter().map(|p| PreparedGlob::new(p)).collect(),
            },
        }
    }

    /// Igual ao `matches_include` do núcleo do PC: casa com o
    /// caminho relativo completo, sem a `/` inicial, ou só com o
    /// nome do arquivo.
    pub fn matches(&self, rel: &str) -> bool {
        if self.match_all {
            return true;
        }
        let name = rel.rsplit('/').next().unwrap_or(rel);
        let rel_no_slash = rel.strip_prefix('/').unwrap_or(rel);
        self.patterns
            .iter()
            .any(|pat| pat.matches(rel) || pat.matches(rel_no_slash) || pat.matches(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(pattern: &str, text: &str, expected: bool) {
        assert_eq!(
            PreparedGlob::new(pattern).matches(text),
            expected,
            "padrão {pattern:?} texto {text:?}"
        );
        assert_eq!(glob_match(pattern, text), expected);
    }

    #[test]
    fn estrela_e_interrogacao() {
        check("*", "", true);
        check("*", "a/b/c.sav", true);
        check("*.sav", "sub/x.sav", true);
        check("*.sav", "sub/x.txt", false);
        check("profile*.jkr", "profile1.jkr", true);
        check("profile*.jkr", "profile.jkr", true);
        check("a?c", "abc", true);
        check("a?c", "ac", false);
        check("a?c", "abbc", false);
        check("**", "abc", true);
        check("a**b", "ab", true);
        check("a*b*c", "aXbYc", true);
        check("a*b*c", "acb", false);
        check("*a*a*a*b", "aaaaaaaaaaaaaaaaaaaaaab", true);
        check("*a*a*a*b", "aaaaaaaaaaaaaaaaaaaaaa", false);
        check("", "", true);
        check("", "a", false);
        check("abc", "abc", true);
        check("abc", "abcd", false);
        check("abc", "ab", false);
    }

    #[test]
    fn classes() {
        check("[abc].sav", "b.sav", true);
        check("[abc].sav", "d.sav", false);
        check("[a-z].sav", "m.sav", true);
        check("[a-z].sav", "M.sav", false);
        check("[!a-z].sav", "M.sav", true);
        check("[!a-z].sav", "m.sav", false);
        // Paridade com o glob antigo: `]` inicial da classe é
        // consumido sem entrar no conjunto.
        check("[]a]", "]", false);
        check("[]a]", "a", true);
        check("[]a]", "b", false);
        check("[!]a]", "b", true);
        check("[!]a]", "]", true);
        check("[a-]", "-", true);
        check("[a-]", "a", true);
        check("[a-]", "b", false);
        check("[-a]", "-", true);
        check("[z-a]", "m", false);
        check("[0-9][0-9]", "42", true);
        check("[0-9][0-9]", "4a", false);
    }

    #[test]
    fn colchete_sem_fechar_e_literal() {
        check("[", "[", true);
        check("[", "a", false);
        check("[]", "[]", true);
        check("[!]", "[!]", true);
        check("[abc", "[abc", true);
        check("[abc", "a", false);
        check("a[", "a[", true);
    }

    #[test]
    fn unicode_sem_quebrar() {
        check("*.sav", "pasta/ação.sav", true);
        check("ação?", "ação1", true);
        check("?", "é", true);
        check("??", "é", false);
        check("[à-ÿ]", "é", true);
        check("*é*", "café.sav", true);
    }

    #[test]
    fn include_preparado() {
        assert!(PreparedInclude::new(None).matches("qualquer/coisa.txt"));
        assert!(PreparedInclude::new(Some(&[])).matches("a.txt"));
        assert!(PreparedInclude::new(Some(&["*".to_string()])).matches("a/b.txt"));
        let inc = PreparedInclude::new(Some(&["*.sav".to_string(), "profile*.jkr".to_string()]));
        assert!(inc.matches("sub/x.sav"));
        assert!(inc.matches("profile1.jkr"));
        assert!(inc.matches("pasta/profile2.jkr"));
        assert!(!inc.matches("sub/x.txt"));
        let inc2 = PreparedInclude::new(Some(&["save/*.dat".to_string()]));
        assert!(inc2.matches("save/a.dat"));
        assert!(inc2.matches("/save/a.dat"));
        assert!(!inc2.matches("outra/a.dat"));
    }

    #[test]
    fn padrao_reutilizavel() {
        let pat = PreparedGlob::new("*.sav");
        for (text, expected) in [("a.sav", true), ("b.txt", false), ("c/d.sav", true)] {
            assert_eq!(pat.matches(text), expected);
        }
    }

    // Referência: implementação antiga do núcleo do PC, só para o
    // teste de paridade exaustivo abaixo. Não usar fora daqui.
    fn glob_antigo(pattern: &[char], text: &[char]) -> bool {
        if pattern.is_empty() {
            return text.is_empty();
        }
        match pattern[0] {
            '*' => {
                for skip in 0..=text.len() {
                    if glob_antigo(&pattern[1..], &text[skip..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !text.is_empty() && glob_antigo(&pattern[1..], &text[1..]),
            '[' => {
                if text.is_empty() {
                    return false;
                }
                let mut i = 1;
                let negate = i < pattern.len() && pattern[i] == '!';
                if negate {
                    i += 1;
                }
                if i < pattern.len() && pattern[i] == ']' {
                    i += 1;
                }
                let mut matched = false;
                let mut closed = false;
                while i < pattern.len() {
                    if pattern[i] == ']' {
                        closed = true;
                        break;
                    }
                    if i + 2 < pattern.len() && pattern[i + 1] == '-' && pattern[i + 2] != ']' {
                        if pattern[i] <= text[0] && text[0] <= pattern[i + 2] {
                            matched = true;
                        }
                        i += 3;
                    } else {
                        if pattern[i] == text[0] {
                            matched = true;
                        }
                        i += 1;
                    }
                }
                if !closed {
                    return text[0] == '[' && glob_antigo(&pattern[1..], &text[1..]);
                }
                if matched != negate {
                    glob_antigo(&pattern[i + 1..], &text[1..])
                } else {
                    false
                }
            }
            c => !text.is_empty() && text[0] == c && glob_antigo(&pattern[1..], &text[1..]),
        }
    }

    fn fnmatch_antigo(pattern: &str, text: &str) -> bool {
        if pattern == "*" {
            return true;
        }
        let has_meta = |s: &str| s.bytes().any(|b| matches!(b, b'*' | b'?' | b'['));
        if !has_meta(pattern) {
            return pattern == text;
        }
        if let Some(suffix) = pattern.strip_prefix('*') {
            if !has_meta(suffix) {
                return text.ends_with(suffix);
            }
        }
        if let Some(prefix) = pattern.strip_suffix('*') {
            if !has_meta(prefix) {
                return text.starts_with(prefix);
            }
        }
        let p: Vec<char> = pattern.chars().collect();
        let t: Vec<char> = text.chars().collect();
        glob_antigo(&p, &t)
    }

    #[test]
    fn paridade_exaustiva_com_o_glob_antigo() {
        fn gerar(alfabeto: &[char], max: usize) -> Vec<String> {
            let mut out = vec![String::new()];
            let mut cur = vec![String::new()];
            for _ in 0..max {
                let mut next = Vec::new();
                for s in &cur {
                    for c in alfabeto {
                        let mut t = s.clone();
                        t.push(*c);
                        next.push(t);
                    }
                }
                out.extend(next.iter().cloned());
                cur = next;
            }
            out
        }
        let padroes = gerar(&['a', 'b', '*', '?', '[', ']', '!', '-'], 3);
        let textos = gerar(&['a', 'b', '-', '[', ']', '!'], 3);
        for p in &padroes {
            let preparado = PreparedGlob::new(p);
            for t in &textos {
                assert_eq!(
                    preparado.matches(t),
                    fnmatch_antigo(p, t),
                    "padrão {p:?} texto {t:?}"
                );
            }
        }
    }
}
