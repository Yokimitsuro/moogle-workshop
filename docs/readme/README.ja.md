# Moogle Workshop

[English](../../README.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md) ·
[Italiano](README.it.md) · [Português](README.pt.md) · **日本語**

PC版キングダム ハーツのためのMODマネージャーです。MODを追加してプロファイルにまとめ、1つ選んで**プレイ**を押すだけです。MODなしで遊ぶときは、ゲームのファイルが元に戻ります。

これはコミュニティのプロジェクトです。スクウェア・エニックスやディズニーとは関係がなく、承認も受けていません。

![ゲームごとのカードが並ぶライブラリ](../screenshots/library.png)

> [!WARNING]
> このプロジェクトはまだ実験段階です。セーブデータのバックアップを取ってください。まだ動かないMODもあります。対応していないものが必要なMODの場合、ゲームは変更されず、理由が表示されます。

## できること

- SteamとEpicのゲーム、または選んだフォルダーのゲームを見つけます。
- カタログから、各ゲームのNexus Modsのページを開きます。
- カタログ、GitHubのリンク、`.khmod`・`.zip`・`.pak`ファイル、KHPCPatchManagerのパッチからMODを追加します。
- MODに新しいバージョンがあると知らせ、使っているすべてのプロファイルで更新します。変わったファイルだけをダウンロードします。
- `mod.yml`のあるMODを読み込みます。ほかのMODマネージャーは必要ありません。
- ゲームのファイルを抽出し、変更したファイルから[MODを作成](#modを作る)します。
- コミュニティが作った[ツール](#modを作るためのツール)をインストールし、更新します。
- ゲームごとに複数のプロファイルを持てます。MODの順番とオプションも保存されます。2つのMODが同じファイルを変更する場合は上にあるほうが優先され、プロファイルに表示されます。
- プレイを押すとゲームを準備します。必要な部分だけを変更します。
- 変更する前に、すべてのファイルのコピーを作ります。失敗したときは元に戻します。
- MODが独自のコード（LuaスクリプトやDLLファイル）を実行する前に確認します。そのコードが変わると、もう一度確認します。
- マウス、キーボード、コントローラーで操作でき、7つの言語と14のテーマがあります。自分の画像も使えます。

![MODが入ったプロファイルと、2つのMODが同じファイルを変更するときのお知らせ](../screenshots/profiles.png)

## ゲーム

| ゲーム | MOD |
|---|---|
| Kingdom Hearts Final Mix | ゲームのファイル、`mod.yml`のレシピ、Lua、DLL |
| Re:Chain of Memories | ゲームのファイル、Lua、DLL |
| Kingdom Hearts II Final Mix | ゲームのファイル、`mod.yml`のレシピ、Lua、DLL |
| Birth by Sleep Final Mix | ゲームのファイル、ARCアーカイブ、Lua、DLL |
| Dream Drop Distance HD | ゲームのファイル、Lua、DLL |
| 0.2 Birth by Sleep | `.pak`ファイル |
| Kingdom Hearts III + Re Mind | `.pak`ファイル |
| Melody of Memory | ゲームの起動のみ。MODには専用のインストーラーがあります |
| 358/2 Days（PC移植版） | MODのフォルダーと`.days`ファイル |
| coded（PC移植版） | MODのフォルダー |
| 358/2 Days | `.days`ファイル。[KHMelonMix](../khmelonmix-integration.md)と自分のROMが必要です |
| Re:coded | ゲームの起動のみ。KHMelonMixと自分のROMが必要です |

詳しくは[各ゲームで動くもの](../compatibility-matrix.md)をご覧ください。

## インストール

**Windows 10または11（64ビット）。** アプリは1つの`.exe`です。専用のフォルダーにコピーして開いてください。更新のときに名前で探すので、名前は変えないでください。インストーラーもあります。Microsoft WebView2を使います。これはWindows 11と、更新済みのWindows 10に含まれています。

**LinuxとSteam Deck。** アプリは`.AppImage`です。プログラムとしての実行を許可して開いてください。この部分は新しく、実際のSteam Deckではまだ試していません。

- Steamのゲーム（Flatpak版のSteamも可）と、[Heroic](https://heroicgameslauncher.com/)でインストールしたEpicのゲームを開きます。どのゲームも、そこで選んだProtonまたはWineのバージョンを使います。
- MODを使う前に、SteamまたはHeroicから各コレクションを一度開いてください。Steamのゲームを遊ぶときは、Steamを開いたままにしてください。
- KHMelonMixは専用のフォルダーで動きます。PC移植版はWindows用しかありません。

**macOS。** KHMelonMixを使って、DS版の358/2 Days（MODあり）とRe:codedだけを遊べます。

MODはユーザーのフォルダーに保存されます。**設定 › Modのフォルダー**で別のディスクに移せます。同じゲームが2か所にインストールされている場合は、プロファイルごとに選べます。

公開版は開いたときに新しいバージョンを探し、お知らせのボタンを押すと自動で更新されます。

## MODを作る

**MODを作成**は、変更したファイルをMODにします。モデル、画像、音は、好きなプログラムで編集してください。

1. ゲームを選んで**ゲームを抽出**を押します。ファイルは選んだフォルダーに保存され、ゲームは変更されません。
2. そのフォルダーで、変えたいファイルを変更します。
3. **変更を探す**を押します。変更したファイルだけがMODに入ります。
4. 必要なら、別の色や別の声などのオプションを追加します。プレイヤーがそれぞれオン・オフを選べます。
5. 名前、作者、バージョンを入力し、アイコンを選びます。
6. 共有用の`.khmod`ファイル、またはリポジトリ用の`mod.yml`付きフォルダーとして保存します。ライブラリに追加して試すこともできます。

![ゲームのファイルを使ってMODを作成する画面](../screenshots/create.png)

HDコレクションのゲームは、抽出すると1本あたり2～9 GB、HDの画像と音も含めると14～54 GBになります。Kingdom Hearts III、0.2、PC移植版では抽出は必要ありません。自分のファイルがあるフォルダーを選んでください。

フォルダー、オプション、制限については[MODを作る](../mod-creator.md)で説明しています。

## MODを作るためのツール

**ツール**には、コミュニティがGitHubで公開しているプログラムが表示されます。ビューアー、エディター、変換ツールなどです。ゲームで絞り込んだり、インストール済みのものだけを表示したりできます。

- 作者が準備したツールは、アプリからインストール、起動、更新、アンインストールができます。それ以外は、ページへのリンクが表示されます。
- ツールはそれぞれ専用のフォルダーに入ります。ゲームは何も変わりません。**設定 › ツールのフォルダー**で別のディスクに移せます。
- これらのプログラムは誰も審査していないので、インストールの前に確認が表示されます。信頼できるものだけをインストールしてください。

![コミュニティのツール。1つはインストール済み](../screenshots/tools.png)

### 自分のツールを載せる

GitHubのリポジトリに、トピック`moogle-workshop-tool`と、対応する各ゲームのトピックを追加してください。[MODのトピック](#自分のmodをカタログに載せる)と同じものです。

インストールできるようにするには、メインフォルダーに`tool.yml`を追加します。

```yaml
title: BBS Model Editor
description: Opens and changes the models of Birth by Sleep.
windows:
  download: BbsEditor-*.zip
  open: BbsEditor.exe
```

`download`は最新リリースのファイル名で、変わる部分を`*`にします。`open`はZIPの中のプログラムです。メインフォルダーの`icon.png`が画像になります。そのほかは[MODを作るためのツール](../tools.md)で説明しています。

## 自分のMODをカタログに載せる

GitHubのリポジトリに、`moogle-workshop`とゲームの2つのトピックを追加してください。複数のゲームで動く場合は、それぞれのトピックを追加してください。

| トピック | ゲーム |
|---|---|
| `kh1` | Kingdom Hearts Final Mix |
| `recom` | Re:Chain of Memories |
| `kh2` | Kingdom Hearts II Final Mix |
| `bbs` | Birth by Sleep Final Mix |
| `kh3d` | Dream Drop Distance HD |
| `kh02` | 0.2 Birth by Sleep |
| `kh3` | Kingdom Hearts III |
| `khmom` | Melody of Memory |
| `khdays` | 358/2 Days（PC移植版とDS版） |
| `khcoded` | coded（PC移植版） |
| `khrecoded` | Re:coded |
| `khml` | Missing-Link |

メインフォルダーに`mod.yml`があれば、アプリからMODを追加できます。ない場合は、カタログにページへのリンクが表示されます。PC移植版のMODには必要ありません。[専用のページ](../ports-adapter.md)で説明しているとおり、フォルダーだけで十分です。

![設定のテーマと言語](../screenshots/settings.png)

画面の画像ではサンプルのMODを使っています。テーマの画像はアプリに含まれており、権利はスクウェア・エニックスとディズニーにあります。

## ビルドする

Rust 1.98.0、Node.js 24.20.0、pnpm 11.24.0が必要です。

```sh
corepack enable
corepack prepare pnpm@11.24.0 --activate
pnpm --dir apps/desktop install --frozen-lockfile
pnpm --dir apps/desktop tauri build --no-bundle
```

結果は`target/release/moogle-workshop-desktop.exe`です。変更をすぐに確認しながら画面を作るときは、`pnpm --dir apps/desktop tauri:dev`を使います。

変更を送る前に、次を実行してください。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm --dir apps/desktop build
pnpm --dir apps/desktop test
```

GitHubはWindows、Linux、macOSで同じチェックを行います。`main`へのプッシュがチェックに合格すると、新しいバージョンも公開されます。[リリースと更新](../release-and-updates.md)をご覧ください。

## コードの構成

| フォルダー | 内容 |
|---|---|
| `crates/` | 小さなRustライブラリに分かれたロジック：形式、ゲーム、プロファイル、ストア、インストール |
| `apps/desktop/src/` | 画面。アプリの部分ごとにフォルダーがあります |
| `apps/desktop/src-tauri/` | アプリのネイティブ部分 |
| `apps/cli/` | チェック用のコマンドラインツール |
| `docs/` | 各部分のしくみ |

まずは[アーキテクチャ](../architecture.md)をご覧ください。すべてのページは[ドキュメントの目次](../README.md)にあります（英語）。特に役立つページ：

- [プレイがプロファイルを準備するしくみ](../profile-play-workflow.md)
- [ファイルのインストールと復元](../filesystem-transactions.md)
- [MODの入手元](../external-mod-sources.md)
- [`mod.yml`との互換性](../legacy-repository-compat.md)
- [`.khmod`形式](../khmod-format.md)
- [LuaスクリプトとDLLファイル](../lua-backend-integration.md)
- [コントローラー](../controller-navigation.md)と[言語](../localization.md)

コードは、公開されている資料とファイルの動作をもとに書かれています。ほかのMODマネージャーのコードはコピーしていません。[クリーンルームの方針](../clean-room-policy.md)をご覧ください。

このプロジェクトの制作には、AIを利用したコーディングツールが役立ちました。
