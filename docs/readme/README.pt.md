# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md) ·
[Italiano](README.it.md) · **Português** · [日本語](README.ja.md)

Um gestor de mods para as versões de PC de Kingdom Hearts. Adicione mods, junte-os em perfis, escolha
um e prima **Jogar**. Os ficheiros do jogo voltam ao seu lugar quando joga sem mods.

É um projeto da comunidade. Não está afiliado à Square Enix nem à Disney, nem é aprovado por elas.

![Biblioteca com um cartão para cada jogo](../screenshots/library.png)

> [!WARNING]
> O projeto ainda é experimental. Faça uma cópia das suas gravações, e conte com que alguns mods ainda
> não funcionem. Se um mod precisar de algo que não é suportado, o jogo não é alterado e a aplicação
> diz porquê.

## O que faz

- Encontra os seus jogos no Steam e na Epic, ou na pasta que escolher.
- Abre a partir do catálogo a página de cada jogo no Nexus Mods.
- Adiciona mods do catálogo, de uma ligação do GitHub, de um ficheiro `.khmod`, `.zip` ou `.pak`, ou de
  um patch do KHPCPatchManager.
- Avisa quando um mod tem uma versão nova, e atualiza-o em todos os seus perfis. Só transfere os
  ficheiros que mudam.
- Lê os mods com um `mod.yml`. Não é preciso instalar nenhum outro gestor.
- Extrai os ficheiros de um jogo e [cria um mod](#criar-um-mod) com os que alterar.
- Instala e atualiza as [ferramentas](#ferramentas-para-criar-mods) feitas pela comunidade.
- Guarda vários perfis para cada jogo, com a ordem e as opções de cada mod. Se dois mods alterarem o
  mesmo ficheiro, ganha o que está mais acima, e o perfil avisa.
- Prepara o jogo quando prime Jogar, e só altera o necessário.
- Faz uma cópia de cada ficheiro antes de o alterar. Se algo falhar, volta atrás.
- Pergunta antes de um mod executar o seu próprio código (scripts Lua ou ficheiros DLL), e volta a
  perguntar se esse código mudar.
- Funciona com rato, teclado ou comando, em sete idiomas e com catorze temas. Também pode usar a sua
  própria imagem.

![Perfis com os seus mods, e um aviso quando dois deles alteram os mesmos ficheiros](../screenshots/profiles.png)

## Jogos

| Jogo | Mods |
|---|---|
| Kingdom Hearts Final Mix | Ficheiros do jogo, receitas `mod.yml`, Lua e DLL |
| Re:Chain of Memories | Ficheiros do jogo, Lua e DLL |
| Kingdom Hearts II Final Mix | Ficheiros do jogo, receitas `mod.yml`, Lua e DLL |
| Birth by Sleep Final Mix | Ficheiros do jogo, arquivos ARC, Lua e DLL |
| Dream Drop Distance HD | Ficheiros do jogo, Lua e DLL |
| 0.2 Birth by Sleep | Ficheiros `.pak` |
| Kingdom Hearts III + Re Mind | Ficheiros `.pak` |
| Melody of Memory | Só abre o jogo; os seus mods têm o seu próprio instalador |
| 358/2 Days, port para PC | Pastas de mods e ficheiros `.days` |
| coded, port para PC | Pastas de mods |
| 358/2 Days | Ficheiros `.days`, com o [KHMelonMix](../khmelonmix-integration.md) e a sua própria ROM |
| Re:coded | Só abre o jogo, com o KHMelonMix e a sua própria ROM |

Veja [o que funciona em cada jogo](../compatibility-matrix.md) para saber os detalhes.

## Instalar

**Windows 10 ou 11 (64 bits).** A aplicação é um único `.exe`: copie-o para uma pasta só dele e abra-o.
Não lhe mude o nome, porque as atualizações procuram-no. Também há um instalador. Usa o Microsoft
WebView2, que vem com o Windows 11 e com as versões atualizadas do Windows 10.

**Linux e Steam Deck.** A aplicação é um `.AppImage`: permita que seja executado como um programa e
abra-o. Esta parte é nova e ainda não foi testada numa Steam Deck real.

- Abre os jogos do Steam, também quando o Steam vem do Flatpak, e os jogos da Epic que instalou com o
  [Heroic](https://heroicgameslauncher.com/). Cada jogo usa a versão do Proton ou do Wine que lá
  escolheu.
- Abra uma vez cada coleção a partir do Steam ou do Heroic antes de usar mods. Para jogar os jogos do
  Steam, deixe o Steam aberto.
- O KHMelonMix funciona numa pasta só dele. Os ports para PC só existem para Windows.

**macOS.** Só se pode jogar as versões de DS de 358/2 Days, com mods, e de Re:coded, com o KHMelonMix.

Os seus mods ficam na pasta do seu utilizador. **Definições › Pasta dos mods** muda-os para outro disco.
Se um jogo estiver instalado duas vezes, cada perfil pode escolher a sua instalação.

As versões publicadas procuram uma nova ao abrir, e atualizam-se sozinhas quando prime o botão do aviso.

## Criar um mod

**Criar mods** transforma num mod os ficheiros que alterar. Os modelos, as imagens e os sons editam-se
com os programas que preferir.

1. Escolha o jogo e prima **Extrair jogo**. Os seus ficheiros são guardados na pasta que escolher, e o
   jogo não é alterado.
2. Altere os ficheiros que quiser nessa pasta.
3. Prima **Procurar as minhas alterações**. Para o mod só vão os ficheiros que alterou.
4. Adicione opções se quiser, como outra cor ou outras vozes. Cada jogador ativa-as ou desativa-as.
5. Escreva o nome, o autor e a versão, e escolha um ícone.
6. Guarde-o como um ficheiro `.khmod` para o partilhar, ou como uma pasta com um `mod.yml` para o seu
   repositório. Também pode adicioná-lo à sua biblioteca para o experimentar.

![Criar um mod com os ficheiros de um jogo](../screenshots/create.png)

Cada jogo das coleções HD ocupa de 2 a 9 GB depois de extraído, ou de 14 a 54 GB com as imagens e os sons
HD. Kingdom Hearts III, 0.2 e os ports para PC não precisam disso: escolha a pasta com os seus ficheiros.

[Criar um mod](../mod-creator.md) explica as pastas, as opções e os limites.

## Ferramentas para criar mods

**Ferramentas** mostra os programas que a comunidade publica no GitHub: visualizadores, editores,
conversores… Pode filtrá-los por jogo, e ver só os que tem instalados.

- Se o autor a preparou, uma ferramenta instala-se, abre-se, atualiza-se e desinstala-se a partir da
  aplicação. Se não, há uma ligação para a sua página.
- Cada ferramenta fica numa pasta só dela. Nada muda nos jogos.
  **Definições › Pasta das ferramentas** muda-as para outro disco.
- Ninguém revê estes programas, por isso a aplicação pergunta antes de instalar um. Instale só os que lhe
  derem confiança.

![Ferramentas da comunidade, uma delas instalada](../screenshots/tools.png)

### Mostre a sua ferramenta

Adicione ao seu repositório do GitHub o tópico `moogle-workshop-tool`, e o de cada jogo com que funciona.
São os mesmos que [os dos mods](#mostre-o-seu-mod-no-catálogo).

Para que se possa instalar, adicione um `tool.yml` à pasta principal:

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download` é o nome de um ficheiro da sua última versão, com `*` na parte que muda. `open` é o programa
dentro do ZIP. Um `icon.png` na pasta principal é a sua imagem.
[Ferramentas para criar mods](../tools.md) explica tudo o resto.

## Mostre o seu mod no catálogo

Adicione dois tópicos ao seu repositório do GitHub: `moogle-workshop` e o do jogo. Se funcionar em vários
jogos, adicione o de cada um.

| Tópico | Jogo |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days, port para PC e DS |
| `khcoded` | coded, port para PC |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

Com um `mod.yml` na pasta principal, o mod pode ser adicionado a partir da aplicação. Sem ele, o catálogo
tem uma ligação para a sua página. Os mods dos ports para PC não precisam dele: bastam as pastas, como
explica [a sua página](../ports-adapter.md).

![Temas e idiomas nas definições](../screenshots/settings.png)

As capturas usam mods de exemplo. As imagens dos temas vêm com a aplicação e pertencem aos seus donos,
Square Enix e Disney.

## Compilar

Precisa de Rust 1.98.0, Node.js 24.20.0 e pnpm 11.24.0.

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

O resultado é `target/release/moogle-workshop-desktop.exe`. Para trabalhar na interface e ver logo as
alterações, use `pnpm --dir apps/desktop tauri:dev`.

Antes de enviar uma alteração:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

O GitHub faz as mesmas verificações no Windows, no Linux e no macOS. Um envio para `main` que as passe
também publica uma versão; veja [versões e atualizações](../release-and-updates.md).

## Como o código está organizado

| Pasta | Conteúdo |
|---|---|
| `crates/` | A lógica, em pequenas bibliotecas de Rust: formatos, jogos, perfis, lojas e instalação |
| `apps/desktop/src/` | A interface, com uma pasta para cada parte da aplicação |
| `apps/desktop/src-tauri/` | A parte nativa da aplicação |
| `apps/cli/` | Uma ferramenta de linha de comandos para fazer verificações |
| `docs/` | Como funciona cada parte |

Comece pela [arquitetura](../architecture.md). O [índice da documentação](../README.md) tem todas as
páginas, em inglês. As mais úteis:

- [Como Jogar prepara um perfil](../profile-play-workflow.md)
- [Como os ficheiros são instalados e repostos](../filesystem-transactions.md)
- [De onde podem vir os mods](../external-mod-sources.md)
- [Compatibilidade com `mod.yml`](../legacy-repository-compat.md)
- [O formato `.khmod`](../khmod-format.md)
- [Scripts Lua e ficheiros DLL](../lua-backend-integration.md)
- [Comando](../controller-navigation.md) e [idiomas](../localization.md)

O código é escrito a partir de documentação pública e do comportamento dos ficheiros. O código de outros
gestores de mods não é copiado; veja a [política de sala limpa](../clean-room-policy.md).

Ferramentas de programação assistida por IA ajudaram a tornar isto possível.
