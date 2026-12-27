# atc のインストールと更新

このガイドは atc 3.3.0 向けです。公開状況は [GitHub Releases](https://github.com/rebuildup/atc/releases) と [crates.io の `atcoder-cli`](https://crates.io/crates/atcoder-cli) で確認してください。公開前に試す場合は、下の「公開前に 3.3.0 を試す」を使います。

## サンプルを実行するために Rust と Cargo を用意する

Windows x64 は MSVC 用の Visual Studio Build Tools で「C++ によるデスクトップ開発」を選び、MSVC の C++ ビルドツールと Windows SDK を入れます。macOS で `xcode-select -p` がエラーになる場合は、`xcode-select --install` でコマンドライン開発ツールを入れます。

[rustup.rs](https://rustup.rs/) の案内に沿って rustup を導入します。Windows で選択を求められたら MSVC 版（x64 は `x86_64-pc-windows-msvc`）を使います。セットアップ後に端末を開き直し、練習用の Rust と Cargo を確認します。以下は PowerShell でも macOS / Linux のシェルでも同じです。

```sh
rustup toolchain install 1.89.0
rustup run 1.89.0 rustc --version
rustup run 1.89.0 cargo --version
```

両方から `1.89.0` と表示されれば、練習用のツールチェーンは準備できています。atc 本体をソースからビルドするための最低バージョンは Rust 1.88 で、競技用の指定とは別です。[競技用 Rust の準備](rust-environment.md) も参照してください。README のエディター例は nvim ですが、導入は必須ではありません。

## 公開後：mise または Cargo で導入する

mise を使うなら、競技用の作業ディレクトリで次を実行します。プロジェクトの設定に atc の版が記録されます。

```sh
mise use github:rebuildup/atc@3.3.0
mise exec -- atc --version
```

通常のシェルでも `atc --version` が `atc 3.3.0` になることを確認します。違う場合は [PATH と mise の切り分け](troubleshooting.md) を参照してください。

Cargo を使うなら、crates.io に 3.3.0 があることを確認してから実行します。パッケージ名は `atcoder-cli`、実行ファイル名は `atc` です。crates.io の `atc` は別製品です。

```sh
cargo install atcoder-cli --version 3.3.0 --locked
atc --version
```

## アーカイブは照合してから展開する

公開版は [Releases](https://github.com/rebuildup/atc/releases) の同じリリースから、アーカイブと `SHA256SUMS.txt` を新しい空のダウンロード用ディレクトリに保存します。以下は公開後の v3.3.0 のファイル名です。

| OS・CPU | アーカイブ |
| --- | --- |
| macOS Apple Silicon | `atc-v3.3.0-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `atc-v3.3.0-x86_64-apple-darwin.tar.gz` |
| Linux x86_64 | `atc-v3.3.0-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x64 MSVC | `atc-v3.3.0-x86_64-pc-windows-msvc.zip` |

ダウンロードの失敗、該当行の欠落、SHA-256 の不一致があれば、そこで止めます。展開や配置はせず、配布元とファイル名を確認して取り直してください。候補版を使う場合も、候補アーカイブ名と `sums.txt` に置き換えて同じ照合を行います。

### macOS / Linux

ダウンロード用ディレクトリで実行します。例は Apple Silicon です。Intel Mac や Linux では `archive` の名前を表に合わせます。

```sh
archive=atc-v3.3.0-aarch64-apple-darwin.tar.gz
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

`OK` と `atc 3.3.0` を確認した後、次は新規導入の例です。すでに同名ファイルがある場合は、置き換える前に下の更新手順を読んでください。`export` はこのシェルだけに効きます。次回も使うなら、普段使うシェルの起動設定で同じディレクトリを PATH に加えます。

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
$archive = 'atc-v3.3.0-x86_64-pc-windows-msvc.zip'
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

`atc 3.3.0` を確認した後、次は新規導入の例です。PATH はこの PowerShell にだけ設定します。次回も使うなら、Windows のユーザー環境変数 `Path` に実在する `$bin` のパスを追加します。

```powershell
$bin = Join-Path $HOME 'bin'
New-Item -ItemType Directory -Path $bin -Force | Out-Null
Copy-Item .\extracted\atc.exe $bin
$env:Path = "$bin;$env:Path"
Get-Command atc
atc --version
```

## 公開前に 3.3.0 を試す

公開版がまだないときは、[GitHub Actions の候補ビルド](https://github.com/rebuildup/atc/actions/runs/52059656206) を使えます。ソースは `d87deb66f3e67b8be20656256cf810ea017d1a88` です。実行ファイルの表示は `atc 3.3.0` ですが、公式のリリース配布物ではありません。GitHub にサインイン済みのブラウザーなら実行ページの「Artifacts」から対象を一つ選べます。GitHub CLI が認証済みなら、下のコマンドで対象を一つ取得します。AtCoder へのログインは不要です。

### macOS Apple Silicon の候補を確認する

空のダウンロード用ディレクトリで実行します。Intel Mac なら `aarch64-apple-darwin` の 2 箇所を `x86_64-apple-darwin`、Linux x86_64 なら `x86_64-unknown-linux-gnu` に置き換えます。

```sh
(
  set -e
  gh run download 52059656206 -R rebuildup/atc -n atc-candidate-d87deb66f3e67b8be20656256cf810ea017d1a88-aarch64-apple-darwin -D candidate-posix
  cd candidate-posix
  archive=atc-d87deb66f3e67b8be20656256cf810ea017d1a88-aarch64-apple-darwin.tar.gz
  sums=sums.txt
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

`OK` と `atc 3.3.0` の両方が出たら、同じ端末で次を実行します。候補は展開先から実行するので、すでにある atc を上書きしません。この端末から練習用の作業ディレクトリへ移動してください。

```sh
cd candidate-posix
export PATH="$PWD/extracted:$PATH"
command -v atc
atc --version
```

### Windows x64 の候補を確認する

空のダウンロード用ディレクトリを開いた PowerShell で実行します。照合するのは GitHub Actions の成果物の中にある ZIP と `sums.txt` です。

ブラウザーで成果物を取得済みなら、まず Actions がダウンロードした外側の ZIP を展開します。ダウンロード用ディレクトリの `candidate-windows` に、内側の `atc-d87deb66f3e67b8be20656256cf810ea017d1a88-x86_64-pc-windows-msvc.zip` と `sums.txt` を置きます。PowerShell は `candidate-windows` の親で開き、下の `$ErrorActionPreference` の行を実行してから、`gh run download` とその直後の `$LASTEXITCODE` の確認を飛ばして `Set-Location .\candidate-windows` から続けます。内側の ZIP は照合が済むまで展開しません。

```powershell
$ErrorActionPreference = 'Stop'
gh run download 52059656206 -R rebuildup/atc -n atc-candidate-d87deb66f3e67b8be20656256cf810ea017d1a88-x86_64-pc-windows-msvc -D candidate-windows
if ($LASTEXITCODE -ne 0) { throw '候補を取得できませんでした。展開しません。' }
Set-Location .\candidate-windows
$archive = 'atc-d87deb66f3e67b8be20656256cf810ea017d1a88-x86_64-pc-windows-msvc.zip'
$sums = 'sums.txt'
$name = [regex]::Escape($archive)
$rows = @(Get-Content -LiteralPath $sums | Where-Object { $_ -match "^[0-9a-f]{64}\s+\*?$name$" })
if ($rows.Count -ne 1) { throw '照合する行が見つからないか、複数あります。展開しません。' }
$expected = ($rows[0] -split '\s+')[0]
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $expected) {
    throw 'SHA-256 が一致しません。展開しません。'
}
New-Item -ItemType Directory -Path .\extracted
Expand-Archive -LiteralPath $archive -DestinationPath .\extracted
$version = .\extracted\atc.exe --version
if ($LASTEXITCODE -ne 0 -or $version -ne 'atc 3.3.0') { throw '候補のバージョンを確認できません。' }
$env:Path = "$(Resolve-Path .\extracted);$env:Path"
Get-Command atc
atc --version
```

`Get-Command atc` が `extracted` 内の `atc.exe` を指していれば、その PowerShell で候補を使えます。既存の atc は上書きしません。同じ PowerShell で練習用の作業ディレクトリへ移動してください。

### 成果物を取得できない場合はソースから用意する

成果物の期限が切れている、あるいは GitHub アカウントを使わない場合は、新しいディレクトリにソースを取得して同じ版をビルドできます。Windows ではビルドに MSVC の C++ ツールと Windows SDK が必要です。

```sh
git clone https://github.com/rebuildup/atc.git atc-3.3.0-source
cd atc-3.3.0-source
git checkout --detach d87deb66f3e67b8be20656256cf810ea017d1a88
cargo build --release --locked
```

生成される `target/release/atc`（Windows は `target/release/atc.exe`）を、上と同じように PATH 上の実在するディレクトリへ配置します。別の `atc` と混ざらないように、パスとバージョンの両方を確認してください。

## 3.2.0 から更新しても解答はそのまま使う

作業場は作り直さず、先に旧バイナリの場所とバージョンを控えます。mise は作業場の版指定を更新し、Cargo は版を指定して入れ直します。手動配置なら旧ファイルを退避し、検証済みの新しいバイナリだけを配置します。いずれも `atc --version` が `atc 3.3.0` になってから、既存の作業場で `atc init`、`atc doctor`、いつもの `atc test <問題>` を試します。`init` はない初期ファイルを補い、既存の解答・雛形は上書きしません。

既存コンテストの Cargo 設定はバイナリと一緒には更新されません。変更が必要なときだけ [Rust 環境の差分確認](rust-environment.md) を行ってください。拡張を使う場合は `atc extension` で書き出し直し、[ブラウザー側で再読み込み](browser.md) します。
