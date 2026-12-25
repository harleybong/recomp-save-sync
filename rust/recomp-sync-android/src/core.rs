//! Plano de sync do núcleo Android, isolado do crate do PC.
//!
//! Antes este crate dependia da biblioteca inteira do PC
//! (`recomp-sync`) e confiava no LTO para descartar servidor,
//! descoberta, capas e atualizador. Agora só entra o que o Android
//! usa: os tipos do manifesto, o plano preguiçoso e o glob
//! preparado. As regras são as mesmas do `plan_sync_lazy` de
//! `rust/recomp-sync/src/sync_core.rs`; os testes daqui espelham os
//! de lá e qualquer mudança de regra tem de entrar nos dois lados
//! na mesma rodada.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::glob::PreparedInclude;

/// Uma ação de sync decidida pelo plano.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncAction {
    pub rel: String,
    /// `"pull"` (outro -> local) ou `"push"` (local -> outro).
    pub direction: String,
    pub reason: String,
}

/// Entrada de manifesto com hash opcional, o caso do Android.
///
/// No Android o hash lê o arquivo via Shizuku, o que é caro; por
/// isso o manifesto local chega sem hash (`sha256: None`) e só se
/// calcula quando o tamanho/mtime diferem. O manifesto remoto
/// (servidor do PC) traz sempre o hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaybeHashedEntry {
    pub rel: String,
    pub size: u64,
    pub mtime: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// Plano preguiçoso: ações, arquivos cujo hash local ainda falta
/// para decidir e quantos já estavam iguais.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LazyPlan {
    pub actions: Vec<SyncAction>,
    /// `rel`s com tamanho/mtime diferentes e hash local em falta (e
    /// hash remoto presente): o chamador calcula o hash local e
    /// volta a chamar `plan_sync_lazy` com ele preenchido. Sem hash
    /// remoto também não há o que comparar; aí decide-se pelo mtime.
    pub need_hash: Vec<String>,
    pub skipped_equal: usize,
}

/// Compara manifesto local com remoto e decide o que copiar.
/// Vence o mais recente por mtime; hash igual é nada a fazer.
///
/// Regras (as mesmas do núcleo do PC):
/// - mesmo tamanho E mesmo mtime: igual, sem ler o arquivo;
/// - hashes presentes e iguais: igual;
/// - hash local em falta (e remoto presente) com tamanho/mtime
///   diferentes: vai para `need_hash`, o chamador calcula-o e
///   repete a chamada;
/// - no resto, vence o mais recente por mtime (mtime igual com
///   conteúdo diferente: aplica-se o remoto e o backup protege o
///   local);
/// - só existe de um lado: copia-se para o outro.
///
/// Os padrões `include` chegam preparados (`PreparedInclude`), uma
/// preparação por plano em vez de uma por arquivo.
pub fn plan_sync_lazy(
    local: &HashMap<String, MaybeHashedEntry>,
    remote: &HashMap<String, MaybeHashedEntry>,
    include: &PreparedInclude,
) -> LazyPlan {
    let mut plan = LazyPlan::default();
    let mut rels: Vec<&String> = local
        .keys()
        .chain(remote.keys())
        .filter(|rel| include.matches(rel))
        .collect();
    rels.sort_unstable();
    rels.dedup();
    for rel in rels {
        let a = local.get(rel);
        let b = remote.get(rel);
        match (a, b) {
            (Some(a), Some(b)) => {
                // Hashes conhecidos dos dois lados decidem primeiro:
                // se forem iguais, o conteúdo é igual; se diferirem,
                // o conteúdo difere mesmo com tamanho e mtime iguais
                // (nesse caso cai na decisão por mtime abaixo).
                if let (Some(ah), Some(bh)) = (&a.sha256, &b.sha256) {
                    if ah == bh {
                        plan.skipped_equal += 1;
                        continue;
                    }
                } else {
                    // Mesmo tamanho E mesmo mtime: não vale a pena
                    // ler o arquivo nem calcular o SHA-256. Só vale
                    // quando não se sabe que o conteúdo difere.
                    if a.size == b.size && a.mtime == b.mtime {
                        plan.skipped_equal += 1;
                        continue;
                    }
                    if a.sha256.is_none() && b.sha256.is_some() {
                        plan.need_hash.push(rel.clone());
                        continue;
                    }
                }
                if a.mtime == b.mtime {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: "conteúdo diferente, mtime exatamente igual — remoto aplicado, local preservado em backup".to_string(),
                    });
                } else if a.mtime > b.mtime {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "push".to_string(),
                        reason: format!("local mais recente ({:.0} > {:.0})", a.mtime, b.mtime),
                    });
                } else {
                    plan.actions.push(SyncAction {
                        rel: rel.clone(),
                        direction: "pull".to_string(),
                        reason: format!("remoto mais recente ({:.0} > {:.0})", b.mtime, a.mtime),
                    });
                }
            }
            (Some(_), None) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "push".to_string(),
                reason: "só existe no local".to_string(),
            }),
            (None, Some(_)) => plan.actions.push(SyncAction {
                rel: rel.clone(),
                direction: "pull".to_string(),
                reason: "só existe no remoto".to_string(),
            }),
            (None, None) => {}
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(rel: &str, size: u64, mtime: f64, sha: Option<&str>) -> MaybeHashedEntry {
        MaybeHashedEntry {
            rel: rel.to_string(),
            size,
            mtime,
            sha256: sha.map(|s| s.to_string()),
        }
    }

    // Espelho do teste `plan_sync_lazy_sem_hash` do núcleo do PC.
    #[test]
    fn plan_sync_lazy_sem_hash() {
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        local.insert("a".into(), mk("a", 10, 100.0, None));
        remote.insert("a".into(), mk("a", 10, 100.0, Some("aaaa")));
        local.insert("b".into(), mk("b", 10, 200.0, None));
        remote.insert("b".into(), mk("b", 10, 100.0, Some("bbbb")));
        local.insert("c".into(), mk("c", 10, 200.0, Some("cccc")));
        remote.insert("c".into(), mk("c", 10, 100.0, Some("cccc")));
        local.insert("d".into(), mk("d", 10, 200.0, Some("dddd")));
        remote.insert("d".into(), mk("d", 10, 100.0, Some("eeee")));
        local.insert("e".into(), mk("e", 10, 100.0, Some("ffff")));
        remote.insert("e".into(), mk("e", 10, 200.0, Some("gggg")));
        local.insert("f".into(), mk("f", 10, 100.0, None));
        remote.insert("g".into(), mk("g", 10, 100.0, Some("hhhh")));
        let plan = plan_sync_lazy(&local, &remote, &PreparedInclude::new(None));
        assert_eq!(plan.skipped_equal, 2);
        assert_eq!(plan.need_hash, vec!["b".to_string()]);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(plan.actions.len(), 4);
        assert_eq!(by_rel["d"], "push");
        assert_eq!(by_rel["e"], "pull");
        assert_eq!(by_rel["f"], "push");
        assert_eq!(by_rel["g"], "pull");
        local.insert("b".into(), mk("b", 10, 200.0, Some("bbbb")));
        let plan2 = plan_sync_lazy(&local, &remote, &PreparedInclude::new(None));
        assert!(plan2.need_hash.is_empty());
        assert_eq!(plan2.skipped_equal, 3);
    }

    // Espelho do teste `plan_sync_lazy_include_e_mtime_igual` do PC.
    #[test]
    fn plan_sync_lazy_include_e_mtime_igual() {
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        local.insert("a.sav".into(), mk("a.sav", 10, 100.0, Some("aaaa")));
        remote.insert("a.sav".into(), mk("a.sav", 10, 100.0, Some("bbbb")));
        local.insert("b.txt".into(), mk("b.txt", 10, 200.0, None));
        remote.insert("b.txt".into(), mk("b.txt", 10, 100.0, Some("cccc")));
        local.insert("c.sav".into(), mk("c.sav", 10, 200.0, None));
        remote.insert("c.sav".into(), mk("c.sav", 10, 100.0, None));
        let include = PreparedInclude::new(Some(&["*.sav".to_string()]));
        let plan = plan_sync_lazy(&local, &remote, &include);
        assert!(plan.need_hash.is_empty());
        assert_eq!(plan.actions.len(), 2);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(by_rel["a.sav"], "pull");
        assert_eq!(by_rel["c.sav"], "push");
    }
}
