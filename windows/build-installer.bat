@echo off
REM Recomp Save Sync - gerador do instalador Windows
REM Clique duas vezes aqui. Ele chama o build-installer.ps1.
REM
REM SEGURO AO REPETIR (1.0): este script so gera o .exe e o instalador
REM na pasta do codigo-fonte (dist\, build\, installer-output\). Os
REM dados do utilizador (config.json, store/, save-backups/) vivem na
REM pasta de instalacao ({autopf}\Recomp Save Sync), NAO no AppData,
REM e nunca sao tocados aqui nem pelo instalador ao atualizar - ver
REM README.md ("Atualizar sem perder nada").
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-installer.ps1"
if errorlevel 1 (
  echo.
  echo [ERRO] A geracao falhou. Veja a mensagem acima.
  pause
  exit /b 1
)
pause
exit /b 0
