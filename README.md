# atc

atc は、AtCoder の Rust / Python 解答をターミナルで試すためのツールです。問題文はブラウザーで読み、解答はいつものエディターで書けます。atc はサンプルの取得と実行、入出力の比較、提出と判定の確認を受け持ちます。

| やりたいこと | 読むところ |
| --- | --- |
| 公開版 3.6.0 を入れる・旧版から更新する | [インストールと更新](docs/install.md)（mise・Cargo・アーカイブ） |
| ログインせずにまず試す | 下の「すぐ試す」・[ABC081 B の練習](docs/practice.md) |
| 競技前に公式 Rust と依存を用意する | [競技用 Rust の準備](docs/rust-environment.md) |
| 普段はコマンドや TUI で回す | [CLI](docs/cli.md)・[TUI](docs/tui.md)・[設定](docs/settings.md) |
| ブラウザー拡張を使う・提出前に確認する | [ブラウザー連携と提出](docs/browser.md) |
| 途中で詰まった | [症状から探す](docs/troubleshooting.md) |

mise で `github:rebuildup/ac` や `github:rebuildup/atc` の `latest` を使っている場合は、[作業場だけを更新する手順](docs/install.md#mise-は作業場の設定だけを更新する)で公開版 `3.6.0` を明示します。作業場とコンテストの両方で通常起動と `mise exec` が同じ版になるまで、拡張は書き出し直さないでください。

## すぐ試す

空の作業ディレクトリで ABC081 B を試します。ログインも提出も行いません。macOS・Linux のシェルでも Windows の PowerShell でも、以下の操作は同じです。既存の作業場の外で、まだ存在しない `atcoder` を作ります。

```sh
mkdir atcoder
cd atcoder
```

解答言語は Rust（既定）か Python（CPython / PyPy）から選びます。Rust を入れずに進めるなら `atc init --language python`（PyPy なら `--language pypy`）で、Python 3 だけあれば先へ進めます。Rust で進めるなら、Rust と Cargo がなければ [導入手順](docs/install.md) で先に準備します。Cargo やアーカイブで atc を入れる場合も先に済ませます。mise を使う場合は、下の `cd` の後にそのディレクトリで版を指定します。

```sh
atc init                  # Python なら atc init --language python
atc doctor
```

`atc --version` で `atc 3.6.0` を確認してから初期化します。`initialized atc workspace` と出たら `.atc/` ができています。`doctor` に `FAIL` があれば先にその行を直します。Rust の作業場で競技用 Rust 1.89.0 が未導入なら、rustup を入れたシェルで `rustup toolchain install 1.89.0` を実行してください。Windows でリンカーが見つからない場合は [MSVC の準備](docs/troubleshooting.md) を確認します。`doctor` はその作業場で実際に使う runtime だけを検査するので、Python の作業場で Cargo が `FAIL` になることはありません。

空の作業場では、参加済みの問題がない、未ログイン、拡張が未設定などの `warn` が出ても `doctor: all required checks passed` ならこの練習を続けられます。競技用の版は `rust-environment` 行の `requested` と `effective` を見ます。

### Rust で進める場合

雛形を試すなら、初回の `join` より前に `nvim .atc/template.rs` を開きます。`gg`、`O` の順に押し、先頭行に `// practice` と入力して、`Esc`、`:wq`、`Enter` で保存します。すでにある解答には、雛形を変えて再度 `join` しても反映されません。

`nvim .atc/rust.toml` を開き、この新しい練習用ディレクトリに限って、次の内容に置き換えます。`ggVG` で全行を選び、`c` で置き換えて `Esc`、`:wq`、`Enter` で保存できます。外部クレートを使わない設定なので、まず短い準備で試せます。競技で公式の全依存を使う場合は [競技用 Rust の準備](docs/rust-environment.md) を参照してください。

```toml
snapshot = "bundled"
toolchain = "1.89.0"
edition = "2024"
dependencies = "none"
```

```sh
atc doctor
atc test --prepare --dependencies-only
```

初回は Cargo の処理を待ちます。`waiting (progress unavailable)` は進捗率を表示できないという意味で、停止したことを示す表示ではありません。シェルに戻り、`prepared competition dependencies for ...` が出れば依存の準備は完了です。`fetched dependencies for ...` なら取得だけが完了しており、コンパイルは初回のテストで行われます。

```sh
atc join abc081_b
nvim abc081/src/b.rs
```

`joined abc081_b` と `1 problem(s) ready` が出たら、`abc081/src/b.rs` が解答、`abc081/cases/b/` がケースの置き場です。雛形を編集した場合は、解答の先頭に `// practice` があることを確認します。

[問題文](https://atcoder.jp/contests/abc081/tasks/abc081_b?lang=ja) を読んで解答を書くか、動作だけ試すなら [練習ページの折りたたみ](docs/practice.md) にある解答を使います。保存後、`atcoder` 直下から実行します。

```sh
atc test abc081/abc081_b
```

練習用の誤答を Windows で実行した CLI 出力の抜粋です。ケース 1 は期待値 2 に対して 1、ケース 3 は 8 に対して 7 です。時間や行番号は環境によって変わります。再実行のコマンドには `@rust` が付き、同じ variant を再現します。

```text
WA abc081/abc081_b  case 1 (sample_1.in)  910ms
PASS abc081/abc081_b  case 2 (sample_2.in)  903ms
WA abc081/abc081_b  case 3 (sample_3.in)  902ms

abc081/abc081_b case 1 (sample_1.in)
  WA: output differs from expected
  input:
    3
    8 12 40
  expected: 2
  stdout: 1
  stderr: [src\b.rs:6:20] n = 2
  rerun: atc test abc081/abc081_b@rust --case 1
  full output: atc test abc081/abc081_b@rust --case 1 --json

PASS with stderr: atc test abc081/abc081_b@rust --case 2
1 passed, 2 failed
```

CLI では `atc test abc081/abc081_b@rust --case 2` で成功時の `dbg!` も見られます。直して保存したら `--case 1` で失敗した入力を試し、最後は `--case` を外して `3 passed, 0 failed` を確認します。まだ通らなければ [テストの読み方と復旧](docs/practice.md) を参照してください。

### Python で進める場合

Python の作業場では Cargo の準備は要りません。`atc init --language python`（PyPy なら `--language pypy`）のあと、そのまま問題を取得します。

```sh
atc join abc081_b
nvim abc081/src/b.py           # .py。Cargo ファイルは作られない
atc test abc081/abc081_b
```

テストは選択した interpreter が各ケースを個別プロセスで実行し、判定・結果・TUI 表示は Rust と同じです。`atc doctor` の `python-runtime` 行で、解決した実行ファイル・実測版・公式参照版を確認できます。interpreter を固定するには `.atc/python.toml` の `[interpreter]` に runtime 別で書きます（[設定](docs/settings.md)）。

### Rust と Python を問題ごとに使い分ける

runtime は作業場の既定値で、問題ごとの variant はソースの実在で決まります。同じ作業場に `b.rs` と `b.py` を共存させられます。Rust の作業場に Python の解答を足すなら、問題を指定して `join` に言語を渡します。

```sh
atc join abc081_b --language python   # abc081/src/b.py を追加。既存の b.rs は残り、python が選択として記録される
atc test abc081/abc081_b               # 記録どおり Python variant をテスト（再指定不要）
atc test abc081/abc081_b@pypy          # PyPy variant（同じ .py）に切り替えてテスト
atc test abc081/abc081_b --runtime rust  # Rust variant に戻してテスト
```

どの variant を使うかは、`@<runtime>` 接尾辞・`--runtime`・`.atc/selections.json` の記録・TUI の variant 選択（`v`）の順で決まります。一度選んだ variant は以降の引数なしの `test` / `submit` にも使われます。詳しくは [CLI](docs/cli.md) と [TUI](docs/tui.md) を参照してください。

<a id="tui"></a>

## TUI

同じ `atcoder` を開いた端末をもう一つ用意し、片方で `nvim abc081/src/b.rs`、もう片方で引数なしの `atc` を起動します。`j` / `k` または上下キーで B を選び、`t` でテストします。`v` で variant を選び、`e` で選択中の解答をエディターで開けます。`Enter` / `Space` で入出力を開き、`Ctrl+D` / `Ctrl+U` で続きを読みます。`q` で終了します。[キーと表示の一覧](docs/tui.md)

## 2 回目以降

いつもの作業場に戻り、まだ用意していない問題だけ `atc join` で取得します。B を続けるなら、`nvim abc081/src/b.rs` で編集・保存 → `atc test abc081/abc081_b` → 失敗した箇所を直して全件再試験、の繰り返しです。提出する場合は、送る問題・variant・ファイル・言語を [提出前の確認](docs/browser.md) に沿って確かめます。公式フォームの言語は選択 variant の runtime に対応するもの（Rust、CPython、PyPy）から照合され、runtime と別実装の言語指定は拒否されます。

## 開発とライセンス

[ガイド一覧](docs/index.md) · [設計仕様](docs/v2-design.md) · [開発手順](AGENTS.md) · [第三者ライセンス](docs/third-party-licenses.md)

ライセンスは [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) です。
