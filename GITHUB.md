# Publicar o Recomp Save Sync no GitHub — tutorial passo a passo

Tutorial para iniciantes: como colocar este projeto no GitHub e criar a Release v1.0.0 com o APK, o código-fonte e a nota do instalador do Windows.

> Antes de começar, você precisa de: uma conta no GitHub (gratuita, em https://github.com/signup) e o Git instalado no PC (baixe em https://git-scm.com/download/win e instale com as opções padrão).

## 1. Criar o repositório no GitHub

1. Entre no GitHub e clique no **+** no canto superior direito → **New repository**.
2. **Repository name:** `recomp-save-sync` (ou o nome que preferir).
3. **Description:** cole a primeira linha da descrição do projeto:
   `Sincroniza os saves de jogos recompilados entre o PC (Windows) e o celular (Android), só na rede local, sem nuvem e sem root.`
4. Deixe em **Public** (para todo mundo ver) ou **Private** (só você) — tanto faz para o funcionamento.
5. **NÃO** marque "Add a README file", "Add .gitignore" nem "Choose a license" (o projeto já traz o README e a licença; marcar criaria conflito).
6. Clique em **Create repository**. O GitHub vai mostrar uma página com comandos — deixe ela aberta.

## 2. Preparar o código no PC

1. Descompacte o `Recomp-Save-Sync-1.0-fonte.zip` numa pasta, por exemplo `C:\recomp-save-sync`.
2. Abra o **Prompt de Comando** (ou o PowerShell) nessa pasta.
3. Rode os comandos abaixo, um por vez (troque `SEU-USUARIO` pelo seu nome de usuário no GitHub):

```bat
git init
git add .
git commit -m "Recomp Save Sync 1.0 — sync PC ↔ Android de saves de recomps"
git branch -M main
git remote add origin https://github.com/SEU-USUARIO/recomp-save-sync.git
git push -u origin main
```

4. Se o Git pedir login, entre com a sua conta do GitHub (na primeira vez ele pode abrir o navegador para confirmar — é normal).

> **O que vai junto:** o código-fonte do Android e do Windows, os READMEs, as capturas de tela e a base de recomps. O que **não** vai: o APK compilado, o `.venv`, o `.gradle`, nem o seu `config.json` (com o seu token) — esses arquivos estão no `.gitignore` do projeto. **Nunca suba o seu token.**

## 3. Colocar a descrição no repositório

A descrição detalhada do projeto já está pronta no arquivo `DESCRICAO-GITHUB.md` (na raiz do projeto). Para ela virar o README do GitHub:

1. No Prompt de Comando, na pasta do projeto:
   ```bat
   copy DESCRICAO-GITHUB.md README.md
   git add README.md
   git commit -m "README do GitHub: descrição completa do projeto"
   git push
   ```
2. Abra o repositório no navegador — a página principal agora mostra a descrição completa, com as capturas de tela.

## 4. Criar a Release v1.0.0 (o download para os usuários)

1. No GitHub, abra o seu repositório → clique em **Releases** (na lateral direita) → **Draft a new release**.
2. **Tag:** `v1.0.0` (clique em "Create new tag").
3. **Release title:** `Recomp Save Sync 1.0.0`.
4. **Description:** cole isto:
   ```text
   Primeira versão 1.0 — sync automático de saves de jogos recompilados entre PC (Windows) e celular (Android), só na rede local.
   - Sync ao fechar o jogo, sync diário às 06:00, botão Sincronizar agora
   - Base de 22 recomps com detecção automática no celular + indicador de compatibilidade do save
   - Shizuku sem root, backup antes de sobrescrever, sync inicial com escolha da origem, modo bandeja no Windows
   - Atualizar sem perder nada: o instalador preserva token, jogos, saves e backups
   ```
5. **Anexe os arquivos** (arraste para a área "Attach binaries"):
   - `app-debug.apk` — o APK 1.0 do Android (está na raiz do zip de entrega `Recomp-Save-Sync-MVP.zip`).
   - `Recomp-Save-Sync-1.0-fonte.zip` — o código-fonte completo.
   - **O instalador do Windows não vai aqui ainda:** ele é gerado no seu PC (rode `windows/build-installer.bat` e o `Recomp-Save-Sync-Setup-1.0.0.exe` aparece em `windows/installer-output/`). Depois de gerar, edite a Release e anexe o `.exe` também — ou escreva na descrição: "Instalador do Windows: gere com windows/build-installer.bat (veja o README)".
6. Clique em **Publish release**.

## 5. Depois da publicação

- **Para atualizar o projeto:** faça as mudanças no código, rode `git add .`, `git commit -m "descrição da mudança"` e `git push`. Para uma nova versão, repita o passo 4 com uma nova tag (`v1.1.0`, por exemplo).
- **Licença:** se ainda não existir um arquivo `LICENSE` no repositório, crie um com o texto da licença MIT (no GitHub: Add file → Create new file → nome `LICENSE` → o GitHub sugere o texto da MIT ao digitar "MIT" no campo de licença).
- **Adicionar capturas do Android:** tire os prints no celular, copie para a pasta `screenshots/` do projeto com os nomes `android-principal.png` e `android-registro.png`, e faça `git add screenshots/`, `git commit -m "Capturas do Android"`, `git push`.
