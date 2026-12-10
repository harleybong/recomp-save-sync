//! Plano de sync para o Android — lógica pura (sem JNI), testável no host.
//!
//! O Kotlin continua dono de tudo o que é Android: Shizuku (ler/escrever
//! arquivos), `SyncClient` (HTTP ao PC) e os workers. O Rust decide O QUÊ
//! copiar — o mesmo `plan_sync_lazy` do núcleo Windows — e o Kotlin
//! executa as transferências. Ver `rust/android-ndk-core.md`.

use std::collections::HashMap;

use recomp_sync::sync_core::{
    LazyPlan, MaybeHashedEntry, SyncAction, matches_include, plan_sync_lazy,
};
use sha2::{Digest, Sha256};

/// Entradas de um manifesto em JSON:
/// `[{"rel": "...", "size": 123, "mtime": 1700000000, "sha256": "abc..." | null}]`.
/// O `sha256` é opcional — o manifesto local do Android chega sem ele
/// (o hash via Shizuku é caro) e só se calcula quando o plano o pede
/// (`need_hash`). O `mtime` pode vir inteiro (segundos, como o Kotlin
/// o lê) ou com fração — o `f64` aceita os dois.
fn parse_manifest(json: &str) -> Result<HashMap<String, MaybeHashedEntry>, String> {
    let entries: Vec<MaybeHashedEntry> =
        serde_json::from_str(json).map_err(|e| format!("manifesto inválido: {e}"))?;
    let mut map = HashMap::with_capacity(entries.len());
    for e in entries {
        map.insert(e.rel.clone(), e);
    }
    Ok(map)
}

/// Padrões `include` em JSON: `["*", "*.sav"]`. Lista vazia ou JSON
/// vazio = sem filtro (tudo passa).
fn parse_include(json: &str) -> Result<Option<Vec<String>>, String> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let list: Vec<String> =
        serde_json::from_str(trimmed).map_err(|e| format!("include inválido: {e}"))?;
    if list.is_empty() {
        Ok(None)
    } else {
        Ok(Some(list))
    }
}

/// Calcula o plano de sync e devolve-o em JSON:
/// `{"actions": [{"rel", "direction": "push"|"pull", "reason"}],
///   "need_hash": ["rel"...], "skipped_equal": n}`.
///
/// `direction: "push"` = o celular envia para o PC; `"pull"` = o
/// celular recebe do PC (com backup local primeiro, como o Kotlin já
/// faz). Fluxo em duas fases (ver `android-ndk-core.md` §2):
/// 1. o Kotlin chama com o manifesto local sem hashes;
/// 2. se `need_hash` vier com arquivos, o Kotlin calcula-lhes o hash
///    (via Shizuku + `sha256Hex`) e volta a chamar com os hashes
///    preenchidos — aí o plano final já não traz `need_hash`.
pub fn plan_sync_json(
    local_json: &str,
    remote_json: &str,
    include_json: &str,
) -> Result<String, String> {
    let local = parse_manifest(local_json)?;
    let remote = parse_manifest(remote_json)?;
    let include = parse_include(include_json)?;
    let include_ref = include.as_deref();
    let plan: LazyPlan = plan_sync_lazy(&local, &remote, include_ref);
    serde_json::to_string(&plan).map_err(|e| format!("não consegui serializar o plano: {e}"))
}

/// Plano do sync inicial forçado, sem olhar ao mtime (o `syncForced`
/// do Kotlin): `source "android"` envia TODOS os arquivos locais;
/// `source "pc"` recebe TODOS os arquivos do PC. Devolve o mesmo
/// formato JSON do `plan_sync_json` (sem `need_hash` — aqui não há
/// decisão por hash).
pub fn plan_initial_sync_json(
    local_json: &str,
    remote_json: &str,
    source: &str,
    include_json: &str,
) -> Result<String, String> {
    let local = parse_manifest(local_json)?;
    let remote = parse_manifest(remote_json)?;
    let include = parse_include(include_json)?;
    let include_ref = include.as_deref();
    let mut actions: Vec<SyncAction> = Vec::new();
    match source {
        "android" => {
            let mut rels: Vec<&String> = local
                .keys()
                .filter(|rel| matches_include(rel, include_ref))
                .collect();
            rels.sort();
            for rel in rels {
                actions.push(SyncAction {
                    rel: rel.clone(),
                    direction: "push".to_string(),
                    reason: "origem: este celular".to_string(),
                });
            }
        }
        "pc" => {
            let mut rels: Vec<&String> = remote
                .keys()
                .filter(|rel| matches_include(rel, include_ref))
                .collect();
            rels.sort();
            for rel in rels {
                actions.push(SyncAction {
                    rel: rel.clone(),
                    direction: "pull".to_string(),
                    reason: "origem: PC".to_string(),
                });
            }
        }
        other => return Err(format!("origem do sync inicial desconhecida: {other}")),
    }
    let plan = LazyPlan {
        actions,
        need_hash: Vec::new(),
        skipped_equal: 0,
    };
    serde_json::to_string(&plan).map_err(|e| format!("não consegui serializar o plano: {e}"))
}

/// SHA-256 hexadecimal de bytes (o Kotlin lê o arquivo via Shizuku e
/// passa os bytes; o hash fica no Rust para haver uma só implementação).
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_json() -> &'static str {
        r#"[{"rel": "a.sav", "size": 10, "mtime": 100, "sha256": null},
            {"rel": "b.sav", "size": 10, "mtime": 200, "sha256": null},
            {"rel": "c.sav", "size": 10, "mtime": 100, "sha256": null}]"#
    }

    fn remote_json() -> &'static str {
        r#"[{"rel": "a.sav", "size": 10, "mtime": 100, "sha256": "aaaa"},
            {"rel": "b.sav", "size": 10, "mtime": 100, "sha256": "bbbb"},
            {"rel": "d.sav", "size": 10, "mtime": 100, "sha256": "dddd"}]"#
    }

    #[test]
    fn plano_json_duas_fases() {
        let out = plan_sync_json(local_json(), remote_json(), r#"["*"]"#).unwrap();
        let plan: LazyPlan = serde_json::from_str(&out).unwrap();
        // a: mesmo tamanho+mtime — igual. c: só local — push.
        // d: só remoto — pull. b: mtime diferente, sem hash — need_hash.
        assert_eq!(plan.skipped_equal, 1);
        assert_eq!(plan.need_hash, vec!["b.sav".to_string()]);
        let by_rel: HashMap<&str, &str> = plan
            .actions
            .iter()
            .map(|a| (a.rel.as_str(), a.direction.as_str()))
            .collect();
        assert_eq!(plan.actions.len(), 2);
        assert_eq!(by_rel["c.sav"], "push");
        assert_eq!(by_rel["d.sav"], "pull");
        // Segunda fase: hash de b preenchido e igual ao remoto — igual.
        let local2 = local_json().replace(
            r#""b.sav", "size": 10, "mtime": 200, "sha256": null"#,
            r#""b.sav", "size": 10, "mtime": 200, "sha256": "bbbb""#,
        );
        let out2 = plan_sync_json(&local2, remote_json(), r#"["*"]"#).unwrap();
        let plan2: LazyPlan = serde_json::from_str(&out2).unwrap();
        assert!(plan2.need_hash.is_empty());
        assert_eq!(plan2.skipped_equal, 2);
    }

    #[test]
    fn plano_inicial_forcado() {
        let out =
            plan_initial_sync_json(local_json(), remote_json(), "android", r#"["*"]"#).unwrap();
        let plan: LazyPlan = serde_json::from_str(&out).unwrap();
        assert_eq!(plan.actions.len(), 3);
        assert!(plan.actions.iter().all(|a| a.direction == "push"));
        let out = plan_initial_sync_json(local_json(), remote_json(), "pc", r#"["*"]"#).unwrap();
        let plan: LazyPlan = serde_json::from_str(&out).unwrap();
        assert_eq!(plan.actions.len(), 3);
        assert!(plan.actions.iter().all(|a| a.direction == "pull"));
        assert!(plan_initial_sync_json(local_json(), remote_json(), "x", r#"["*"]"#).is_err());
    }

    #[test]
    fn plano_json_invalido_da_erro() {
        assert!(plan_sync_json("não-json", remote_json(), r#"["*"]"#).is_err());
        assert!(plan_sync_json(local_json(), remote_json(), "não-json").is_err());
    }

    #[test]
    fn sha256_vetor_conhecido() {
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
