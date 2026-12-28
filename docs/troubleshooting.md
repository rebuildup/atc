# 症状から探すトラブル解決

まず `atc --version` が `atc 3.4.1` であることを確かめます。以下の「確認」は、問題の起きた作業ディレクトリと同じシェルで行ってください。

| 症状 | 確認 | 復旧 | 成功の目印 |
| --- | --- | --- | --- |
| `atc` が見つからない・別製品が起動する | macOS / Linux は `type -a atc`、PowerShell は `Get-Command atc -All`。 | [インストール手順](install.md) に沿って実在する配置先を PATH に入れ、古い版や同名製品より前に置く。mise を使うなら `mise exec -- atc --version` と通常の実行を比べる。 | パスが意図どおりで `atc 3.4.1`。 |
| mise 経由だけ Cargo が見つからない | `cargo --version` と `mise exec -- cargo --version` を比較。`atc doctor` の `cargo present but --version failed` も確認。 | mise の Cargo shim が先なら、作業場の mise に使う Rust を設定するか、rustup の Cargo が先に見つかるシェルで atc バイナリを直接使う。 | 同じシェルで `cargo --version` と `rustc --version` が動き、診断の Cargo 項目が通る。 |
| Rust の指定版がない・違う | `atc doctor` の `rust-environment` で要求版と実測値、`RUSTUP_TOOLCHAIN` による固定を確認。 | rustup で要求版を導入するか、シェルの明示上書きを外す。[OS ごとのコマンド](rust-environment.md) | 要求版と実測版が一致し、`FAIL` が消える。 |
| `Rust files differ from the generated environment` | `atc --json doctor --inspect-rust --rust-contest abc081` の `status` を見る。`modified` は管理ファイルが記録と実際に異なる状態です。v3.4.0 が作成した記録もそのまま認識します。 | `Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`、`.cargo/config.toml` を確認し、そのままコンテスト内で `atc doctor` と `atc test` を実行。上書きや強制更新はせず、計画 ID がなければ適用しない。[表示と対処](rust-environment.md) | 診断とテストが通れば、`modified` のままでもその環境で作業できる。 |
| Windows で `link.exe` がない・MSVC でリンクできない | `rustc -vV` の `host` と、ビルド出力の最初のリンカーエラーを確認。 | Visual Studio Build Tools の「C++ によるデスクトップ開発」と Windows SDK を入れる。必要なら x64 Native Tools の環境で PowerShell を開き直す。 | 同じフォルダーで `atc test abc081/abc081_b --prepare` がビルドを完了する。 |
| `building` や初回の準備から進まないように見える | 初回の Cargo 取得・コンパイル中か、最後に出たエラーは何か。 | 初回は完了まで待つ。競技前に作業場直下で `atc test --prepare --dependencies-only`。標準ライブラリだけの練習なら [依存を絞る](rust-environment.md)。取得失敗時はネットワークを直して再試行。 | 準備が完了してシェルに戻り、テストでケース結果が出る。 |
| 対象が曖昧・問題が見つからない | `pwd` または `Get-Location` で作業場所を確認。別コンテストにも `b` がないか。 | 作業場直下に戻り、`atc test abc081/abc081_b --list` で対象を指定する。未取得なら先に `atc join abc081_b`。 | B のケースだけが並ぶ。 |
| `.out` がない・公式サンプルを編集してしまった | `atc test abc081/abc081_b --list` と `abc081/cases/b/` のファイル名。 | 自作なら同名の `.in` / `.out` を揃える。公式サンプルなら `atc get abc081/abc081_b` で取り直す。 | `--list` に期待出力と対象ケースが出る。 |
| `CE`（コンパイル失敗） | ビルド出力の最初のエラーとファイル・行。 | 保存済み解答の文法、型、使うクレートを直す。 | ビルドが通ってケース実行へ進む。 |
| `WA`（出力違い） | 同じケースの `input`、`expected`、`stdout` と差分。 | `rerun` の番号で 1 件を修正・再試験し、最後に番号なしで全件実行。 | ABC081 B の公式サンプルだけなら `3 passed, 0 failed`。 |
| `RE`（実行時エラー） | `stderr`、パニックや終了コード。 | 該当ケースを `--case` で再実行して、入力処理・添字・整数オーバーフローなどを直す。 | パニックせず期待出力どおり。 |
| `TLE`（ローカルの時間切れ） | 同じ入力で停止しないか、`--timeout` と `timeout_scale` の値。 | 無限ループや計算量を見直す。ローカル環境の切り分けだけなら `--timeout` を見直すが、公式の制限は変わらない。 | 該当ケースが制限内に完了し、全件も通る。 |
| 古い `PASS`、`STALE`、`was PASS` が気になる | エディターで保存したか、入力・期待出力やケース数を変えたか。 | 保存して `atc test abc081/abc081_b`、または TUI の `t`。`--case` なしで確認。 | 今の解答と全ケースに対応する `PASS` が出る。 |
| ブラウザーが起動しない | 既定ブラウザーを開けるか、`atc doctor` のブラウザー行。 | 問題文は公式 URL を手で開く。ログインが必要なときだけ [秘密の URL を使う復旧手順](browser.md) へ。 | 公式ページが開く。認証時は atc 側でも自分のアカウントを確認できる。 |
| 拡張にローカル結果が出ない | 拡張のバージョン、ポップアップの接続先、「最終既知」かどうか。 | 同じ作業場で TUI を開く。作業場が複数ならポップアップで選び、必要に応じ [拡張を再読み込み・再接続](browser.md) する。 | 対象ワークスペースが「接続中」で、対象問題の結果を読める。 |
| 提出の結果が分からない | `not sent`、送信結果不明、提出 ID ありのどれか。 | 再試行する前に [送信前後の切り分け](browser.md) に従い、公式の提出一覧を見る。 | 届いたかどうか、または届いた提出の判定を公式ページで確認できる。 |

解決しないときは、OS、`atc --version`、実行したコマンド、最初のエラーを控えてください。共有する場合はアカウント情報、秘密の URL、セッション情報を除きます。
