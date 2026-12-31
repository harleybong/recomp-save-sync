; Inno Setup - Recomp Save Sync 4.1.0 (Windows, Rust)
;
; Compilar no GitHub Actions (workflow .github/workflows/rust.yml,
; job build-windows): depois do `cargo build --release -p recomp-sync`,
; o job instala o Inno Setup e corre
;   ISCC.exe rust/installer/Recomp-Save-Sync.iss
; O instalador sai em rust/installer-output\Recomp-Save-Sync-Setup-4.1.0.exe
; e é publicado como artefato (recomp-sync-windows-setup).
; Localmente, com o Inno Setup instalado e o .exe já gerado:
;   ISCC.exe rust\installer\Recomp-Save-Sync.iss
;
; O instalador NÃO abre portas no firewall sozinho. Na primeira vez que
; o app rodar, o Windows pode perguntar se libera o acesso na rede
; privada - aceite (o celular precisa alcançar o PC nas portas
; 8765 TCP e 8766 UDP). Ver pos-instalacao.txt.
;
; ONDE VIVEM OS DADOS (igual à 1.1.x):
; os dados graváveis (config.json, store/, save-backups/) vivem em
; %APPDATA%\Recomp Save Sync
; (ex.: C:\Users\Harley\AppData\Roaming\Recomp Save Sync), NUNCA
; em Program Files - um utilizador normal não pode escrever em
; C:\Program Files\. A pasta de instalação
; ({autopf}\Recomp Save Sync) é SÓ DE LEITURA (.exe + README).
; O instalador NUNCA toca no AppData, exceto o backup de precaução
; do config.json em [Code] abaixo - e, na opção "instalação limpa",
; a remoção do config.json (ver a página de escolha abaixo).
; O .exe do Rust é autónomo: a base de recomps (~818 jogos) vai
; embutida no binário (include_str!), por isso não há ficheiros de
; dados para instalar ao lado do .exe.
;
; Na desinstalação, o .exe e os atalhos são removidos, mas os dados em
; %APPDATA%\Recomp Save Sync são MANTIDOS de propósito - são os seus
; saves e backups. Apague essa pasta manualmente se quiser remover tudo.
; A entrada de arranque automático ([Registry] abaixo) também é
; removida na desinstalação (uninsdeletevalue).
;
; ATUALIZAR SEM PERDER NADA - o instalador foi feito para se poder
; correr por cima da instalação antiga sem apagar nada do utilizador:
;   - config.json (token, jogos, pastas, sync diário, arranque
;     automático), store/ (saves sincronizados, incluindo os
;     marcadores do sync inicial em store/.initial/) e save-backups/
;     NUNCA são apagados nem substituídos por este instalador - vivem
;     no AppData, fora do alcance do instalador. Exceção: a opção
;     "instalação limpa" da página de escolha apaga o config.json
;     (e só ele), depois de fazer o backup de precaução.
;   - [Files] só instala o .exe e o README. Não há nenhuma entrada
;     de [Files] a apontar para config.json, store/ ou save-backups/.
;   - [InstallDelete] só remove o .exe ANTIGO (para não ficar um
;     executável velho se a instalação falhar a meio) - nunca config,
;     store ou backups.
;   - Antes de instalar, o [Code] abaixo faz um backup do config.json
;     existente (no AppData) para config.json.bak.<data-hora> na
;     mesma pasta, por precaução.
;   - NÃO há secção [UninstallDelete]: o desinstalador remove só os
;     ficheiros que o instalador instalou (.exe, README, atalhos).
;     O que o app criou a correr (config.json, store/,
;     save-backups/, config.json.bak.*) fica.
;   - MIGRAÇÃO da 1.1.x: o AppId é o MESMO da 1.1.x, por isso instalar
;     a 2.0 por cima da 1.1.x é uma atualização normal (e a versão
;     4.1.0 é maior que qualquer 1.1.x, por isso o bloqueio de
;     downgrade não dispara). Os dados no AppData são os mesmos e o
;     app Rust lê-os no mesmo formato - ver
;     rust/recomp-sync/src/paths.rs (migrate_legacy_data).
;
; VERSÃO JÁ INSTALADA - PÁGINA DE ESCOLHA - quando o app JÁ está
; instalado neste PC, o instalador mostra uma página de escolha com
; 4 opções (botões de rádio), logo a seguir às Boas-vindas:
;   (a) Remover a versão atual - corre o desinstalador existente
;       (silencioso) e termina o setup sem instalar nada. Os dados
;       em %APPDATA%\Recomp Save Sync (config, saves, backups)
;       NÃO são apagados na desinstalação - ver acima.
;   (b) Instalar a nova versão mantendo as configurações - o
;       comportamento de atualização de sempre: instala a 4.1.0 na
;       mesma pasta, config.json preservado (com o backup de
;       precaução config.json.bak.<data-hora>).
;   (c) Instalação limpa - instala a 4.1.0 do zero e APAGA o
;       config.json (configuração e lista de jogos). Os saves em
;       store/ e os backups (save-backups/ e os config.json.bak.*)
;       são MANTIDOS. Como o config.json guarda o token, depois de
;       uma instalação limpa é preciso emparelhar o celular outra
;       vez. Antes de apagar, o backup de precaução continua a ser
;       feito - a configuração antiga fica guardada num
;       config.json.bak.<data-hora>.
;   (d) Reparar a instalação atual - reinstala os ficheiros da
;       4.1.0 por cima da instalação atual, mantendo o config.json.
;       Serve para quando o app não abre ou faltam ficheiros, e
;       funciona mesmo que a versão instalada já seja a 4.1.0 (o
;       bloqueio de downgrade não impede o reparo da mesma versão).
;   - Deteção: a chave de desinstalação do AppId (registo) + o
;     .exe na pasta instalada (InstallLocation). Se o registo existir
;     mas a pasta/.exe tiverem sido apagados à mão, trata-se como
;     instalação nova (o utilizador volta a escolher a pasta) e a
;     página de escolha não aparece.
;   - Se a versão instalada for MAIS RECENTE que a do instalador,
;     o instalador recusa-se a continuar (não faz downgrade
;     silencioso) e diz para desinstalar primeiro - como antes, a
;     página de escolha nem chega a aparecer nesse caso (o reparo
;     com um instalador mais antigo substituiria ficheiros mais
;     recentes por ficheiros mais antigos).
;   - Nas três opções de instalação (b, c, d), o assistente SALTA
;     as páginas de pasta de instalação (wpSelectDir), de tarefas
;     (wpSelectTasks) e de grupo (wpSelectProgramGroup) - {app} é a
;     pasta anterior (UsePreviousAppDir=yes). Ficam Boas-vindas,
;     Escolha, Pronto e Instalação.
;   - Instalação silenciosa (/SILENT ou /VERYSILENT): a página não
;     aparece e vale a opção (b) - atualizar mantendo as
;     configurações, como sempre.
;   - O app em execução é detetado pelo mutex de instância única
;     (AppMutex=RecompSaveSyncSingleInstance, ver
;     rust/recomp-sync/src/single_instance.rs) e pelo Restart Manager
;     (CloseApplications=yes): o instalador pede para fechar o app
;     antes de substituir o .exe, em vez de falhar ou exigir reboot.
;   - Tudo o que vale para "atualizar sem perder nada" acima
;     continua: os dados em %APPDATA% nunca são tocados (exceto o
;     config.json na opção (c), depois do backup), e o backup
;     config.json.bak.<data-hora> continua a ser feito antes de
;     instalar.
;   - Sem instalação anterior, o instalador comporta-se como sempre:
;     instalação nova completa (pasta à escolha, tarefas, atalhos) e
;     a página de escolha não aparece.
;
; ARRANQUE COM O WINDOWS - a 1.1.x não tinha esta opção no
; instalador; a 2.0 tem (tarefa "autostart", desmarcada por
; omissão). Escreve o MESMO valor que o app usa nas Configurações
; ("Iniciar com o Windows"): HKCU\...\Run, valor "RecompSaveSync",
; comando "<pasta>\recomp-sync.exe" --tray - ver
; rust/recomp-sync/src/autostart.rs. Como é o mesmo valor, a
; caixa nas Configurações lê-o e mostra o estado certo, e
; desmarcá-la lá apaga a entrada criada aqui.

#define MyAppName "Recomp Save Sync"
#define MyAppVersion "4.1.0"
#define MyAppPublisher "Recomp Save Sync"
#define MyAppExeName "recomp-sync.exe"

[Setup]
AppId={{EC050B95-FD92-4BE0-9AF8-AEC28832A100}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Recomp Save Sync
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; Atualização: a pasta da instalação anterior é sempre
; reutilizada - ver ShouldSkipPage em [Code]. Numa instalação nova,
; DefaultDirName acima continua a valer.
UsePreviousAppDir=yes
; O app em execução é detetado pelo mutex de instância única (ver
; rust/recomp-sync/src/single_instance.rs) e pelo Restart Manager: o
; instalador pede para fechar o app antes de substituir o .exe, em
; vez de falhar ou exigir reboot a meio de uma atualização.
AppMutex=RecompSaveSyncSingleInstance
CloseApplications=yes
ArchitecturesInstallIn64BitMode=x64compatible
; Escopo escolhido na instalacao nova, nos tres idiomas: so o
; usuario atual (sem administrador, pasta no perfil, atalhos e
; desinstalador do usuario) ou todos os usuarios (administrador,
; Program Files, atalhos e desinstalador de todos). O dialogo do
; Inno pergunta; /ALLUSERS e /CURRENTUSER valem na linha de
; comando para a atualizacao dentro do app respeitar o escopo ja
; instalado. Atualizacao reutiliza escopo, pasta, grupo e tarefas
; anteriores, sem trocar de escopo em silencio nem duplicar.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
UsePreviousPrivileges=yes
UsePreviousGroup=yes
UsePreviousTasks=yes
OutputDir=installer-output
OutputBaseFilename=Recomp-Save-Sync-Setup-{#MyAppVersion}
SetupIconFile=
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
InfoAfterFile=installer\pos-instalacao.txt
; Caminhos relativos no script ([Files], InfoAfterFile) são relativos
; ao SourceDir. O .iss vive em installer\, mas o .exe vive em
; target\release\ e o README na pasta rust\ - por isso o SourceDir
; é a pasta acima da do script (pasta rust\).
SourceDir={#SourcePath}\..

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"; InfoAfterFile: "installer\pos-instalacao-en.txt"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"; InfoAfterFile: "installer\pos-instalacao-es.txt"

[Messages]
english.PrivilegesRequiredOverrideTitle=Select Setup Install Mode
english.PrivilegesRequiredOverrideInstruction=Select install mode
english.PrivilegesRequiredOverrideText1=%1 can be installed for all users (requires administrative privileges), or for the current user only.
english.PrivilegesRequiredOverrideText2=%1 can be installed for the current user only, or for all users (requires administrative privileges).
english.PrivilegesRequiredOverrideAllUsers=Install for &all users
english.PrivilegesRequiredOverrideAllUsersRecommended=Install for &all users (recommended)
english.PrivilegesRequiredOverrideCurrentUser=Install for the &current user only
english.PrivilegesRequiredOverrideCurrentUserRecommended=Install for the &current user only (recommended)
brazilianportuguese.PrivilegesRequiredOverrideTitle=Selecionar o modo de instalação
brazilianportuguese.PrivilegesRequiredOverrideInstruction=Selecione o modo de instalação
brazilianportuguese.PrivilegesRequiredOverrideText1=%1 pode ser instalado para todos os usuários (requer privilégios de administrador) ou só para o usuário atual.
brazilianportuguese.PrivilegesRequiredOverrideText2=%1 pode ser instalado só para o usuário atual ou para todos os usuários (requer privilégios de administrador).
brazilianportuguese.PrivilegesRequiredOverrideAllUsers=Instalar para &todos os usuários
brazilianportuguese.PrivilegesRequiredOverrideAllUsersRecommended=Instalar para &todos os usuários (recomendado)
brazilianportuguese.PrivilegesRequiredOverrideCurrentUser=Instalar só para o usuário &atual
brazilianportuguese.PrivilegesRequiredOverrideCurrentUserRecommended=Instalar só para o usuário &atual (recomendado)
spanish.PrivilegesRequiredOverrideTitle=Seleccionar el modo de instalación
spanish.PrivilegesRequiredOverrideInstruction=Seleccione el modo de instalación
spanish.PrivilegesRequiredOverrideText1=%1 puede instalarse para todos los usuarios (requiere privilegios de administrador) o solo para el usuario actual.
spanish.PrivilegesRequiredOverrideText2=%1 puede instalarse solo para el usuario actual o para todos los usuarios (requiere privilegios de administrador).
spanish.PrivilegesRequiredOverrideAllUsers=Instalar para &todos los usuarios
spanish.PrivilegesRequiredOverrideAllUsersRecommended=Instalar para &todos los usuarios (recomendado)
spanish.PrivilegesRequiredOverrideCurrentUser=Instalar solo para el usuario &actual
spanish.PrivilegesRequiredOverrideCurrentUserRecommended=Instalar solo para el usuario &actual (recomendado)

[CustomMessages]
brazilianportuguese.AutostartTask=Iniciar junto com o Windows (escondido na bandeja)
english.AutostartTask=Start with Windows (hidden in the tray)
spanish.AutostartTask=Iniciar con Windows (oculto en la bandeja)
brazilianportuguese.ChoiceTitle=Já existe uma versão instalada
english.ChoiceTitle=A version is already installed
spanish.ChoiceTitle=Ya hay una versión instalada
brazilianportuguese.ChoiceSub=Escolha o que fazer com a instalação atual do Recomp Save Sync.
english.ChoiceSub=Choose what to do with the current Recomp Save Sync installation.
spanish.ChoiceSub=Elige qué hacer con la instalación actual de Recomp Save Sync.
brazilianportuguese.ChoiceIntro=Foi encontrada a versão %1 do Recomp Save Sync neste PC.%nEscolha o que fazer com ela:
english.ChoiceIntro=Recomp Save Sync version %1 was found on this PC.%nChoose what to do with it:
spanish.ChoiceIntro=Se encontró la versión %1 de Recomp Save Sync en este PC.%nElige qué hacer con ella:
brazilianportuguese.RemoveCaption=Remover a versão atual
english.RemoveCaption=Remove the current version
spanish.RemoveCaption=Quitar la versión actual
brazilianportuguese.RemoveDesc=Desinstala o Recomp Save Sync e termina o instalador sem instalar nada. Os saves e os backups em %APPDATA% não são apagados.
english.RemoveDesc=Uninstalls Recomp Save Sync and ends setup without installing anything. Saves and backups in %APPDATA% are not deleted.
spanish.RemoveDesc=Desinstala Recomp Save Sync y termina el instalador sin instalar nada. Los saves y las copias en %APPDATA% no se borran.
brazilianportuguese.KeepCaption=Instalar a versão %1 mantendo as configurações
english.KeepCaption=Install version %1 keeping settings
spanish.KeepCaption=Instalar la versión %1 manteniendo la configuración
brazilianportuguese.KeepDesc=Instala a versão %1 na mesma pasta e no mesmo escopo. A configuração, os jogos, os saves e os backups ficam como estão.
english.KeepDesc=Installs version %1 in the same folder and the same scope. Settings, games, saves and backups stay as they are.
spanish.KeepDesc=Instala la versión %1 en la misma carpeta y el mismo ámbito. La configuración, los juegos, los saves y las copias quedan como están.
brazilianportuguese.CleanCaption=Instalação limpa (sem manter as configurações)
english.CleanCaption=Clean install (do not keep settings)
spanish.CleanCaption=Instalación limpia (sin mantener la configuración)
brazilianportuguese.CleanDesc=Instala a versão %1 do zero e apaga o config.json (configuração e lista de jogos). Os saves e os backups são MANTIDOS. Depois será preciso emparelhar o celular outra vez.
english.CleanDesc=Installs version %1 from scratch and deletes config.json (settings and game list). Saves and backups are KEPT. You will need to pair the phone again afterwards.
spanish.CleanDesc=Instala la versión %1 desde cero y borra config.json (configuración y lista de juegos). Los saves y las copias se MANTIENEN. Después habrá que emparejar el teléfono otra vez.
brazilianportuguese.RepairCaption=Reparar a instalação atual
english.RepairCaption=Repair the current installation
spanish.RepairCaption=Reparar la instalación actual
brazilianportuguese.RepairDesc=Reinstala os ficheiros da versão %1 por cima da instalação atual, mantendo a configuração e o escopo.
english.RepairDesc=Reinstalls the version %1 files over the current installation, keeping settings and scope.
spanish.RepairDesc=Reinstala los archivos de la versión %1 sobre la instalación actual, manteniendo la configuración y el ámbito.
brazilianportuguese.WelcomeTitle=Já existe uma versão instalada
english.WelcomeTitle=A version is already installed
spanish.WelcomeTitle=Ya hay una versión instalada
brazilianportuguese.WelcomeBody=Já existe uma instalação do Recomp Save Sync %1 neste PC.%n%nNa próxima página, escolha o que fazer com ela: remover, atualizar mantendo as configurações, fazer uma instalação limpa ou reparar. A atualização mantém a pasta e o escopo já instalados.%n%nOs saves sincronizados e os backups em %%APPDATA%%\Recomp Save Sync nunca são apagados por este instalador.
english.WelcomeBody=Recomp Save Sync %1 is already installed on this PC.%n%nOn the next page, choose what to do with it: remove, update keeping settings, clean install or repair. Updating keeps the installed folder and scope.%n%nSynced saves and backups in %%APPDATA%%\Recomp Save Sync are never deleted by this installer.
spanish.WelcomeBody=Ya hay una instalación de Recomp Save Sync %1 en este PC.%n%nEn la página siguiente, elige qué hacer con ella: quitar, actualizar manteniendo la configuración, instalación limpia o reparar. La actualización mantiene la carpeta y el ámbito ya instalados.%n%nLos saves sincronizados y las copias en %%APPDATA%%\Recomp Save Sync nunca se borran con este instalador.
brazilianportuguese.Downgrade=A versão %1 do Recomp Save Sync já está instalada e é mais recente que este instalador (%2).%n%nPara voltar a uma versão anterior, desinstale primeiro a versão atual.
english.Downgrade=Recomp Save Sync %1 is already installed and is newer than this installer (%2).%n%nTo go back to an older version, uninstall the current version first.
spanish.Downgrade=Recomp Save Sync %1 ya está instalado y es más reciente que este instalador (%2).%n%nPara volver a una versión anterior, desinstala primero la versión actual.
brazilianportuguese.NoUninstaller=Não encontrei o desinstalador da versão atual (%1).%nEscolha outra opção ou remova a versão atual nas Configurações do Windows.
english.NoUninstaller=Could not find the current version uninstaller (%1).%nChoose another option or remove the current version in Windows Settings.
spanish.NoUninstaller=No se encontró el desinstalador de la versión actual (%1).%nElige otra opción o quita la versión actual en la Configuración de Windows.
brazilianportuguese.RemoveFailed=Não consegui remover a versão atual.%nEscolha outra opção ou remova a versão atual nas Configurações do Windows.
english.RemoveFailed=Could not remove the current version.%nChoose another option or remove the current version in Windows Settings.
spanish.RemoveFailed=No se pudo quitar la versión actual.%nElige otra opción o quita la versión actual en la Configuración de Windows.
brazilianportuguese.Removed=A versão %1 do Recomp Save Sync foi removida deste PC.%nO instalador vai fechar sem instalar nada.
english.Removed=Recomp Save Sync %1 was removed from this PC.%nSetup will close without installing anything.
spanish.Removed=Recomp Save Sync %1 se quitó de este PC.%nEl instalador se cerrará sin instalar nada.

brazilianportuguese.ScopeSwitchBlocked=O Recomp Save Sync já está instalado no outro escopo (usuário atual ou todos os usuários). A atualização mantém o escopo já instalado; para trocar, desinstale a cópia existente primeiro. Suas configurações e saves são mantidos.
english.ScopeSwitchBlocked=Recomp Save Sync is already installed in the other scope (current user or all users). Updating keeps the installed scope; to switch, uninstall the existing copy first. Your settings and saves are kept.
spanish.ScopeSwitchBlocked=Recomp Save Sync ya está instalado en el otro ámbito (usuario actual o todos los usuarios). La actualización mantiene el ámbito ya instalado; para cambiar, desinstala primero la copia existente. Tu configuración y tus saves se conservan.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "{cm:AutostartTask}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; O .exe é gerado pelo `cargo build --release -p recomp-sync` (no CI,
; job build-windows) antes de compilar este script. Não inclua nada
; daqui que seja criado em tempo de execução (config.json, store/,
; save-backups/) - esses ficam no AppData e NÃO são apagados na
; desinstalação.
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; Apagar SÓ o .exe antigo antes de instalar o novo - nunca config.json,
; store/ ou save-backups/ (nem os backups config.json.bak.*). Sem
; isto, um .exe velho podia sobreviver a uma atualização falhada;
; com isto, o .exe novo é sempre o que fica.
Type: files; Name: "{app}\{#MyAppExeName}"

[Registry]
; Arranque com o Windows (tarefa "autostart"): o MESMO valor que o app
; escreve nas Configurações - ver rust/recomp-sync/src/autostart.rs
; (APP_NAME = "RecompSaveSync", comando com --tray para arrancar
; escondido na bandeja). Apagado na desinstalação.
; HKA segue o escopo: HKLM em todos os usuarios, HKCU so neste
; usuario. O app le os dois e escreve o dele em HKCU.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "RecompSaveSync"; ValueData: """{app}\{#MyAppExeName}"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

[Code]
// ------------------------------------------------------------------
// Versão já instalada - página de escolha (ver o cabeçalho).
// Deteção da instalação existente: chave de desinstalação do AppId
// (registo) + .exe na pasta instalada. Sem instalação anterior, o
// assistente corre completo, como uma instalação nova, e a página
// de escolha não aparece (ver ShouldSkipPage).
// ------------------------------------------------------------------
const
  AppGuid = '{EC050B95-FD92-4BE0-9AF8-AEC28832A100}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + AppGuid + '_is1';
  // Opções da página de escolha (valor de InstallChoice).
  ChoiceRemove = 0;
  ChoiceKeep = 1;
  ChoiceClean = 2;
  ChoiceRepair = 3;

var
  // True quando já existe uma instalação válida neste PC (registo +
  // .exe na pasta); a versão instalada fica em InstalledVersion.
  IsUpdateMode: Boolean;
  InstalledVersion: String;
  // O que fazer com a instalação existente (página de escolha).
  // Omissão: ChoiceKeep - atualizar mantendo as configurações, que
  // é também o que vale numa instalação silenciosa (/SILENT ou
  // /VERYSILENT), onde a página nunca aparece.
  InstallChoice: Integer;
  // True quando a opção "Remover" já correu o desinstalador e o
  // setup está a sair - o fecho não mostra a pergunta "Sair do
  // instalador?" (ver CancelButtonClick).
  RemoveAndExit: Boolean;
  // Página de escolha e os seus controlos.
  ChoicePage: TWizardPage;
  RadioRemove, RadioKeep, RadioClean, RadioRepair: TRadioButton;
  DescRemove, DescKeep, DescClean, DescRepair: TLabel;

// Lê um valor da chave de desinstalação (HKLM 64 bits, HKLM 32 bits,
// HKCU - por esta ordem; a instalação é admin, por isso o normal é
// HKLM 64 bits).
function GetInstalledValue(const ValueName: String): String;
var
  Value: String;
begin
  Result := '';
  if RegQueryStringValue(HKLM64, UninstallKey, ValueName, Value) then
    Result := Value
  else if RegQueryStringValue(HKLM32, UninstallKey, ValueName, Value) then
    Result := Value
  else if RegQueryStringValue(HKCU, UninstallKey, ValueName, Value) then
    Result := Value;
end;

// Pasta da instalação anterior: InstallLocation primeiro; se faltar,
// tira-se do UninstallString ("<pasta>\unins000.exe", com aspas).
function GetInstalledDir(): String;
var
  Dir: String;
begin
  Result := '';
  Dir := GetInstalledValue('InstallLocation');
  if Dir <> '' then
  begin
    Result := Dir;
    Exit;
  end;
  Dir := GetInstalledValue('UninstallString');
  if (Length(Dir) >= 2) and (Dir[1] = '"') then
    Dir := Copy(Dir, 2, Length(Dir) - 2);
  if (Length(Dir) > 13) and (Copy(Dir, Length(Dir) - 12, 13) = '\unins000.exe') then
    Result := Copy(Dir, 1, Length(Dir) - 13);
end;

// Compara versões "1.0.2" / "v1.1.0" / "2.0.0": -1 se A < B, 0 se
// iguais, 1 se A > B. Partes em falta valem 0 ("1.1" = "1.1.0").
function VersionPart(var S: String): Integer;
var
  Dot: Integer;
  Part: String;
begin
  Dot := Pos('.', S);
  if Dot = 0 then
  begin
    Part := S;
    S := '';
  end
  else
  begin
    Part := Copy(S, 1, Dot - 1);
    Delete(S, 1, Dot);
  end;
  Result := StrToIntDef(Part, 0);
end;

function CompareVersions(A, B: String): Integer;
var
  RestA, RestB: String;
  PartA, PartB: Integer;
begin
  if (Length(A) > 0) and ((A[1] = 'v') or (A[1] = 'V')) then
    Delete(A, 1, 1);
  if (Length(B) > 0) and ((B[1] = 'v') or (B[1] = 'V')) then
    Delete(B, 1, 1);
  RestA := A;
  RestB := B;
  Result := 0;
  while (RestA <> '') or (RestB <> '') do
  begin
    PartA := VersionPart(RestA);
    PartB := VersionPart(RestB);
    if PartA < PartB then
    begin
      Result := -1;
      Exit;
    end;
    if PartA > PartB then
    begin
      Result := 1;
      Exit;
    end;
  end;
end;

function InitializeSetup(): Boolean;
var
  InstalledDir: String;
begin
  Result := True;
  IsUpdateMode := False;
  InstallChoice := ChoiceKeep;
  RemoveAndExit := False;
  InstalledVersion := GetInstalledValue('DisplayVersion');
  if InstalledVersion <> '' then
  begin
    InstalledDir := GetInstalledDir();
    if (InstalledDir <> '') and FileExists(InstalledDir + '\{#MyAppExeName}') then
      IsUpdateMode := True
    else
      // Registo sem ficheiros: instalação quebrada ou removida à mão
      // - trata-se como instalação nova (o utilizador volta a
      // escolher a pasta) e a entrada de desinstalação antiga é
      // substituída por esta.
      InstalledVersion := '';
  end;
  if IsUpdateMode and (CompareVersions(InstalledVersion, '{#MyAppVersion}') > 0) then
  begin
    // Não fazer downgrade silencioso: uma versão mais recente já
    // instalada nunca é substituída por uma mais antiga. A página
    // de escolha nem chega a aparecer neste caso - o reparo com um
    // instalador mais antigo substituiria ficheiros mais recentes
    // por ficheiros mais antigos.
    MsgBox(FmtMessage(CustomMessage('Downgrade'), [InstalledVersion, '{#MyAppVersion}']),
      mbInformation, MB_OK);
    Result := False;
  end;
end;

// A página de escolha só aparece quando há uma versão instalada.
// Nas três opções de instalação, saltar as páginas que só fazem
// sentido numa instalação nova: pasta (não se troca), tarefas
// (não se recriam atalhos/opções) e grupo. Ficam Boas-vindas,
// Escolha, Pronto e Instalação - e {app} é a pasta anterior
// (UsePreviousAppDir=yes).
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if Assigned(ChoicePage) and (PageID = ChoicePage.ID) then
  begin
    Result := not IsUpdateMode;
    Exit;
  end;
  if IsUpdateMode then
  begin
    if (PageID = wpSelectDir) or (PageID = wpSelectTasks) or (PageID = wpSelectProgramGroup) then
      Result := True;
  end;
end;

procedure InitializeWizard();
var
  Intro: TLabel;
begin
  if IsUpdateMode then
  begin
    WizardForm.WelcomeLabel1.Caption := CustomMessage('WelcomeTitle');
    WizardForm.WelcomeLabel2.Caption := FmtMessage(CustomMessage('WelcomeBody'), [InstalledVersion]);
  end;

  // Página de escolha - criada sempre (mesmo numa instalação nova),
  // para o ID existir quando o assistente pergunta se deve saltar a
  // página (ver ShouldSkipPage). Só é mostrada quando há uma versão
  // instalada. Fica logo a seguir às Boas-vindas (wpWelcome).
  ChoicePage := CreateCustomPage(wpWelcome,
    CustomMessage('ChoiceTitle'),
    CustomMessage('ChoiceSub'));

  Intro := TLabel.Create(ChoicePage);
  Intro.Parent := ChoicePage.Surface;
  Intro.Caption := FmtMessage(CustomMessage('ChoiceIntro'), [InstalledVersion]);
  Intro.Left := ScaleX(0);
  Intro.Top := ScaleY(0);
  Intro.Width := ScaleX(411);
  Intro.Height := ScaleY(28);
  Intro.AutoSize := False;
  Intro.WordWrap := True;

  RadioRemove := TRadioButton.Create(ChoicePage);
  RadioRemove.Parent := ChoicePage.Surface;
  RadioRemove.Caption := CustomMessage('RemoveCaption');
  RadioRemove.Left := ScaleX(0);
  RadioRemove.Top := ScaleY(32);
  RadioRemove.Width := ScaleX(411);
  RadioRemove.Height := ScaleY(17);
  RadioRemove.TabOrder := 0;
  RadioRemove.Checked := False;

  DescRemove := TLabel.Create(ChoicePage);
  DescRemove.Parent := ChoicePage.Surface;
  DescRemove.Caption := CustomMessage('RemoveDesc');
  DescRemove.Left := ScaleX(16);
  DescRemove.Top := ScaleY(50);
  DescRemove.Width := ScaleX(395);
  DescRemove.Height := ScaleY(28);
  DescRemove.AutoSize := False;
  DescRemove.WordWrap := True;

  RadioKeep := TRadioButton.Create(ChoicePage);
  RadioKeep.Parent := ChoicePage.Surface;
  RadioKeep.Caption := FmtMessage(CustomMessage('KeepCaption'), ['{#MyAppVersion}']);
  RadioKeep.Left := ScaleX(0);
  RadioKeep.Top := ScaleY(80);
  RadioKeep.Width := ScaleX(411);
  RadioKeep.Height := ScaleY(17);
  RadioKeep.TabOrder := 1;
  RadioKeep.Checked := True;

  DescKeep := TLabel.Create(ChoicePage);
  DescKeep.Parent := ChoicePage.Surface;
  DescKeep.Caption := FmtMessage(CustomMessage('KeepDesc'), ['{#MyAppVersion}']);
  DescKeep.Left := ScaleX(16);
  DescKeep.Top := ScaleY(98);
  DescKeep.Width := ScaleX(395);
  DescKeep.Height := ScaleY(28);
  DescKeep.AutoSize := False;
  DescKeep.WordWrap := True;

  RadioClean := TRadioButton.Create(ChoicePage);
  RadioClean.Parent := ChoicePage.Surface;
  RadioClean.Caption := CustomMessage('CleanCaption');
  RadioClean.Left := ScaleX(0);
  RadioClean.Top := ScaleY(128);
  RadioClean.Width := ScaleX(411);
  RadioClean.Height := ScaleY(17);
  RadioClean.TabOrder := 2;
  RadioClean.Checked := False;

  DescClean := TLabel.Create(ChoicePage);
  DescClean.Parent := ChoicePage.Surface;
  DescClean.Caption := FmtMessage(CustomMessage('CleanDesc'), ['{#MyAppVersion}']);
  DescClean.Left := ScaleX(16);
  DescClean.Top := ScaleY(146);
  DescClean.Width := ScaleX(395);
  DescClean.Height := ScaleY(42);
  DescClean.AutoSize := False;
  DescClean.WordWrap := True;

  RadioRepair := TRadioButton.Create(ChoicePage);
  RadioRepair.Parent := ChoicePage.Surface;
  RadioRepair.Caption := CustomMessage('RepairCaption');
  RadioRepair.Left := ScaleX(0);
  RadioRepair.Top := ScaleY(190);
  RadioRepair.Width := ScaleX(411);
  RadioRepair.Height := ScaleY(17);
  RadioRepair.TabOrder := 3;
  RadioRepair.Checked := False;

  DescRepair := TLabel.Create(ChoicePage);
  DescRepair.Parent := ChoicePage.Surface;
  DescRepair.Caption := FmtMessage(CustomMessage('RepairDesc'), ['{#MyAppVersion}']);
  DescRepair.Left := ScaleX(16);
  DescRepair.Top := ScaleY(208);
  DescRepair.Width := ScaleX(395);
  DescRepair.Height := ScaleY(30);
  DescRepair.AutoSize := False;
  DescRepair.WordWrap := True;
end;

// "Avançar" na página de escolha: guarda a opção escolhida e, se for
// "Remover", corre o desinstalador existente (silencioso) e sai do
// setup sem instalar nada. Se o desinstalador não for encontrado ou
// falhar, fica na página para o utilizador escolher outra opção.
// O fecho não pede confirmação (ver CancelButtonClick /
// RemoveAndExit). Numa instalação silenciosa esta função também é
// chamada, mas os botões estão na omissão (manter as configurações).
function NextButtonClick(CurPageID: Integer): Boolean;
var
  Uninstaller: String;
  ResultCode: Integer;
begin
  Result := True;
  if Assigned(ChoicePage) and (CurPageID = ChoicePage.ID) then
  begin
    if RadioKeep.Checked then
      InstallChoice := ChoiceKeep
    else if RadioClean.Checked then
      InstallChoice := ChoiceClean
    else if RadioRepair.Checked then
      InstallChoice := ChoiceRepair
    else
      InstallChoice := ChoiceRemove;
    if InstallChoice = ChoiceRemove then
    begin
      Uninstaller := GetInstalledDir() + '\unins000.exe';
      if not FileExists(Uninstaller) then
      begin
        MsgBox(FmtMessage(CustomMessage('NoUninstaller'), [Uninstaller]),
          mbError, MB_OK);
        Result := False;
        Exit;
      end;
      if not Exec(Uninstaller, '/SILENT', '', SW_SHOW, ewWaitUntilTerminated, ResultCode) then
      begin
        MsgBox(CustomMessage('RemoveFailed'), mbError, MB_OK);
        Result := False;
      end
      else if ResultCode <> 0 then
      begin
        MsgBox(CustomMessage('RemoveFailed'), mbError, MB_OK);
        Result := False;
      end
      else
      begin
        MsgBox(FmtMessage(CustomMessage('Removed'), [InstalledVersion]),
          mbInformation, MB_OK);
        RemoveAndExit := True;
        WizardForm.Close;
        Result := False;
      end;
    end;
  end;
end;

// O fecho do assistente pede confirmação ("Sair do instalador?"),
// exceto quando a opção "Remover" já correu o desinstalador e o
// setup está a sair por si (RemoveAndExit) - aí sai direto, sem
// perguntar outra vez.
procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := not RemoveAndExit;
end;

// Backup do config.json antes de instalar:
// se já existir um config.json no AppData, copia-o para
// config.json.bak.<data-hora> (ex.: config.json.bak.2026-12-05_183000)
// na mesma pasta, por precaução. Corre no início da instalação
// (ssInstall), antes de [InstallDelete] e de [Files] - por isso,
// mesmo que a instalação falhe a meio, a config antiga continua
// guardada. Nunca apaga nem substitui nada: só COPIA. Na instalação
// limpa, este backup corre na mesma (ver DeleteConfig) - a
// configuração antiga fica guardada, só deixa de ser a ativa.
procedure BackupConfig();
var
  ConfigPath, BackupPath, Stamp: String;
begin
  ConfigPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json');
  if FileExists(ConfigPath) then
  begin
    Stamp := GetDateTimeString('yyyy-mm-dd_hhnnss', '-', '_');
    BackupPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json.bak.') + Stamp;
    if FileCopy(ConfigPath, BackupPath, False) then
      Log('Backup da config guardado em ' + BackupPath)
    else
      Log('AVISO: nao consegui fazer backup de ' + ConfigPath);
  end;
end;

// Instalação limpa: apaga SÓ o config.json no AppData (configuração
// e lista de jogos). Os saves em store/, os backups em
// save-backups/, os config.json.bak.* e a cache de capas ficam.
// Corre no início da instalação (ssInstall), DEPOIS do
// BackupConfig() - por isso a configuração antiga fica sempre
// guardada num config.json.bak.<data-hora>. Na primeira execução, o
// app cria um config.json novo (com um token novo - é preciso
// emparelhar o celular outra vez).
procedure DeleteConfig();
var
  ConfigPath: String;
begin
  ConfigPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json');
  if FileExists(ConfigPath) then
  begin
    if DeleteFile(ConfigPath) then
      Log('Instalacao limpa: config.json apagado (' + ConfigPath + ')')
    else
      Log('AVISO: instalacao limpa nao conseguiu apagar ' + ConfigPath);
  end;
end;

// Escopo da instalacao existente: chave de desinstalacao em HKLM
// e todos os usuarios; so em HKCU e usuario atual.
function InstalledForAllUsers(): Boolean;
var
  Value: String;
begin
  Result := RegQueryStringValue(HKLM64, UninstallKey, 'DisplayVersion', Value) or
    RegQueryStringValue(HKLM32, UninstallKey, 'DisplayVersion', Value);
end;

// Atualizacao nunca troca de escopo em silencio nem duplica a
// instalacao: se o modo escolhido for o outro escopo, para aqui
// e explica, mantendo configuracoes e saves.
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if IsUpdateMode and (InstalledForAllUsers() <> IsAdminInstallMode) then
    Result := CustomMessage('ScopeSwitchBlocked');
end;

// Pos-instalacao sem roubar foco: atualizacao ou iniciar minimizado
// ligado arranca na bandeja. Instalacao nova sem essa opcao abre
// normal, como o utilizador pediu ao marcar lancar.
function LaunchParameters(Param: String): String;
var
  ConfigText: AnsiString;
begin
  Result := '';
  if IsUpdateMode then
    Result := '--tray'
  else if LoadStringFromFile(ExpandConstant('{userappdata}\Recomp Save Sync\config.json'), ConfigText) then
  begin
    if Pos('"start_minimized": true', String(ConfigText)) > 0 then
      Result := '--tray';
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    BackupConfig();
    if InstallChoice = ChoiceClean then
      DeleteConfig();
  end;
end;

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "{code:LaunchParameters}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
