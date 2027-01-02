# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) ·
[Français](README.fr.md) · [Italiano](README.it.md) · **Português** · [日本語](README.ja.md)

**A forma mais fácil de jogar Kingdom Hearts com mods no PC.** Adicione os mods de que gosta, prima
**Jogar** e já está. Quer voltar ao jogo original? Jogue sem mods e fica tudo como estava.

![A sua biblioteca, com todos os jogos](../screenshots/library.png)

> [!WARNING]
> O Moogle Workshop ainda está nas primeiras versões. Faça uma cópia dos seus jogos guardados e não
> estranhe se algum mod ainda não funcionar.

## Transferir

Transfira a [versão mais recente](https://github.com/Yokimitsuro/moogle-workshop/releases/latest)
para o seu sistema:

| Sistema | Ficheiro |
|---|---|
| Windows 10 e 11 | `windows-setup.exe`, ou `moogle-workshop-desktop.exe` se preferir não instalar nada |
| Linux e Steam Deck | `linux.AppImage` |
| macOS | `macos-arm64.dmg`, ou `macos-x64.dmg` se o seu Mac for Intel |

A partir daí, a própria aplicação avisa quando sai uma versão nova e atualiza-se com um clique.

- **Windows:** se aparecer um aviso a dizer que a aplicação não é reconhecida, prima *Mais informações*
  e depois *Executar mesmo assim*. Se usar o `.exe` sem instalador, deixe-o numa pasta à parte e não
  lhe mude o nome.
- **Linux e Steam Deck:** dê permissão de execução ao ficheiro e abra-o. Funciona com os seus jogos da
  Steam e com os da Epic que tiver no [Heroic](https://heroicgameslauncher.com/). Antes de usar mods,
  abra cada coleção a partir de lá pelo menos uma vez. Ainda não foi experimentado numa Steam Deck a
  sério.
- **macOS:** funciona com os jogos da Steam e da Epic que tiver no
  [CrossOver](https://www.codeweavers.com/crossover), e com os da Epic que tiver no Heroic. Antes de
  usar mods, abra cada coleção a partir de lá pelo menos uma vez. [Ainda não foi experimentado com os
  jogos verdadeiros](../mac.md): se o experimentar, [diga-nos como correu](https://github.com/Yokimitsuro/moogle-workshop/issues).

## Como se usa

1. **Abra-o.** Encontra sozinho os seus jogos da Steam e da Epic. Se faltar algum, escolha a pasta dele
   nas **Definições**.
2. **Adicione mods** a partir do catálogo, com um link do GitHub ou com um ficheiro que tenha
   transferido.
3. **Crie um perfil** e ponha lá os mods que quiser.
4. **Prima Jogar.** O Moogle Workshop prepara o jogo e abre-o.

## O que mais pode fazer

- **Ter vários perfis por jogo**, cada um com os seus mods, a sua ordem e as suas opções.
- **Saber se dois mods entram em conflito.** O perfil avisa, e ganha o que estiver mais acima na lista.
- **Manter os mods em dia.** Fica a saber quando sai uma versão nova, e só se transfere o que mudou.
- **Descobrir mods** no catálogo, que também o leva à página de cada jogo no Nexus Mods.
- **Aproveitar os mods que já tem.** Funcionam os que trazem um `mod.yml` e os patches do
  KHPCPatchManager, sem instalar mais nada.
- **Editar os seus jogos guardados** e levá-los de um lado para o outro: Steam, Epic, Microsoft Store, Switch, PS2, PS3,
  PS4, PSP, DS ou GBA. É novidade, e os das consolas [ainda não foram testados](../save-editor.md).
- **Pô-lo ao seu gosto.** Rato, teclado ou comando, sete idiomas e dezasseis temas, ou uma imagem de fundo
  sua.

| Perfis | Temas |
|---|---|
| ![Um perfil que avisa que dois dos seus mods entram em conflito](../screenshots/profiles.png) | ![Alguns dos temas, nas Definições](../screenshots/settings.png) |
| **Criar mods** | **Ferramentas** |
| ![A criar um mod com os ficheiros de um jogo](../screenshots/create.png) | ![Ferramentas feitas pela comunidade](../screenshots/tools.png) |

## Jogos

| Jogo | Mods |
|---|---|
| **HD 1.5+2.5:** Final Mix, Re:Chain of Memories, II Final Mix e Birth by Sleep | Sim |
| **HD 2.8:** Dream Drop Distance e 0.2 | Sim |
| **Kingdom Hearts III** e Re Mind | Sim |
| **358/2 Days** e **coded**, os ports para PC | Sim, no Windows |
| **358/2 Days** e **Re:coded**, os jogos de DS | Sim, com o KHMelonMix e a sua própria ROM |
| **Melody of Memory** | Sim |

O KHMelonMix é um emulador. Pode instalá-lo nas **Definições**, tal como o port de 358/2 Days. Nunca
se transferem ROMs.

## Perguntas frequentes

**Pode estragar-me o jogo?**
Não deveria: antes de mexer num ficheiro, guarda uma cópia do original. Para os recuperar, jogue sem
mods ou prima **Restaurar originais** nas **Definições**.

**Os mods são seguros?**
São publicados pelos autores e ninguém os revê antes, por isso use os de pessoas em quem confia. Se um
mod trouxer código próprio (scripts ou ficheiros DLL), a aplicação pergunta-lhe antes de o executar.

**Onde estão os meus mods? Posso mudá-los de sítio?**
Na sua pasta de utilizador. Se ocuparem demasiado, leve-os para outro disco em **Definições › Pasta dos
mods**. Com as ferramentas é igual: **Definições › Pasta das ferramentas**.

**Tenho o mesmo jogo na Steam e na Epic. Qual é que é usado?**
O que quiser: cada perfil pode usar uma instalação diferente.

**Posso jogar com o Archipelago?**
Sim, em Kingdom Hearts, Kingdom Hearts II e Birth by Sleep. Prima **Adicionar seed** e escolha o seu
ficheiro: cada seed tem o seu próprio perfil e os seus próprios jogos guardados, com os mods de que
precisa já em ordem. [Veja como se faz](../archipelago.md).

**Posso ter jogos guardados à parte para um mod?**
Sim. Em **Perfis**, marque **Jogos salvos só para este perfil**: os seus não são alterados e voltam
quando fecha o jogo. [Saiba mais](../profile-saves.md).

**Há um mod que não funciona.**
Veja primeiro [o que funciona em cada jogo](../compatibility-matrix.md). Se devia funcionar,
[diga-nos](https://github.com/Yokimitsuro/moogle-workshop/issues) qual é o mod e de que jogo é.

## Crie os seus próprios mods

Em **Criar mods**, extraia os ficheiros de um jogo, altere o que quiser com os programas do costume e
prima **Procurar as minhas alterações**. A aplicação junta tudo o que mudou e prepara-lhe o mod, pronto
a partilhar.

Os ficheiros de KH III, 0.2 e Melody of Memory estão cifrados. Para os extrair precisa da chave do
jogo, que a aplicação não inclui. Se já tem os seus ficheiros, pode usá-los diretamente.

Em **Ferramentas** há visualizadores, editores e outros programas feitos pela comunidade. Alguns
instalam-se e atualizam-se logo ali, e os outros levam-no à página deles.

- [Guia para criar um mod](../making-mods.md), passo a passo
- [Guia para publicar uma ferramenta](../making-tools.md), para que se possa instalar a partir daí
- [Como fazer aparecer o seu mod ou a sua ferramenta na aplicação](../publishing.md)

## Saber mais

Estas páginas e os guias estão em inglês.

- [Colaborar](../../CONTRIBUTING.md): ideias, erros, traduções e código
- [Documentação](../README.md): como funciona por dentro
- [Segurança](../../SECURITY.md): o que fazer se encontrar uma falha de segurança
- [Licença](../../LICENSE): é grátis e pode ajudar a melhorá-lo. Para o publicar noutro sítio ou usar o
  código noutro projeto, é preciso pedir autorização

---

É um projeto da comunidade, sem ligação à Square Enix nem à Disney, a quem pertencem Kingdom Hearts e as
imagens dos temas. Os mods das capturas são exemplos.

Os mods e as ferramentas pertencem a quem os cria, e cada um tem a sua própria licença.

No desenvolvimento foram usadas ferramentas de programação com IA.
