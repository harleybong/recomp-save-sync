//! Recursos do executavel Windows: manifesto de controles comuns
//! versao 6, sem o qual o GPUI nem abre (TaskDialogIndirect so
//! existe no comctl32 v6), icone de cartucho e VERSIONINFO 4.0.0.
//! Rota provada do Perin: no MSVC o manifesto vai pelo link.exe e
//! o recurso leva so icone e VERSIONINFO, porque manifesto no .rc
//! colide com o do link (CVT1100). No MinGW, o windres compila o
//! manifest.rc inteiro. A decisao e pelo alvo, nao pela maquina
//! que compila, para compilar do Linux para o Windows funcionar.

fn versioninfo_rc() -> String {
    let versao = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "4.0.0".into());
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

const ICONE_B64: &str = concat!(
    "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",
    "tKtCMFkEphrMvy4IgIXP3i4KgQCcsXHxW/jMZnMIJorANAMZYzzZ4v/1lz9/+PW//v5j+5g8vse/4PFXi8DcnwJ8g2d+Zrba/Jwn",
    "ABue/Vc7uDRtmqeTfDQ4TwCAFzdHADz7czCr7ALmCACwiyUC4NmfFa0wb5cIAPA89g/AmddBK1QUvufs/N35fYD9AwDsRgAgTAAg",
    "TAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgTAAgbP+bE7ggCAd39mYhO94kxA4AwgQAwgQAwgQAwgQAwgQAwgQA",
    "wgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwn7eewAz+Pj67d5DYCdvPn3Yewi7SgfAwuc0B6ohSAbAwudr1RDk3gOw",
    "+PmR2vxIBaB2crlOaZ5kAlA6qTxeZb5kAgA8lAhApeY8rcK8SX4K8E3vzty+ieP53W3nDr8D2FRxi79pw3k/+i7g8AE4y+Jvi59/",
    "AYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAw1wR8aXtch+4xV71ZbbxcxA4AwgQAwgQA",
    "wgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwlwTsGCP6/qxBDsACBMACBMACBMACBMACBMA",
    "CBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACBMACHNjkJf27v3jfn6Fm3w89m/kxdgB",
    "QJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJgAQJjrAazm0v+1f4rrB/j//sOyA4AwAYAwAYAwAYAwAYAw",
    "AYAwAYAwAYAwAYAwAYAwAYAwAYAwAYAwAVjhbrs8n/j5P3wA3nz6cP6b4pMga8N53zR/FuZ6ACci8H2OzWEdfgcwxvErzvMozJtE",
    "AIBvywSgUHOeTmW+ZAIwRuek8jileZIKwBitk8vlavMj+SnA6SR/fP1255Ewi9rCP0kG4EQIqC78k3QATuqTgK7cewDAfwQAwgQA",
    "wgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwgQAwlwW/Iy7u/ePfozb2+tvr+33",
    "7/v7j84OAMIEAMIEAMIEAMIEAMIEAMIEAMIEAMIEAMIEAMIEAMIEAML2D8Crm5sfffkp/hkE9nJ2/p6Z/89t/wAAu1kiAHYBrGiF",
    "ebtEAIDnsevrjy98vr8/9y0u7MAqNj377/z6fww7AEibJwAbarjCaypY5dl/jJkCsJEIMLPV5udcAdhYxdUOMg2b5+Ukz/5jzPQm",
    "4P9teEPwxBuD7O2iJ6SJFv8YBwjAiRDw0q7aiQrARldEYAwh4Pld/RJ0ssU/xswBGOPqCMB0Jlz8Y8z2JuDXJj1ocJGJ5/HcARhj",
    "6oMHZ00+f6ce3ANeErCKyRf+yfw7gP9b5KASt9A8XWagD9gNMJuFFv7JcgN+QAjY24IL/2TZgX+XIPDcFl7wAAAAAAAAAAAAAAAA",
    "AADAMv4BZ/IKU0aNypUAAAAASUVORK5CYII=",
);

fn garantir_icone() {
    let raiz = std::env::current_dir().expect("pasta do projeto");
    let destino = raiz.join("assets").join("icon.ico");
    if destino.exists() {
        return;
    }
    // O icone binario nao sobe pelo conector; gera a partir do embutido.
    let mut bytes = Vec::new();
    let limpo: Vec<u8> = ICONE_B64
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let valor = |b: u8| -> u32 {
        match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => 0,
        }
    };
    for grupo in limpo.chunks(4) {
        let mut n: u32 = 0;
        for i in 0..4 {
            n = (n << 6) | valor(*grupo.get(i).unwrap_or(&b'='));
        }
        bytes.push((n >> 16) as u8);
        if grupo.get(2) != Some(&b'=') {
            bytes.push((n >> 8) as u8);
        }
        if grupo.get(3) != Some(&b'=') {
            bytes.push(n as u8);
        }
    }
    std::fs::create_dir_all(destino.parent().unwrap()).expect("criar assets");
    std::fs::write(&destino, bytes).expect("gerar icon.ico");
}

fn main() {
    garantir_icone();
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
