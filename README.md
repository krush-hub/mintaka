<div align="center">

<img src="assets/brand/icon.svg" alt="" width="96" height="96">

# Mintaka

**Português** · [English](README.en.md)

**Seu celular Android e seu PC, trabalhando como um só.**

Notificações, mensagens, chamadas, área de transferência, arquivos, fotos,
espelhamento de tela e aplicativos do celular em janelas, entre o Android e o
Windows 10 (2004+), Windows 11, Linux ou Mac (prévia). Gratuito e de código
aberto. Funciona primeiro na sua rede local, com criptografia de ponta a
ponta, sem conta e sem nuvem.

[![Última versão](https://img.shields.io/github/v/release/krush-hub/mintaka?label=download)](https://github.com/krush-hub/mintaka/releases/latest)
[![CI](https://github.com/krush-hub/mintaka/actions/workflows/ci.yml/badge.svg)](https://github.com/krush-hub/mintaka/actions/workflows/ci.yml)
[![Apps: GPL-3.0-or-later](https://img.shields.io/badge/apps-GPL--3.0--or--later-blue)](LICENSE)
[![Core: MPL-2.0](https://img.shields.io/badge/core-MPL--2.0-blue)](LICENSE)

</div>

<p align="center">
  <img src="docs/screenshots/desktop-glass-home.png" alt="Mintaka para Windows: tela inicial com as notificações do celular e música tocando, tema Glass" width="880">
</p>

## Por que o Mintaka

Quem usa o celular e o PC ao mesmo tempo conhece o malabarismo: um aplicativo
para notificações e mensagens, outro para a área de transferência, outro para
arquivos. O Mintaka junta tudo isso num aplicativo só de cada lado — leve,
direto e com a sua cara.

## Download

| | Download | Requisitos |
|---|---|---|
| **Windows (x64)** | [Instalador (.exe)](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-x64-setup.exe) | Windows 10 (2004+) ou 11, Intel ou AMD de 64 bits |
| **Windows (ARM64)** | [Instalador (.exe)](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-arm64-setup.exe) | Windows 11 em ARM (Snapdragon) |
| **Mac (prévia)** | [Imagem de disco (.dmg)](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-macos-arm64.dmg) | macOS 14 ou mais novo, Apple silicon. Ainda sem assinatura da Apple: veja [Primeiros passos](docs/guide/getting-started.md) para abrir na primeira vez |
| **Linux (x86_64)** | [Um comando](#no-linux), ou um [.deb](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/nectarlink_0.1.6_amd64.deb), [.rpm](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/nectarlink-0.1.6-1.x86_64.rpm), [AppImage](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-x86_64.AppImage) ou [.tar.gz](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-linux-x86_64.tar.gz) | Ubuntu 24.04 ou mais novo, Debian 13, Fedora 40 ou mais novo, Intel ou AMD de 64 bits |
| **Android** | [Aplicativo (.apk)](https://github.com/krush-hub/mintaka/releases/download/v0.1.6/Mintaka-0.1.6-android.apk) | Android 8.0 ou mais novo |

Os aplicativos se atualizam sozinhos a partir das releases do GitHub e
conferem cada download contra as somas SHA-256.

### No Linux

Um único comando instala o Mintaka com tudo o que ele precisa, mostrando cada
etapa:

```bash
curl -fsSL https://github.com/krush-hub/mintaka/releases/latest/download/install.sh | sh
```

Ele escolhe o pacote certo para o seu sistema (.deb com apt, .rpm com dnf ou
zypper, o tarball nos demais casos), confere o download contra as somas
SHA-256 da release e instala com as dependências. Depois, configura o celular
como webcam, o celular como teclado e mouse, e o firewall só para a sua rede
local. Para remover tudo, termine o mesmo comando com `sh -s -- --uninstall`
em vez de `sh`. Veja [Instalando no Linux](docs/guide/getting-started.md#on-linux)
para os detalhes.

> [!NOTE]
> O SmartScreen pode avisar sobre o instalador do Windows na primeira vez,
> porque ele ainda não tem assinatura de código: escolha **Mais informações**
> e depois **Executar assim mesmo**. No Android, permita que o navegador ou o
> gerenciador de arquivos instale aplicativos quando for solicitado.

> [!IMPORTANT]
> Na Índia e em muitos outros países, o Google Play Protect bloqueia o APK sem
> o botão **Instalar assim mesmo**. Pause a opção **Verificar apps com o Play
> Protect** enquanto instala (Play Store › seu perfil › Play Protect ›
> Configurações), ligue de novo depois, ou instale a partir de um PC com
> `adb install`. Veja
> [Play Protect bloqueia o APK](docs/guide/troubleshooting.md#google-play-protect-blocks-the-apk-without-an-install-anyway-button).

## Primeiros passos

1. Instale o Mintaka no PC e no celular.
2. No PC, a configuração guiada mostra um código QR. Escaneie com o celular
   (pelo aplicativo do Mintaka ou qualquer aplicativo de câmera), ou escolha o
   PC na lista de dispositivos próximos do celular e compare o código de 6
   dígitos. Um cabo USB também funciona, com o `adb` do Android rodando no PC.
3. Permita o que você quer compartilhar. Cada recurso tem seu próprio botão
   por dispositivo, e os mais sensíveis ficam desligados até você ligar.
4. Opcional: configure a **depuração sem fio** uma vez no aplicativo do
   celular para os recursos que o Android reserva a aplicativos privilegiados
   (aplicativos do celular em janelas, toque de verdade, sincronização da área
   de transferência em segundo plano). Sem root, sem instalar mais nada.

O [guia do usuário](docs/guide/README.md) passa por cada etapa e recurso.

A configuração inteira em 74 segundos: instalar o aplicativo no celular,
parear pelo código QR, Assist e Elevated, e a tela inicial conectada nos dois:

https://github.com/user-attachments/assets/8561261f-bf59-4257-85b5-9ecde4827dd8

## O que ele faz

**Acompanhe seu celular**
- **Notificações** no PC, com respostas, ações, Live Updates (progresso,
  temporizadores, entregas) e um botão **Copiar código** para códigos de uso
  único. Limpou de um lado, limpou do outro.
- **Mensagens**: conversas SMS e MMS, além de chats de RCS, WhatsApp,
  Telegram, Signal e outros aplicativos, numa caixa de entrada só. Responda,
  envie fotos, comece conversas novas.
- **Chamadas**: veja quem está ligando, atenda, recuse ou desligue pelo PC,
  ligue para qualquer número ou contato pelo celular e navegue pelas chamadas
  recentes.

**Mova coisas entre os dispositivos**
- **Área de transferência**: copie num dispositivo, cole no outro, com
  histórico criptografado opcional. Senhas de gerenciadores de senhas não são
  enviadas, a menos que você ligue **Sincronizar senhas copiadas**, e códigos
  de uso único nunca ficam no histórico.
- **Arquivos e pastas** nos dois sentidos, na velocidade do Wi-Fi, com
  retomada após queda de conexão, **Enviar para** no Explorador de Arquivos e o
  armazenamento do celular dentro do Explorador. Também funciona com
  dispositivos LocalSend, sem pareamento.
- **Pastas sincronizadas**: mantenha uma pasta do celular e uma do PC em
  sintonia, num sentido ou nos dois, com uma cópia guardada quando um arquivo
  muda dos dois lados.
- **Fotos**: a galeria do celular, capturas de tela e álbuns no PC, além do
  **Backup de fotos**, que copia fotos novas para uma pasta no PC por ano e
  mês, sem apagar nada.
- **Continuidade**: links, mapas e vídeos (no mesmo ponto do tempo) abrem no
  outro dispositivo.

**Use o celular pelo PC**
- **Espelhamento de tela** a até 120 quadros por segundo, com o som do
  celular, capturas de tela e gravação.
- **Aplicativos**: abra qualquer aplicativo do celular numa janela própria no
  PC, com ícone próprio na barra de tarefas, rodando ao lado do que o celular
  mostra.
- **Digite no celular** com o teclado do PC, sem espelhar.
- **Controles do celular** no PC: Não perturbe, toque, volume, lanterna,
  brilho, Wi-Fi e Bluetooth.

**Use o PC pelo celular**
- **Touchpad, mouse aéreo, teclado, digitação por voz e controle de
  apresentação.**
- **A tela do PC no celular**, com controle pelo celular.
- **Deck**: uma grade de botões estilo Stream Deck para o PC (mídia, atalhos,
  aplicativos, OBS Studio, comandos), com volume e mudo ao vivo.
- **Bloquear, suspender e acordar** o PC.

**Câmera e som**
- **Celular como webcam** no Zoom, Teams, Meet, OBS e no aplicativo Câmera.
- **Câmera de Continuidade**: tire uma foto ou escaneie um documento com o
  celular e tenha o resultado na área de transferência do PC.
- **Celular como caixa de som** para o som do PC, e um **gravador de voz** que
  salva direto no PC.
- **O som do celular no PC**, sem janela de espelhamento.
- **Celular como microfone** para Discord, Zoom, OBS ou Teams, por um cabo de
  áudio virtual como o VB-CABLE.
- **Tocar no celular**: continue no celular o vídeo que está tocando no PC.

**E mais**: controles de mídia nos dois sentidos, alertas de bateria,
Encontrar meu dispositivo, uma **Linha do tempo** pesquisável de tudo que se
moveu, uma **Paleta de comandos** (`Ctrl+Alt+Space`), uma **Prateleira**
deslizante, um widget na tela inicial e um **Doutor de conexão** que encontra
e corrige o que impede os dispositivos de se conectarem. Uma **Ilha** opcional
no topo da tela mostra chamadas, música e transferências. Cinco temas,
**Hive**, **Bloom**, **Glass**, **Graphite** e **Fluent**, cada um em claro e
escuro. Em inglês, alemão, turco, chinês simplificado, chinês tradicional,
português brasileiro, vietnamita, espanhol, russo, japonês, polonês,
ucraniano, indonésio, coreano, árabe e francês.

### Suporte por plataforma

| Recurso | Windows | Linux | macOS (prévia) |
|---|---|---|---|
| Pareamento e TLS mútuo | Sim | Sim | Sim |
| Transferência de arquivos e pastas | Sim | Sim | Sim |
| Navegador de fotos e download | Sim | Sim | Sim |
| Câmera de Continuidade | Sim | Sim | Sim |
| Chamadas e visualizador de SMS | Sim | Sim | Sim |
| Botões rápidos e volume do celular | Sim | Sim | Sim |
| Sincronização de texto e imagem da área de transferência | Sim | Sim | Sim (texto nos dois sentidos, foto recebida) |
| Notificações do sistema | Sim | Sim | Sim (avisos do sistema) |
| Espelhamento da tela do celular | Sim | Sim | Sim (H.264) |
| Gravação de tela (MP4) | Sim | Sim | Sim (H.264) |
| Áudio do PC / microfone do celular | Sim | Sim | Sim (o áudio do PC precisa da permissão de Gravação de Tela) |
| Celular como webcam | Sim | Sim (com v4l2loopback) | Ainda não (precisa de build assinado com Developer ID) |
| Armazenamento do celular no gerenciador de arquivos | Sim | Sim | Sim (Finder via WebDAV) |

## Privado por desenho

- **Local primeiro.** Os dispositivos conversam direto pela sua rede, por um
  cabo USB ou pelo Tailscale. Nada passa por servidor, e não há conta.
- **Criptografia de ponta a ponta.** Toda conexão é QUIC com TLS 1.3,
  autenticada com chaves de dispositivo trocadas no pareamento. As chaves são
  protegidas pelo DPAPI do Windows, pelo Keychain do macOS e pelo Keystore do
  Android. No Linux, por enquanto, só pelas permissões de arquivo.
- **Você decide o que é compartilhado.** Cada dispositivo pareado tem seus
  próprios botões de recursos. Controle remoto do PC, comandos de shell e
  armazenamento do celular ficam desligados até você permitir.
- **O único tráfego de internet** é a verificação de atualizações no GitHub
  (que você pode desligar), uma contagem diária anônima (versão do aplicativo,
  plataforma e modelo do dispositivo, sem identificação, que você pode
  desligar), relatórios de problemas que você escolher enviar e, se você
  ligar, o **Conectar pelos dados móveis**, que retransmite tráfego
  criptografado que ele não consegue ler. A digitação por voz usa o
  reconhecedor de fala do próprio celular, que pode usar os servidores do
  provedor dele.

Detalhes: [Privacidade e segurança](docs/guide/privacy-and-security.md) e o
[modelo de segurança](docs/technical/security-model.md).

## Capturas de tela

**Hive** é um tema exclusivo: mel, com uma colmeia viva que respira atrás do
aplicativo.

| Hive, claro | Hive, escuro |
|:---:|:---:|
| <img src="docs/screenshots/desktop-hive-light.png" alt="Tela inicial no tema Hive, claro"> | <img src="docs/screenshots/desktop-hive-dark.png" alt="Tela inicial no tema Hive, escuro"> |

Também tem **Bloom**, suave e colorido; **Glass**, cartões translúcidos sobre
o fundo do Windows; e **Graphite**, tinta sobre papel. Todos em claro e
escuro.

| Bloom | Glass | Graphite |
|:---:|:---:|:---:|
| <img src="docs/screenshots/desktop-bloom-home.png" alt="Tela inicial com notificações e música tocando no PC, tema Bloom"> | <img src="docs/screenshots/desktop-glass-home.png" alt="Tela inicial com notificações e música tocando no PC, tema Glass"> | <img src="docs/screenshots/desktop-graphite-home.png" alt="Tela inicial com notificações e música tocando no PC, tema Graphite"> |
| <img src="docs/screenshots/desktop-bloom-settings.png" alt="Configurações, tema Bloom"> | <img src="docs/screenshots/desktop-glass-settings.png" alt="Configurações, tema Glass"> | <img src="docs/screenshots/desktop-graphite-settings.png" alt="Configurações, tema Graphite, escuro"> |

<p align="center">
  <img src="docs/screenshots/desktop-apps.png" alt="A página de Aplicativos com dois aplicativos do celular abertos em janelas próprias" width="880"><br>
  <sub>Os aplicativos do celular no PC, cada um na sua janela.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/desktop-messages.png" alt="Mensagens: uma conversa do celular, respondida no PC" width="880"><br>
  <sub>As mensagens do celular no PC.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/desktop-mirroring.png" alt="A tela do celular espelhada numa janela ao lado da tela inicial" width="880"><br>
  <sub>A tela inteira do celular numa janela, com controle por mouse e teclado.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/pairing-and-android.png" alt="Pareando um celular por código QR, ao lado da tela inicial do aplicativo Android com o PC conectado" width="880"><br>
  <sub>Pareamento por código QR, e o aplicativo Android já conectado.</sub>
</p>

## Como funciona

```
 Aplicativo Android (Kotlin, Compose)     Aplicativo desktop (Qt Quick, Rust)
          │ UniFFI                                │ cxx-qt
          ▼                                       ▼
 ┌─────────────────────┐   QUIC (iroh),   ┌─────────────────────┐
 │  nectarlink-core    │◄────────────────►│  nectarlink-core    │
 │  pareamento,        │  criptografia   │  pareamento,        │
 │  sessões, dados,    │  de ponta a     │  sessões, dados,    │
 │  recursos           │  ponta          │  recursos           │
 └─────────────────────┘                  └─────────────────────┘
```

- **Um núcleo, dois aplicativos.** Protocolo, pareamento, sessões, o cofre de
  confiança e a matriz de capacidades vivem em Rust (`core/`) e rodam sem
  alteração nas duas plataformas.
- **Nativo dos dois lados.** Um aplicativo desktop para Windows, Linux e macOS
  feito com Qt Quick e Rust, e um aplicativo Android feito com Jetpack
  Compose.
- **Matriz de capacidades.** Os dois aplicativos descobrem quais recursos um
  par de dispositivos suporta e o que liberaria o restante, para a interface
  nunca oferecer algo que não pode funcionar.
- **Protocolo.** Versionado e documentado em
  [docs/protocol/v0.md](docs/protocol/v0.md): mensagens CBOR com prefixo de
  tamanho sobre fluxos QUIC.

## Estrutura do repositório

```
core/
  nectarlink-protocol/   Tipos de mensagem, enquadramento, criptografia de pareamento (MPL-2.0)
  nectarlink-core/       Identidade, cofre de confiança, pareamento, sessões, recursos (MPL-2.0)
  nectarlink-ffi/        Ligações UniFFI usadas pelo aplicativo Android          (MPL-2.0)
  nectarlink-adb/        Cliente do adb do PC, para conexões USB               (MPL-2.0)
  nectarlink-actions/    Registro e porta de ações para agentes                 (MPL-2.0)
  nectarlink-mcp/        Servidor MCP e CLI para agentes de IA (`nectarlink-agent`) (GPL)
  nectarlink-cli/        Cliente de linha de comando (`nectarlink`)             (GPL)
desktop/
  app/                   Aplicativo desktop: hospedeiro Rust, ponte cxx-qt, interface QML (GPL)
  vcam/                  DLL da câmera virtual do Windows                       (GPL)
  credprov/              Provedor de credenciais do Windows para desbloqueio pelo celular (GPL)
  pam-unlock/            Verificador Linux-PAM e cadastro para desbloqueio pelo celular (GPL)
  shellmenu/             Manipulador de envio do menu de contexto do Explorador (GPL)
  thumbprov/             Provedor de miniaturas do Explorador para arquivos do celular (GPL)
  installer/             Script do instalador NSIS e manifesto do Sparse Package (GPL)
  packaging/             Pacotes Linux, script do DMG do macOS, script de instalação (GPL)
android/                 Aplicativo Android: Kotlin e Jetpack Compose (API 26+) (GPL)
assets/fonts/            Fontes que os dois aplicativos trazem                  (OFL-1.1)
assets/brand/            O ícone do aplicativo (veja a política de marcas)
tools/xtask/             Geração de código (tokens de tema) e verificações       (GPL)
third_party/             Cópias corrigidas de dependências, sob as licenças delas
scripts/                 Scripts de build, empacotamento e verificação
docs/                    Guia, documentação técnica, protocolo, sistema de design (CC BY 4.0)
```

## Compilando a partir do código-fonte

| Parte | Precisa de |
|---|---|
| Núcleo e CLI | [Rust](https://rustup.rs) (estável, fixado em `rust-toolchain.toml`) |
| Aplicativo Windows | Windows 11, Visual Studio 2022 Build Tools (C++, com as ferramentas CMake dele), [Qt 6.12](https://www.qt.io/download-open-source) para MSVC 2022 x64 |
| Aplicativo Linux | Ubuntu 24.04 ou mais novo (glibc 2.39), um compilador C++17, CMake, pkg-config, os pacotes de desenvolvimento de X11, Wayland e D-Bus, [Qt 6.12](https://www.qt.io/download-open-source) (`gcc_64`, com Qt Shader Tools e Qt Wayland Compositor) |
| Aplicativo macOS | macOS 14.4+, Xcode Command Line Tools, CMake, [Qt 6.12](https://www.qt.io/download-open-source) (ou Qt 6 do Homebrew, só para o chip do seu Mac: `ARCH=arm64`) |
| Aplicativo Android | Android SDK (plataforma 37, NDK 30.0.16248370), JDK 17 ou mais novo, `cargo-ndk` (veja [android/README.md](android/README.md)) |

O CMake (3.16 ou mais novo) compila a libopus, que o aplicativo desktop liga
para tocar o som de um celular enviado como Opus.

Para codificação e decodificação de vídeo por hardware no Linux, instale
`libavcodec-dev` e `libavutil-dev` antes de compilar. O backend carrega as
bibliotecas de execução FFmpeg correspondentes quando necessário e tenta os
drivers de GPU disponíveis. Os pacotes de release suportam FFmpeg 6 a 9: o
build de release do Ubuntu 24.04 traz um backend FFmpeg 6, e adaptadores
separados suportam as versões 7, 8 e 9. Builds a partir do código-fonte usam o
runtime correspondente aos cabeçalhos deles. Sem bibliotecas correspondentes
ou um backend de hardware funcionando, o caminho H.264 por software continua
disponível. A codificação HEVC exige hardware; se não houver, o
compartilhamento de tela volta para H.264.

```sh
cargo test -p nectarlink-protocol -p nectarlink-core -p nectarlink-ffi   # núcleo e testes
cargo run -p nectarlink-cli -- --help                                     # cliente de linha de comando
cargo run -p nectarlink-desktop                                           # aplicativo desktop (bin do Qt no PATH)
cd android && ./gradlew assembleGithubDebug                               # aplicativo Android
```

```powershell
./scripts/package.ps1    # instalador Windows: target\package\Mintaka-<version>-x64-setup.exe
./scripts/check.ps1      # todas as verificações que o CI roda; adicione -Android e -Arm64 para o conjunto completo
```

As releases são compiladas pelo CI a partir de uma tag `v*`; veja
[docs/technical/releasing.md](docs/technical/releasing.md).

### Compilando o aplicativo macOS

Testado em Macs Intel (um MacBook Pro 2019) com Qt 6.12.1 do instalador online
do Qt. Rode os exports na mesma aba do Terminal do build: uma aba nova os
esquece, e o `build-dmg.sh` então falha com "macdeployqt not found".

```sh
export PATH="$HOME/Qt/6.12.1/macos/bin:$PATH"
export QT_ROOT_DIR="$HOME/Qt/6.12.1/macos"
git clone https://github.com/krush-hub/mintaka.git
cd mintaka
cargo run -p nectarlink-desktop                # rode
./desktop/packaging/macos/build-dmg.sh         # dist/Mintaka-<version>-macos-universal.dmg
```

`ARCH=arm64` ou `ARCH=x86_64` compila só para um chip, o que o Qt do Homebrew
exige. Assinatura e notarização estão em
[docs/technical/releasing.md](docs/technical/releasing.md).

### Com Nix

Rode ou desenvolva o Mintaka usando flakes do Nix:

```sh
nix run                           # roda o aplicativo desktop
nix run .#cli                     # roda o cliente CLI
nix develop                       # entra no ambiente de desenvolvimento
```

Releases estáveis e nightlies recentes são compiladas para Linux x86_64 e
guardadas no [cache Cachix `nectarlink`](https://nectarlink.cachix.org), então
o Nix baixa em vez de compilar por uns vinte minutos. Rode uma release pela tag
dela, como `nix run github:krush-hub/mintaka/v0.1.6`, e use o cache de um de
dois jeitos:

- **Responda sim quando o Nix perguntar.** O flake nomeia o cache no
  `nixConfig` dele, e o Nix pergunta uma vez se deve confiar nele. Seu usuário
  precisa estar em `trusted-users` para isso, ou passe
  `--accept-flake-config`.
- **Ou adicione de vez** com o [Cachix](https://docs.cachix.org/installation):
  `cachix use nectarlink`. Sem o Cachix, adicione você mesmo ao
  `/etc/nix/nix.conf` (ou ao `nix.settings` do seu NixOS):

  ```
  extra-substituters = https://nectarlink.cachix.org
  extra-trusted-public-keys = nectarlink.cachix.org-1:YG7lG+pV/KJHYYSPo5KInljxLHa335kGinnOLZd1zX4=
  ```

Um build de um commit entre nightlies não está no cache e ainda compila
localmente.

## Documentação

- [Guia do usuário](docs/guide/README.md): configuração, pareamento e todos os recursos, no Windows, Linux, macOS e Android
- [Documentação técnica](docs/technical/README.md): arquitetura, modelo de segurança, protocolo, armazenamento, desempenho e builds
- [Protocolo v0](docs/protocol/v0.md) e o [registro de capacidades](docs/protocol/capabilities.md)
- [Registros de decisão de arquitetura](docs/adr) e o [sistema de design](docs/design/README.md)
- [Plano do projeto e roteiro](docs/PLAN.md)

## Perguntas e ideias

Faça perguntas, compartilhe ideias e mostre sua configuração nas
[Discussões](https://github.com/krush-hub/mintaka/discussions). Issues são para
bugs e trabalhos de recursos já combinados.

## Contribuindo

Contribuições são bem-vindas. Leia primeiro o
[CONTRIBUTING.md](CONTRIBUTING.md); para qualquer coisa maior que uma correção
pequena, abra uma issue para combinar a abordagem. As contribuições são
aceitas sob o [Developer Certificate of Origin](DCO.txt), e espera-se que
todos sigam o [Código de Conduta](CODE_OF_CONDUCT.md).

Para traduzir o Mintaka para o seu idioma, veja
[docs/translating.md](docs/translating.md).

Para relatar um problema de segurança, siga o [SECURITY.md](SECURITY.md). Por
favor, não abra uma issue pública.

## Licença

- Aplicativos desktop e Android, CLI:
  [GPL-3.0-or-later](LICENSES/GPL-3.0-or-later.txt), com uma
  [exceção para lojas de aplicativos](LICENSES/APP-STORE-EXCEPTION.md)
- Bibliotecas do núcleo: [MPL-2.0](LICENSES/MPL-2.0.txt)
- Especificação do protocolo e documentação:
  [CC BY 4.0](LICENSES/CC-BY-4.0.txt)

Veja [LICENSE](LICENSE) para saber qual licença vale onde. O nome e o logo
Mintaka são cobertos pela [política de marcas](TRADEMARKS.md).

<sub>O Mintaka é um fork do [NectarLink](https://github.com/thtbee/nectarlink),
mantido de forma independente sob as mesmas licenças.</sub>
