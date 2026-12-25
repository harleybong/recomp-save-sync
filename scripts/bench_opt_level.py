#!/usr/bin/env python3
"""Mede opt-level 3 contra "s" no nucleo Android.

Compila a biblioteca e o exemplo bench_core com cada opt-level, em
pastas target separadas, e compara tamanho do .so e tempo de hash,
parse de manifesto e glob. As corridas alternam entre os dois
binarios (9 voltas, ordem invertida a cada volta) e o relatorio traz
minimo e mediana, porque a maquina pode estar ocupada com outras
compilacoes. Nao altera o Cargo.toml: o opt-level entra por variavel
de ambiente do cargo.
Uso: python3 scripts/bench_opt_level.py
"""
import os
import pathlib
import statistics
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RUST = ROOT / "rust"
VOLTAS = 9


def compilar(opt):
    env = dict(os.environ)
    env["PATH"] = str(pathlib.Path.home() / ".cargo" / "bin") + os.pathsep + env["PATH"]
    env["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = opt
    target = pathlib.Path(f"/tmp/recomp-bench-opt-{opt}")
    env["CARGO_TARGET_DIR"] = str(target)
    cmd = ["cargo", "build", "--release", "--offline", "-p", "recomp-sync-android",
           "--lib", "--example", "bench_core"]
    print("+", " ".join(cmd), f"(opt-level={opt})", flush=True)
    subprocess.run(cmd, cwd=RUST, env=env, check=True)
    return target / "release"


def correr(bench):
    saida = subprocess.run(
        [str(bench)], capture_output=True, text=True, check=True
    ).stdout
    tempos = {}
    for linha in saida.splitlines():
        chave, _, resto = linha.partition("=")
        if chave in ("hash_ms", "parse_ms", "glob_ms"):
            tempos[chave] = float(resto.split()[0])
    return tempos


def main():
    pastas = {opt: compilar(opt) for opt in ("3", "s")}
    amostras = {opt: {"hash_ms": [], "parse_ms": [], "glob_ms": []} for opt in pastas}
    for volta in range(VOLTAS):
        ordem = ("3", "s") if volta % 2 == 0 else ("s", "3")
        for opt in ordem:
            tempos = correr(pastas[opt] / "examples" / "bench_core")
            for chave, valor in tempos.items():
                amostras[opt][chave].append(valor)
    print()
    print(f"{'':16} {'opt 3':>14} {'opt s':>14} {'diferenca':>12}")
    for chave, arquivo in (("so_bytes", "librecompsavesync.so"),
                           ("bench_bytes", "examples/bench_core")):
        a = (pastas["3"] / arquivo).stat().st_size
        b = (pastas["s"] / arquivo).stat().st_size
        print(f"{chave:16} {a:14.2f} {b:14.2f} {(b - a) / a * 100:+11.2f}%")
    for chave in ("hash_ms", "parse_ms", "glob_ms"):
        for rotulo, funcao in (("min", min), ("mediana", statistics.median)):
            a = funcao(amostras["3"][chave])
            b = funcao(amostras["s"][chave])
            nome = f"{chave}_{rotulo}"
            print(f"{nome:16} {a:14.2f} {b:14.2f} {(b - a) / a * 100:+11.2f}%")
    return 0


if __name__ == "__main__":
    sys.exit(main())
