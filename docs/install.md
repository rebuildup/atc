# atc のインストールと更新

このガイドでは公開版の atc 3.6.0 を導入・更新します。配布元は [GitHub Releases](https://github.com/rebuildup/atc/releases) と [crates.io の `atcoder-cli`](https://crates.io/crates/atcoder-cli) です。

## サンプルを実行するための言語環境を用意する

atc が実行するのは、各問題の解答 variant が選んだ runtime です。新しく `join` する解答の既定は作業場の `runtime`（`atc init --language` で選択、既定は Rust）で、既存の問題は `src/<ラベル>.rs`（Rust）と `src/<ラベル>.py`（CPython / PyPy 共有）の実在で variant が決まります。同じ作業場で Rust と Python を問題ごとに使い分けられるので、導入する言語環境は「これから使う runtime の分だけ」で構いません。Rust の解答には Rust と Cargo、Python の解答には Python 3（CPython または PyPy）が必要です。

### Python（CPython / PyPy）で解く場合

OS 付属または [python.org](https://www.python.org/)・[PyPy](https://pypy.org/)・mise・Homebrew など、使い慣れた方法で Python 3 を用意します。atc は interpreter を自動では導入しません。

```sh
python3 --version    # CPython なら 3.x と表示
pypy3 --version      # PyPy を使う場合
```

`atc init --language python`（PyPy なら `--language pypy`）で作業場を作ると、CPython は PATH の `python` → `python3`、PyPy は `pypy3` → `pypy` の順に interpreter を探します。Rust の作業場にあとから Python の問題を足すなら `atc join <問題> --language python` で、その問題だけ Python variant になります。runtime ごとの interpreter を固定するには `.atc/python.toml` の `[interpreter]` に `python` / `pypy` のキーで書けます（[設定](settings.md)）。使う Python ライブラリは利用者が管理し、atc はパッケージを導入しません。`atc doctor` の `python-runtime` 項目で、解決した実行ファイル・実測版・公式参照版（CPython 3.13.7 / PyPy 3.11-v7.3.20）との差を確認できます。doctor は作業場で実際に使う runtime だけを検査するので、Python の問題がなければ Python は、Rust だけなら Cargo 系だけが対象です。ローカルの版が公式と違っても Python 3 での練習はでき、doctor は警告を出すだけです。

### Rust で解く場合

Windows x64 は MSVC 用の Visual Studio Build Tools で「C++ によるデスクトップ開発」を選び、MSVC の C++ ビルドツールと Windows SDK を入れます。macOS で `xcode-select -p` がエラーになる場合は、`xcode-select --install` でコマンドライン開発ツールを入れます。

[rustup.rs](https://rustup.rs/) の案内に沿って rustup を導入します。Windows で選択を求められたら MSVC 版（x64 は `x86_64-pc-windows-msvc`）を使います。セットアップ後に端末を開き直し、練習用の Rust と Cargo を確認します。以下は PowerShell でも macOS / Linux のシェルでも同じです。

```sh
rustup toolchain install 1.89.0
rustup run 1.89.0 rustc --version
rustup run 1.89.0 cargo --version
```

両方から `1.89.0` と表示されれば、練習用のツールチェーンは準備できています。atc 本体をソースからビルドするための最低バージョンは Rust 1.88 で、競技用の指定とは別です。[競技用 Rust の準備](rust-environment.md) も参照してください。README のエディター例は nvim ですが、導入は必須ではありません。

## mise または Cargo で導入する

ここでの「導入」は atc 本体のバイナリを入れる話です。すでに使っている作業場がどの版の atc で動くかは、作業場側の設定（mise なら `mise.toml` の pin）が決めます。`mise install` や `cargo install` で新しい版を入れても、既存の作業場の採用版は変わりません。作業場の版を合わせる手順は後半の「mise は作業場の設定だけを更新する」を参照してください。

mise を使う場合は、競技用の作業ディレクトリを作り、下の「mise は作業場の設定だけを更新する」に進みます。初めて導入するときは、旧版の確認を飛ばして設定ファイルを作ります。

Cargo を使うなら、crates.io に 3.6.0 があることを確認してから実行します。パッケージ名は `atcoder-cli`、実行ファイル名は `atc` です。crates.io の `atc` は別製品です。

```sh
cargo install atcoder-cli --version 3.6.0 --locked
atc --version
```

## アーカイブは照合してから展開する

公開版は [Releases](https://github.com/rebuildup/atc/releases) の同じリリースから、アーカイブと `SHA256SUMS.txt` を新しい空のダウンロード用ディレクトリに保存します。以下は v3.6.0 のファイル名です。

| OS・CPU | アーカイブ |
| --- | --- |
| macOS Apple Silicon | `atc-v3.6.0-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `atc-v3.6.0-x86_64-apple-darwin.tar.gz` |
| Linux x86_64 | `atc-v3.6.0-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x64 MSVC | `atc-v3.6.0-x86_64-pc-windows-msvc.zip` |

ダウンロードの失敗、該当行の欠落、SHA-256 の不一致があれば、そこで止めます。展開や配置はせず、配布元とファイル名を確認して取り直してください。

### macOS / Linux

ダウンロード用ディレクトリで実行します。例は Apple Silicon です。Intel Mac や Linux では `archive` の名前を表に合わせます。

```sh
archive=atc-v3.6.0-aarch64-apple-darwin.tar.gz
sums=SHA256SUMS.txt
(
  set -e
  line=$(awk -v name="$archive" '$2 == name || $2 == "*" name { print; n++ } END { if (n != 1) exit 1 }' "$sums")
  if command -v shasum >/dev/null 2>&1; then
    printf '%s\n' "$line" | shasum -a 256 -c -
  else
    printf '%s\n' "$line" | sha256sum -c -
  fi
  mkdir extracted
  tar -xzf "$archive" -C extracted
  ./extracted/atc --version
)
```

`OK` と `atc 3.6.0` を確認した後、次は新規導入の例です。すでに同名ファイルがある場合は、置き換える前に下の更新手順を読んでください。`export` はこのシェルだけに効きます。次回も使うなら、普段使うシェルの起動設定で同じディレクトリを PATH に加えます。

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 extracted/atc "$HOME/.local/bin/atc"
export PATH="$HOME/.local/bin:$PATH"
command -v atc
atc --version
```

### Windows PowerShell

ダウンロード用ディレクトリで実行します。該当行がちょうど 1 件あり、ハッシュが一致したときだけ展開します。

```powershell
$ErrorActionPreference = 'Stop'
$archive = 'atc-v3.6.0-x86_64-pc-windows-msvc.zip'
$sums = 'SHA256SUMS.txt'
$name = [regex]::Escape($archive)
$rows = @(Get-Content -LiteralPath $sums | Where-Object { $_ -match "^[0-9a-f]{64}\s+\*?$name$" })
if ($rows.Count -ne 1) { throw '照合する行が見つからないか、複数あります。展開しません。' }
$expected = ($rows[0] -split '\s+')[0]
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $expected) {
    throw 'SHA-256 が一致しません。展開しません。'
}
New-Item -ItemType Directory -Path .\extracted
Expand-Archive -LiteralPath $archive -DestinationPath .\extracted
.\extracted\atc.exe --version
```

`atc 3.6.0` を確認した後、次は新規導入の例です。PATH はこの PowerShell にだけ設定します。次回も使うなら、Windows のユーザー環境変数 `Path` に実在する `$bin` のパスを追加します。

```powershell
$bin = Join-Path $HOME 'bin'
New-Item -ItemType Directory -Path $bin -Force | Out-Null
Copy-Item .\extracted\atc.exe $bin
$env:Path = "$bin;$env:Path"
Get-Command atc
atc --version
```

## mise は作業場の設定だけを更新する

`github:rebuildup/ac` と `github:rebuildup/atc` のどちらで `latest` を使っていても、更新先は `github:rebuildup/atc@3.6.0` です。`latest` の解決結果はキャッシュや公開からの経過時間などの設定によって変わります。更新のために公開経過時間の制限を緩める必要はありません。

1. 既存の作業場（`.atc/` があるディレクトリ）を開きます。更新前に `mise config ls`、`atc --version`、`mise exec -- atc --version` を実行し、参照している設定ファイルと版を控えます。実行ファイルの候補一覧は Windows なら `Get-Command atc -All`、macOS / Linux なら `type -a atc`（`sh` では `command -v atc`）で確認できます。
2. その作業場に通常の `mise.toml` を用意します。なければエディターで新規作成し、`[tools]` を 1 行書いて保存します。既存のファイルなら、`github:rebuildup/ac` の指定だけを削除します。新名の `latest` は次のコマンドで置き換わります。atc 以外のツールや設定は残します。親ディレクトリやホームのファイル、別の場所を指すリンクは編集しません。
3. `mise use --help` に `--path` があることを確認し、下のコマンドを作業場で実行します。`--path` がなければ停止し、対応する mise を用意してから続けます。`--global` は使いません。

```sh
mise use --path ./mise.toml --pin github:rebuildup/atc@3.6.0
```

コマンドに失敗したらここで止めます。成功したら、作業場と既存のコンテストディレクトリの両方で、通常起動と mise 経由の版を確認します。PowerShell と macOS / Linux のシェルで同じコマンドを使えます。`abc081` は手元にあるコンテストに読み替え、新規導入でまだコンテストがなければ作業場だけで確認します。

```sh
atc --version
mise exec -- atc --version
cd abc081
atc --version
mise exec -- atc --version
cd ..
```

**どれか一つでも `atc 3.6.0` にならなければ、拡張を書き出し直さずに止めます。** mise 経由だけが正しい場合は、パス一覧から先に選ばれる旧バイナリやシェルの別名を確認します。mise を有効にした端末を開き直すか、その端末だけで PATH の順序を直します。コンテスト内だけ違う場合は、そのディレクトリで `mise config ls` を実行し、版を上書きする設定がないか確認します。それでも違う場合は [PATH と mise の切り分け](troubleshooting.md) を参照してください。古いファイルの削除やグローバル設定の変更は不要です。

## 更新後は解答と拡張をそれぞれ確認する

Cargo を使う場合は版を指定して入れ直します。手動配置の場合は旧バイナリを退避し、照合済みの新しいバイナリを使います。どちらも作業場は作り直さず、通常の `atc --version` が `atc 3.6.0` になるまで先に進みません。

版がそろったら、作業場で `atc doctor` と、いつもの `atc test <問題>` を実行します。解答・設定・認証はそのままです。既存コンテストの Cargo 設定を変える必要がある場合だけ、[Rust 環境の差分確認](rust-environment.md)を行います。

拡張を使っている場合は、同じ作業場で `atc extension` を実行します。`.atc/browser-extension/manifest.json` をエディターで開き、`"version": "3.6.0"` を確認します。次にブラウザーの拡張一覧で、すでに読み込んでいる同じ作業場の拡張を再読み込みします。AtCoder のタブも再読み込みし、[拡張のポップアップ](browser.md)に `バージョン 3.6.0` と出ることを確認します。ディスク上の版が合っていても、ブラウザーで有効な版や提出できるかどうかは `doctor` では確認できません。
