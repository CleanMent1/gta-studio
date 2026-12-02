//! Free-text matching for catalogue searches: accent- and separator-insensitive, with
//! Portuguese/English synonyms and simple Portuguese inflections (plurals, gerunds), so
//! "lixo", "cachorro latindo" or "drive-by" find `CJ_Dumpster`, dog sounds or `Gang_DrivebyLHS`.

/// Groups of interchangeable search words (normalized: lowercase, no accents, alphanumeric).
const SYNONYM_GROUPS: &[&[&str]] = &[
    &["lixo", "lixeira", "cacamba", "dumpster", "trash", "bin", "garbage"],
    &["barril", "tambor", "barrel", "drum"],
    &["caixa", "caixote", "box", "crate"],
    &["cadeira", "chair"],
    &["banco", "bench"],
    &["mesa", "table"],
    &["sofa", "couch"],
    &["cama", "bed"],
    &["arvore", "tree"],
    &["planta", "vaso", "plant"],
    &["poste", "luminaria", "lamp", "streetlight"],
    &["placa", "sign"],
    &["cerca", "fence"],
    &["portao", "gate"],
    &["escada", "stairs", "ladder"],
    &["garrafa", "bottle"],
    &["dinheiro", "money", "cash"],
    &["bandeira", "flag"],
    &["carro", "car", "auto"],
    &["moto", "motocicleta", "motorbike", "motorcycle"],
    &["bicicleta", "bike", "bmx"],
    &["caminhao", "truck"],
    &["onibus", "bus"],
    &["policia", "policial", "police", "cop"],
    &["ambulancia", "ambulance"],
    &["conversar", "conversa", "falar", "dialogo", "talk", "talking", "chat"],
    &["abaixar", "agachar", "proteger", "esconder", "cover", "duck", "cower", "crouch"],
    &["atirar", "tiro", "disparo", "shoot", "shooting", "gunshot", "fire"],
    &["driveby", "drivebys"],
    &["dirigir", "motorista", "driver", "drive", "sit"],
    &["passageiro", "passenger"],
    &["veiculo", "vehicle", "car"],
    &["correr", "corrida", "fugir", "fuga", "run", "running", "sprint"],
    &["andar", "caminhar", "walk", "walking"],
    &["sentar", "sentado", "sit", "sitting", "seat"],
    &["dancar", "danca", "dance", "dancing"],
    &["fumar", "cigarro", "smoke", "smoking"],
    &["beber", "bebida", "drink", "drinking"],
    &["lutar", "luta", "briga", "brigar", "fight", "fighting", "punch"],
    &["render", "rendicao", "surrender", "handsup"],
    &["cumprimentar", "cumprimento", "handshake", "greet"],
    &["parado", "idle", "stance"],
    &["morrer", "morto", "morte", "die", "dead", "death"],
    &["vidro", "janela", "glass", "window"],
    &["cachorro", "cao", "latir", "latido", "dog", "bark"],
    &["pneu", "derrapagem", "derrapar", "skid", "tyre", "tire", "screech"],
    &["explosao", "explodir", "explosion", "explode", "bomb"],
    &["sirene", "giroflex", "siren"],
    &["buzina", "horn"],
    &["porta", "door"],
    &["motor", "engine"],
    &["chuva", "rain"],
    &["trovao", "thunder"],
    &["passos", "pisada", "footstep", "footsteps", "steps"],
    &["impacto", "ricochete", "impact", "ricochet", "bullet"],
    &["telefone", "celular", "phone"],
    &["musica", "radio", "music"],
    &["fogo", "chamas", "chama", "fire", "flame"],
    &["fumaca", "smoke"],
    &["faisca", "faiscas", "spark", "sparks"],
    &["sangue", "blood"],
    &["arma", "weapon", "gun"],
    &["escopeta", "shotgun"],
    &["fuzil", "rifle", "ak47", "m4"],
    &["pistola", "pistol", "colt45", "deagle"],
    &["praia", "beach"],
    &["casa", "house", "home"],
];

const STOP_WORDS: &[&str] = &[
    "a", "o", "as", "os", "um", "uma", "de", "da", "do", "das", "dos", "e", "em", "no", "na", "com", "para", "pra",
    "the", "of", "and", "in", "on", "with",
];

/// Lowercase, strip accents and keep only `[a-z0-9]` (separators removed), e.g. "Drive-By" → "driveby".
pub fn compact(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            let c = match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                other => other,
            };
            c.is_ascii_alphanumeric().then_some(c)
        })
        .collect()
}

/// A parsed query: one group of alternative spellings per meaningful word.
#[derive(Debug, Clone)]
pub struct QueryMatcher {
    groups: Vec<Vec<String>>,
}

impl QueryMatcher {
    /// Parses `query` into word groups (empty query matches everything).
    pub fn new(query: &str) -> Self {
        let mut groups = Vec::new();
        for raw in query.split_whitespace() {
            let word = compact(raw);
            if word.is_empty() || STOP_WORDS.contains(&word.as_str()) {
                continue;
            }
            let mut alts = vec![word.clone()];
            // Portuguese inflections: gerund "latindo" → "latir", plural "barris"/"caixas" → stem.
            if let Some(stem) = word.strip_suffix("ndo").filter(|s| s.len() >= 2) {
                alts.push(format!("{stem}r"));
            }
            if let Some(stem) = word.strip_suffix("oes") {
                alts.push(format!("{stem}ao"));
            }
            // "barris" → "barril", "papeis" → "papel"
            if let Some(stem) = word.strip_suffix("is").filter(|s| s.len() >= 3) {
                alts.push(format!("{stem}il"));
                alts.push(format!("{stem}el"));
            }
            if let Some(stem) = word.strip_suffix('s').filter(|s| s.len() >= 3) {
                alts.push(stem.to_string());
            }
            let base = alts.clone();
            for group in SYNONYM_GROUPS {
                if group.iter().any(|g| base.iter().any(|a| a == g)) {
                    alts.extend(group.iter().map(|g| (*g).to_string()));
                }
            }
            alts.sort();
            alts.dedup();
            groups.push(alts);
        }
        Self { groups }
    }

    /// True when the query has no meaningful words.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Number of query words found (via any alternative) in any of `fields`; 0 = no match.
    pub fn score(&self, fields: &[&str]) -> usize {
        if self.groups.is_empty() {
            return 1;
        }
        let hay: Vec<String> = fields.iter().map(|f| compact(f)).collect();
        self.groups
            .iter()
            .filter(|alts| alts.iter().any(|a| hay.iter().any(|h| h.contains(a.as_str()))))
            .count()
    }

    /// Keeps the items with a positive score, best first (stable for ties).
    pub fn rank<T>(&self, items: impl IntoIterator<Item = T>, fields: impl Fn(&T) -> Vec<String>) -> Vec<T> {
        let mut scored: Vec<(usize, T)> = items
            .into_iter()
            .filter_map(|it| {
                let f = fields(&it);
                let refs: Vec<&str> = f.iter().map(String::as_str).collect();
                let s = self.score(&refs);
                (s > 0).then_some((s, it))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, it)| it).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_and_separators_find_english_names() {
        assert!(QueryMatcher::new("lixo").score(&["CJ_Dumpster3"]) > 0);
        assert!(QueryMatcher::new("barris").score(&["barrel4"]) > 0);
        assert!(QueryMatcher::new("drive-by").score(&["Gang_DrivebyLHS"]) > 0);
        assert!(QueryMatcher::new("cachorro latindo").score(&["dog bark"]) == 2);
        assert!(QueryMatcher::new("abaixar").score(&["cower"]) > 0);
        assert_eq!(QueryMatcher::new("bbq").score(&["barrel4"]), 0);
    }

    #[test]
    fn ranking_prefers_more_words_matched() {
        let m = QueryMatcher::new("carro policia");
        let ranked = m.rank(vec!["car", "police car", "tree"], |s| vec![(*s).to_string()]);
        assert_eq!(ranked, vec!["police car", "car"]);
    }
}
