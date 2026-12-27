# 競技用 Rust を準備・診断する

atc 本体をソースからビルドするための最低バージョンは Rust 1.88 です。解答をコンパイルする競技用 Rust は別に選びます。3.4.0 の同梱環境は Rust/Cargo 1.89.0、edition 2024 です。

## join の前に、公式追従か固定かを選ぶ

`atc init` が用意する `.atc/rust.toml` を、作業場の直下から編集します。`snapshot = "official"`（既定）は公式追従、`"bundled"` は同梱情報に固定します。公式追従では、新規コンテストを作るときに初回または前回の同期成功から 24 時間後に再同期します。期限内でも新しいコンテストのルールと照合し、版が異なれば再同期します。TUI からの取得・開始待ちでも同じです。

標準ライブラリだけで練習する場合の設定例です。新しい練習用の作業場で `join` より前に保存します。

```toml
snapshot = "bundled"
toolchain = "1.89.0"
edition = "2024"
dependencies = "none"
```

`toolchain` と `edition` を省略すると、選んだスナップショットに従います。競技で公式の全ライブラリを使うなら `dependencies = "all"`（既定）を選びます。`"none"` と空のリスト `[]` は標準ライブラリのみ。使うクレートを絞るなら、スナップショットにある直接依存名のリストを指定します。個別設定の `version` は具体版、`features` は明示 feature の置き換え、`default-features` は既定 feature の有効・無効です。省略項目はスナップショットの値を引き継ぎます。

```toml
dependencies = ["proconio", "itertools", "ac-library-rs"]

[dependency-overrides.itertools]
version = "0.13.0"

[dependency-overrides.proconio]
features = ["derive"]
```

依存を選び直すと、公式の `Cargo.lock` を起点に Cargo が差分を解決します。レジストリ情報が未取得ならネットワークと指定版の Cargo が必要です。解決できなければコンテストを生成しません。公式一覧の明示指定を保存する場合は `.atc/rust.toml` の `language-list` を使います。

## 競技前に依存をビルドしておく

コンテストを置く作業場の直下で `atc test --prepare --dependencies-only` を実行します。TUI のパレットでは `prepare dependencies` です。まだ `join` していなくても、選んだ依存、Rust、ビルドプロファイルで依存をコンパイルします。初回は取得とビルドに時間がかかります。コンテスト内で実行した場合や問題を指定した場合は取得だけで、事前コンパイルにはなりません。[準備の違い](cli.md)

Cargo の出力先が既定なら `.atc/cache/dependency-target/` を使い、以降のテストと準備でも参照します。明示した出力先を使うなら両方から同じ場所が見えるようにします。一時パッケージ内にしか出力できない場合は取得だけになり、その旨が表示されます。準備した成果が再利用されないときは、設定やプロファイルの変更を確認してください。`atc test --json` の `dependencies` で、問題ごとに Cargo が再利用・再コンパイルした数と準備との差を見られます。

新規コンテストには `rust-toolchain.toml`、`Cargo.toml`、`Cargo.lock`、`.cargo/config.toml` が揃います。コンテスト内で `cargo fetch --locked` を行えばクレートを取得し、取得済みなら `cargo build --locked --offline --bin b` のように単体ビルドできます。ネットに接続できない場所で外部クレートなしで試すなら `dependencies = "none"` と導入済みの指定版 Rust/Cargo を使います。問題の初回取得には別途ネット接続が必要です。

## 公式環境を同期する

```sh
atc doctor --sync-rust --rust-contest abc490
atc --json doctor --sync-rust --rust-language-list https://img.atcoder.jp/file/language-update/2025-10/language-list.html
```

`--rust-contest` は公式ルールとの照合対象です。公式告知から一覧を見つけられない場合は、`--rust-language-list` で公式一覧の URL を指定します。TUI では `sync Rust environment` を選びます。

同期は公式の構築定義を読み取りますが、そこに書かれたシェル処理は実行しません。明示同期の失敗は非ゼロ終了です。前回検証済みの情報を優先し、初回オフラインなら同梱の「最後に分かっている値」を表示します。未確認の表示を、最新の公式値と取り違えないでください。

## doctor は作業場とコンテストで見るものが違う

| 実行場所 | 診断する環境 |
| --- | --- |
| 作業場直下 | `.atc/rust.toml` が要求する Rust/Cargo を、依存準備と同じように作業場配下の一時ディレクトリから診断する。既存の各コンテストは調べない。 |
| `abc081/` またはそのケースディレクトリ | コンテストの固定版を、`atc test` と同じ場所から診断する。直接依存・feature、`Cargo.lock` の差を示し、条件が揃えば `--locked --offline` で現在のキャッシュから準備できるか確認する。 |

要求版が動かなければ `FAIL`、要求版は動くが公式版と違う場合は `warn` です。固定版がない場合やコンパイララッパーなどで実測を確かめられない場合も、表示を確認してください。`atc --json doctor` の `rust-environment` の `data` には、対象と公式版・要求版・実測値が入ります。診断は Rustup や mise に自動インストールさせません。

要求版が未導入なら、たとえば `rustup toolchain install 1.89.0` を実行します。`RUSTUP_TOOLCHAIN` の明示上書きが固定版と食い違う場合は、そのシェルで macOS / Linux なら `unset RUSTUP_TOOLCHAIN`、PowerShell なら `Remove-Item Env:RUSTUP_TOOLCHAIN` を実行し、同じ場所で `atc doctor` をやり直します。食い違うままでは、テストと提出も停止します。依存のオフライン準備だけ警告されるなら、ネットに接続できる間にコンテスト内で `cargo fetch --locked` を行って再診断します。

## 既存コンテストの更新

```sh
atc doctor --inspect-rust --rust-contest abc081
atc --json doctor --inspect-rust --rust-contest abc081
```

`join` や公式同期だけでは既存コンテストの Rust 設定を更新しません。更新したい場合は、公式追従なら先に必要に応じて `atc doctor --sync-rust --rust-contest abc081` を実行し、差分を確認します。上の 2 行目は同じ確認を JSON の `status` で読む場合の例です。

| JSON の `status` | テキスト表示 | 次にすること |
| --- | --- | --- |
| `current` | `Rust environment is up to date` | 更新は不要です。 |
| `unmanaged` | `no atc management record` | atc の生成記録がありません。既存の Cargo 設定を残して使います。 |
| `modified` | `Rust files differ from the generated environment` | 管理ファイルが生成時の記録と一致しません。手で編集していなくても、通常のビルド後に出ることがあります。 |

`modified` なら `Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`、`.cargo/config.toml` を確認してください。上書きや強制更新はせず、一式を残したままコンテスト内で通常の `atc doctor` と `atc test` を実行します。どちらも通れば、その環境で解答を続けられます。

**差分確認で計画 ID が表示されなければ適用しません。** 適用する場合は内容を確かめてから `atc doctor --apply-rust PLAN --rust-contest abc081` の `PLAN` を表示された計画 ID に置き換えます。コンテスト内では `--rust-contest` を省略できます。TUI では対象コンテストを選び、`inspect contest Rust update` で差分を開き、計画がある場合に `a` で適用します。確認後に対象ファイルが変わったら、差分確認からやり直してください。適用時も `[[bin]]`、解答、問題メタデータとサンプルは保持します。

更新が中断されたら同じコンテストで再度差分を確認します。復旧計画が表示された場合は、その計画 ID を適用すると更新前の構成に戻ります。更新中に別の編集が加わり自動復旧が止まった場合は、対象ファイルを確認してから対応してください。

## 同梱環境の出典

2026-12-26 に公式告知から言語一覧・公式構築定義・固定コミットの `Cargo.lock` を確認しています。ABC490 のルールと構築定義の Rust/Cargo は 1.89.0 で一致します。構築定義のファイル名ではなく、本文の `display`、`rust_version`、`rust_channel` を参照してください。

- [AtCoder 重要な告知](https://atcoder.jp/important-posts?lang=ja)
- [公式言語・ライブラリ一覧](https://img.atcoder.jp/file/language-update/2025-10/language-list.html)
- [公式構築定義（CC0-1.0）](https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml)
- [構築定義が指定する Cargo.lock](https://raw.githubusercontent.com/rust-lang-ja/atcoder-proposal/7a724cdf84202ce3bef84527676e2c398bca7b6e/Cargo.lock)
- [ABC490 ルール](https://atcoder.jp/contests/abc490/rules?lang=en)

同梱値は edition 2024、直接依存 68 件、各版と明示 feature、`--cfg atcoder` と `Cargo.lock` の解決結果です。`proconio` は `=0.5.0` に `derive` を指定しています。公式 `Cargo.lock` の SHA-256 は `048cc72a33e7ad848794bfbd0e8044ce18a2fe57bd2ec34143febff26727075e` です。
