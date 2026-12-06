# Recomp Save Sync - build-installer.ps1
# Gera o instalador Windows (Setup.exe) NO PC DO HARLEY.
# Uso: clique duas vezes em build-installer.bat, ou rode este .ps1
# com o botao direito > Executar com o PowerShell.
#
# SEGURANCA AO RECONSTRUIR (1.0) - correr este script de novo NAO
# apaga nada do utilizador:
#   - Os dados do Harley (config.json com o token/jogos/pastas/sync
#     diario/arranque automatico, store/ com os saves sincronizados e
#     os marcadores do sync inicial, save-backups/) vivem em
#     %APPDATA%\Recomp Save Sync (1.0.1 - antes viviam na pasta de
#     instalacao, que nao e gravavel em Program Files) e este script
#     NUNCA toca nessa pasta. Ele so mexe
#     na pasta do CODIGO-FONTE (onde esta este .ps1): gera dist\ e
#     build\ com o PyInstaller (--noconfirm apaga e recria SO essas
#     duas pastas de artefactos) e installer-output\ com o Setup.exe.
#   - Se esta pasta de codigo-fonte tambem tiver um config.json /
#     store/ / save-backups/ (porque alguem correu `python app.py`
#     aqui), ficam intactos: o script nao tem nenhum Remove-Item
#     fora de dist\ e build\.
#   - A preservacao na ATUALIZACAO e garantida pelo instalador
#     (installer\Recomp-Save-Sync.iss): [Files] nunca toca no
#     config.json real, [InstallDelete] so remove o .exe antigo, e
#     ha um backup automatico config.json.bak.<data-hora> (no AppData)
#     antes de instalar. Ver README.md ("Atualizar sem perder nada").
#
# Passos:
#   1. Confere Python 3.12+ (se faltar, mostra o link e para).
#   2. Instala PyInstaller (+ psutil) com o pip.
#   3. Gera dist\Recomp-Save-Sync.exe (ou reaproveita, /rebuild forca).
#   4. Confere o Inno Setup e compila installer\Recomp-Save-Sync.iss.
#      Se nao houver Inno Setup, para sem erro: o .exe ja fica pronto.
#
$ErrorActionPreference = 'Stop'
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

Write-Host '============================================================'
Write-Host ' Recomp Save Sync - gerando o instalador Windows'
Write-Host '============================================================'
Write-Host ''
Write-Host 'Os seus dados (config.json, store/, save-backups/) vivem em'
Write-Host '%APPDATA%\Recomp Save Sync e NAO sao tocados por este script:'
Write-Host 'ele so gera dist\ e installer-output\ nesta pasta de codigo-fonte.'
Write-Host ''

# ---------- 1. Python 3.12+ ----------
$PyCmd = $null
$PyArgs = @()
foreach ($cmd in @('py','python')) {
  try {
    $v = & $cmd -3 --version 2>$null
    if ($LASTEXITCODE -eq 0) { $PyCmd = $cmd; $PyArgs = @('-3'); break }
  } catch {}
  try {
    $v = & $cmd --version 2>$null
    if ($LASTEXITCODE -eq 0) { $PyCmd = $cmd; $PyArgs = @(); break }
  } catch {}
}
if (-not $PyCmd) {
  Write-Host '[ERRO] Python nao encontrado.'
  Write-Host ''
  Write-Host 'Instale o Python 3.12 ou mais novo em:'
  Write-Host '  https://www.python.org/downloads/windows/'
  Write-Host 'Marque "Add Python to PATH" durante a instalacao e rode de novo.'
  Read-Host 'Pressione Enter para sair'
  exit 1
}
Write-Host '[1/4] Python encontrado:'
& $PyCmd @PyArgs --version
$ver = & $PyCmd @PyArgs -c 'import sys; print(sys.version_info[0]*100 + sys.version_info[1])'
if ([int]$ver -lt 312) {
  Write-Host '[ERRO] Precisa do Python 3.12 ou mais novo.'
  Write-Host 'Baixe em: https://www.python.org/downloads/windows/'
  Read-Host 'Pressione Enter para sair'
  exit 1
}
Write-Host ''

# ---------- 2. PyInstaller ----------
Write-Host '[2/4] Instalando o PyInstaller (e o psutil, opcional)...'
& $PyCmd @PyArgs -m pip install --upgrade pyinstaller psutil pystray pillow
if ($LASTEXITCODE -ne 0) {
  Write-Host '[ERRO] O pip falhou ao instalar o PyInstaller.'
  Write-Host 'Confira a internet e rode de novo.'
  Read-Host 'Pressione Enter para sair'
  exit 1
}
Write-Host ''

# ---------- 3. Gerar o .exe ----------
$rebuild = $args -contains '/rebuild'
$exe = Join-Path $ScriptDir 'dist\Recomp-Save-Sync.exe'
if (-not $rebuild -and (Test-Path $exe)) {
  Write-Host '[3/4] .exe ja existe em dist\Recomp-Save-Sync.exe - reaproveitando.'
  Write-Host '      Para forcar uma nova geracao, rode: build-installer.bat /rebuild'
  Write-Host ''
} else {
  Write-Host '[3/4] Gerando o .exe com o PyInstaller (pode levar alguns minutos)...'
  & $PyCmd @PyArgs -m PyInstaller Recomp-Save-Sync.spec --noconfirm
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path $exe)) {
    Write-Host '[ERRO] O PyInstaller falhou. Veja a mensagem acima.'
    Read-Host 'Pressione Enter para sair'
    exit 1
  }
  Write-Host ".exe gerado: dist\Recomp-Save-Sync.exe"
  Write-Host ''
}

# ---------- 4. Inno Setup ----------
$iscc = $null
try { $c = Get-Command ISCC.exe -ErrorAction Stop; $iscc = $c.Source } catch {}
if (-not $iscc) {
  foreach ($p in @("$env:ProgramFiles(x86)\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe")) {
    if (Test-Path $p) { $iscc = $p; break }
  }
}
if (-not $iscc) {
  Write-Host '[AVISO] Inno Setup nao encontrado.'
  Write-Host ''
  Write-Host 'O .exe ja esta pronto em dist\Recomp-Save-Sync.exe e da para usar direto.'
  Write-Host 'Para gerar o instalador (Setup.exe), instale o Inno Setup em:'
  Write-Host '  https://jrsoftware.org/isdl.php'
  Write-Host 'Depois rode este arquivo de novo - ele reaproveita o .exe e so compila o instalador.'
  Read-Host 'Pressione Enter para sair'
  exit 0
}
Write-Host '[4/4] Compilando o instalador com o Inno Setup...'
& $iscc 'installer\Recomp-Save-Sync.iss'
if ($LASTEXITCODE -ne 0) {
  Write-Host '[ERRO] O Inno Setup falhou. Veja a mensagem acima.'
  Read-Host 'Pressione Enter para sair'
  exit 1
}
Write-Host ''
Write-Host '============================================================'
Write-Host ' PRONTO!'
Write-Host ' Instalador: installer-output\Recomp-Save-Sync-Setup-1.1.2.exe'
Write-Host ' Clique duas vezes nele para instalar (Menu Iniciar + atalho).'
Write-Host ' Na primeira execucao, libere o acesso na rede PRIVADA quando'
Write-Host ' o Windows perguntar (portas 8765 TCP e 8766 UDP).'
Write-Host '============================================================'
