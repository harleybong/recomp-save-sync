//! Recursos do executavel Windows: manifesto de controles comuns
//! versao 6, sem o qual o GPUI nem abre (TaskDialogIndirect so
//! existe no comctl32 v6), icone de cartucho e VERSIONINFO 3.0.0.
//! Rota provada do Perin: no MSVC o manifesto vai pelo link.exe e
//! o recurso leva so icone e VERSIONINFO, porque manifesto no .rc
//! colide com o do link (CVT1100). No MinGW, o windres compila o
//! manifest.rc inteiro. A decisao e pelo alvo, nao pela maquina
//! que compila, para compilar do Linux para o Windows funcionar.

fn versioninfo_rc() -> String {
    let versao = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "3.0.0".into());
    let mut partes = versao.split('.');
    let maior = partes.next().unwrap_or("3");
    let menor = partes.next().unwrap_or("0");
    let patch = partes.next().unwrap_or("0");
    format!(
        "1 VERSIONINFO\n\
         FILEVERSION {maior},{menor},{patch},0\n\
         PRODUCTVERSION {maior},{menor},{patch},0\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         BLOCK \"StringFileInfo\"\n\
         BEGIN\n\
         BLOCK \"040904b0\"\n\
         BEGIN\n\
         VALUE \"CompanyName\", \"Harley Nascimento\"\n\
         VALUE \"FileDescription\", \"Recomp Save Sync, saves de jogos recompilados entre PC e celular\"\n\
         VALUE \"FileVersion\", \"{versao}.0\"\n\
         VALUE \"InternalName\", \"recomp-sync\"\n\
         VALUE \"OriginalFilename\", \"recomp-sync.exe\"\n\
         VALUE \"ProductName\", \"Recomp Save Sync\"\n\
         VALUE \"ProductVersion\", \"{versao}.0\"\n\
         END\n\
         END\n\
         BLOCK \"VarFileInfo\"\n\
         BEGIN\n\
         VALUE \"Translation\", 0x409, 1200\n\
         END\n\
         END\n"
    )
}

fn achar_rc() -> Option<std::path::PathBuf> {
    if std::process::Command::new("rc.exe")
        .arg("/?")
        .output()
        .is_ok()
    {
        return Some("rc.exe".into());
    }
    let base = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidatos: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(versoes) = std::fs::read_dir(base) {
        for v in versoes.flatten() {
            let p = v.path().join(r"x64\rc.exe");
            if p.exists() {
                candidatos.push(p);
            }
        }
    }
    candidatos.sort();
    candidatos.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=manifest.xml");
    println!("cargo:rerun-if-changed=manifest.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let out_dir = std::path::Path::new(&out);
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let raiz = std::env::current_dir().expect("pasta do projeto");
        let manifesto = raiz.join("manifest.xml");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifesto.display()
        );
        let icone = raiz.join("assets").join("icon.ico");
        let rc_icon = out_dir.join("icone.rc");
        std::fs::write(
            &rc_icon,
            format!(
                "1 ICON \"{}\"\n{}",
                icone.display().to_string().replace('\\', "\\\\"),
                versioninfo_rc()
            ),
        )
        .expect("gerar rc so com icone");
        let res = format!("{out}/recursos.res");
        let rc = achar_rc().expect("rc.exe nao encontrado para embutir o icone");
        let s = std::process::Command::new(&rc)
            .args(["/nologo", &format!("/fo{res}"), &rc_icon.to_string_lossy()])
            .status()
            .expect("rodar o rc.exe");
        assert!(s.success(), "rc.exe falhou ao gerar os recursos");
        println!("cargo:rustc-link-arg={res}");
        return;
    }
    let obj = format!("{out}/recursos.o");
    let windres = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64") {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let status = std::process::Command::new(windres)
        .args(["manifest.rc", "-O", "coff", "-o", &obj])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={obj}");
        }
        _ => {
            let res = format!("{out}/recursos.res");
            let rc = achar_rc()
                .expect("windres e rc.exe nao encontrados para embutir manifesto e icone");
            let s = std::process::Command::new(&rc)
                .args(["/nologo", &format!("/fo{res}"), "manifest.rc"])
                .status()
                .expect("rodar o rc.exe");
            assert!(s.success(), "rc.exe falhou ao gerar os recursos");
            println!("cargo:rustc-link-arg={res}");
        }
    }
}
