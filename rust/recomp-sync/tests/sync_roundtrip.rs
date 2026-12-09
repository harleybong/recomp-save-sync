//! Teste de integração: volta completa do núcleo — scan, plano,
//! aplicação entre pasta do jogo e store, backup antes de sobrescrever,
//! e o manifesto que o servidor devolveria ao celular.
//!
//! Espelha o fluxo do Python: jogo -> store ao fechar, store -> jogo
//! quando o save do celular chega.

use std::fs;
use std::path::Path;

use recomp_sync::log::null_log;
use recomp_sync::sync_core;

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn sync_ida_e_volta_com_backup() {
    let dir = tempfile::tempdir().unwrap();
    let game = dir.path().join("game/data/save/user");
    let store = dir.path().join("store/windwaker-hd");
    let backups = dir.path().join("save-backups");
    let log = null_log();

    // Save inicial no PC.
    write_file(&game.join("slot1.sav"), b"pc-v1");
    write_file(&game.join("sub/meta.bin"), b"meta");

    // Jogo fecha: pasta do jogo -> store.
    let plan = sync_core::plan_sync(
        &sync_core::scan_folder(&store, None),
        &sync_core::scan_folder(&game, None),
    );
    let changed = sync_core::apply_plan_local(
        &plan,
        &store,
        &game,
        &backups,
        "windwaker-hd",
        &log,
        None,
    );
    assert_eq!(changed.len(), 2);
    assert_eq!(fs::read(store.join("slot1.sav")).unwrap(), b"pc-v1");

    // O celular envia um save mais recente para o store (upload):
    // simula-se escrevendo no store com mtime mais recente.
    write_file(&store.join("slot1.sav"), b"celular-v2");
    let mtime = filetime::FileTime::from_unix_time(1_800_000_000, 0);
    filetime::set_file_times(
        store.join("slot1.sav"),
        mtime,
        mtime,
    )
    .unwrap();

    // Reconciler: store -> pasta do jogo, com backup do save do PC.
    let plan = sync_core::plan_sync(
        &sync_core::scan_folder(&game, None),
        &sync_core::scan_folder(&store, None),
    );
    assert!(plan.actions.iter().any(|a| a.rel == "slot1.sav" && a.direction == "pull"));
    let changed = sync_core::apply_plan_local(
        &plan,
        &game,
        &store,
        &backups,
        "windwaker-hd",
        &log,
        None,
    );
    assert_eq!(changed.len(), 1);
    assert_eq!(fs::read(game.join("slot1.sav")).unwrap(), b"celular-v2");
    // O save do PC (v1) ficou guardado num backup.
    let list = sync_core::list_backups(&backups, "windwaker-hd");
    assert_eq!(list.len(), 1);
    let backup_files: Vec<String> = {
        let mut v = Vec::new();
        let mut stack = vec![list[0].path.clone()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    v.push(p.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
        v.sort();
        v
    };
    assert!(backup_files.contains(&"slot1.sav".to_string()));
    assert_eq!(
        fs::read(list[0].path.join("slot1.sav")).unwrap(),
        b"pc-v1"
    );

    // Manifesto igual dos dois lados: nada a fazer.
    let plan = sync_core::plan_sync(
        &sync_core::scan_folder(&game, None),
        &sync_core::scan_folder(&store, None),
    );
    assert!(!plan.has_changes());
    assert_eq!(plan.skipped_equal, 2);
}

#[test]
fn manifesto_tem_o_formato_do_protocolo() {
    let dir = tempfile::tempdir().unwrap();
    write_file(&dir.path().join("a.sav"), b"hello");
    let files = sync_core::manifest(dir.path(), None);
    assert_eq!(files.len(), 1);
    let json = serde_json::to_value(&files).unwrap();
    assert_eq!(json[0]["rel"], "a.sav");
    assert_eq!(json[0]["size"], 5);
    assert_eq!(
        json[0]["sha256"],
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    // O Android lê este manifesto em /api/manifest.
    assert!(json[0]["mtime"].as_f64().unwrap() > 0.0);
}
