# CLI リファレンス

atc 3.6.0 のコマンドです。最初に手を動かすなら [ABC081 B の練習](practice.md) を参照してください。このページの例は、特記がなければ `.atc/` のある作業場の直下から実行します。

## 作業ディレクトリで対象が決まる

| カレントディレクトリ | 引数なしの `get`・`test`・`test --list` の対象 |
| --- | --- |
| `atcoder/`（複数コンテストを置く作業場） | 用意済みの全コンテスト・全問題 |
| `atcoder/abc081/`、`src/`、`cases/` | `abc081` の用意済み全問題 |
| `atcoder/abc081/cases/b/` またはその配下 | B だけ |

引数を渡しても、この範囲の外には出ません。別のコンテストを選ぶなら作業場の直下へ戻ります。`submit`、`test --prepare`（解答ビルド）、問題指定ありの `--prepare --dependencies-only` は対象が 1 問に絞れないと止まります。

| 指定例 | 意味 |
| --- | --- |
| `abc081/abc081_b` | 公式コンテスト ID と公式問題 ID の組 |
| `abc081_b` | 公式問題 ID |
| `abc081/b`、`abc081/src/b.rs`（Python なら `abc081/src/b.py`） | ディレクトリとラベル、または解答への相対パス |
| `b`、`src/b.rs`（Python なら `src/b.py`） | 範囲内で一意なら B。別コンテストにも B があれば曖昧として拒否 |
| `abc081` | `abc081` ディレクトリの全問題 |
| `abc081/abc081_b@python` | 上の指定に variant（`@rust` / `@python` / `@pypy`）を明示した形。後述の variant 解決を参照 |

Windows の解答パスは `abc081\src\b.rs`（Python なら `abc081\src\b.py`）でも指定できます。コンテストフォルダーには解答とケースが揃います。Rust variant を持つコンテストには `Cargo.toml` もあるので、そのフォルダーだけで Cargo を使え、Python/PyPy のみのコンテストは Cargo ファイルを持たず `.py` を直接実行できます。Rust と Python のソースは同じ `src/` に共存でき、`.rs` は Rust variant、`.py` は CPython / PyPy で共有する Python variant を意味します。別の場所へ取り出して atc でも使うなら、親の atc 作業場の外で、そのフォルダーに移動して `atc init --language <rust|python|pypy>` を実行し、実際の解答形式を明示します。

## 問題ごとの variant（解答言語）を選ぶ

atc 3.6.0 では、runtime（`rust` / `python` / `pypy`）は問題ごとの variant として解決されます。`.atc/config.json` の `runtime` は新しく作る解答の既定値で、既存問題の variant を上書きしません。問題が使える variant は `src/<ラベル>.rs`（Rust）と `src/<ラベル>.py`（Python 系。CPython と PyPy は同じ `.py` を共有）の実在で決まります。

variant の決まり方は次の優先順位です。

1. 明示指定：セレクタの `@<runtime>` 接尾辞、`test` / `submit` の `--runtime`、1 問への `atc join --language`、TUI の variant 選択（`v`）。問題を 1 つだけ明示して選んだ場合は `.atc/selections.json` に記録され、次回以降も使われます。
2. `.atc/selections.json` の記録（ソースが消えて使えなくなった記録は無視されます）。
3. 使える variant が 1 系統だけならそれ（`.py` のみの問題は `python` と `pypy` の 2 候補があり、root の `runtime` が Python 系ならそれ、Rust なら CPython が既定）。
4. Rust と Python のソースが同居し、上記で決まらない問題は ambiguous です。問題を明示した `test` / `submit` は候補を列挙して失敗し、引数なしの一括 `test` ではその問題だけ理由つきでスキップして他を続行します。推測で対象は決めません。

`--runtime` は単一問題への明示選択では `selections.json` を更新し、複数問題や引数なしの実行では絞り込みとしてだけ働き、保存済みの選択を一括では書き換えません。テスト結果は variant ごとに記録され、`rerun` / `full output` のコマンドには `@<runtime>` が付いて同じ variant を再現します。

## 初期化・取得・診断

| コマンドと例 | 何をするか |
| --- | --- |
| `atc init [DIR] [--language rust\|python\|pypy]` — 例：`atc init atcoder --language python` | 省略時は今のディレクトリ。`.atc/` を作り、不足する初期ファイルを補う。`--language` は新規解答の既定 runtime を保存し、保存済みの選択と矛盾する再指定は拒否。既定は Rust。既存解答を置き換えず、既存作業場の内側に別の作業場は作らない。 |
| `atc doctor` | 初期化前でも本体のパス、PATH の競合、ブラウザー、AtCoder への到達性を診断。初期化済みなら作業場で実際に使う runtime の実行環境を確認する：Rust variant があれば Cargo・競技用 Rust、Python variant があればその runtime の interpreter と実測版・公式参照版（`python-runtime` 行）。使っていない runtime が未導入でも `FAIL` にしない。 |
| `atc doctor --sync-rust` | 公式 Rust の構築情報を再検証して保存する。`--rust-contest abc081` はルールとの照合対象。`--rust-language-list URL` は公式告知から一覧を発見できない場合の指定で、同期とだけ併用できる。 |
| `atc doctor --inspect-rust --rust-contest abc081` | 既存コンテストの更新差分と適用用の計画 ID を調べる。コンテスト内なら `--rust-contest` を省略できる。 |
| `atc doctor --apply-rust PLAN --rust-contest abc081` | 表示された `PLAN` に沿って管理対象の Rust ファイルを更新。コンテスト内なら対象を省略できる。 |
| `atc join TARGET [--language rust\|python\|pypy]` — 例：`atc join abc081_b --language python` | `TARGET` は必須。問題 ID・公式問題 URL は 1 問、コンテスト ID・公式コンテスト URL は全問題を準備。`--language` はその join で作る解答の variant を指定し、省略時は作業場の `runtime` 既定。すでに用意した問題へ別の `--language` を指定すると、その variant のソースを追加し、既存ソース・ケース・他 variant の結果を保つ。同じ variant の再 join はケース更新のみ。1 問への `--language` 指定が成功するとその variant が `.atc/selections.json` に記録され、続く引数なしの `test` / `submit` は言語を再指定しません（コンテスト一括や言語省略では既存の個別選択を書き換えません）。コンテスト指定で公式ページが参加登録を受け付けているときは登録を試みるので、登録する意思がある場合だけ使う。既存解答に新しい雛形は適用しない。 |
| `atc get [問題]` — 例：`atc get abc081/abc081_b` | 用意済みの問題データと公式サンプルを再取得。variant に依存せず、解答と公式名以外の自作ケースは保持する。出力の `file(s) updated` で確認。 |

`doctor` の `--sync-rust`、`--inspect-rust`、`--apply-rust PLAN` は同時に指定できません。`--rust-contest` はそのいずれかが必要です。これらは Rust 専用で、Rust variant を使わない作業場では適用外として案内されます。診断結果の読み方、同期後の適用手順は [Rust 環境](rust-environment.md) を参照してください。

`join` は新しい解答を用意します（Rust variant では Cargo プロジェクト、Python/PyPy では Cargo ファイルを持たない `.py`）。すでに用意した問題のケースを取り直すだけなら `get` を使います。公式問題 URL の例は `https://atcoder.jp/contests/abc081/tasks/abc081_b` です。`test`、`get`、`submit` の引数には URL ではなく上表の問題指定を使います。

## テスト、入出力一覧、競技前の準備

| 指定例 | 効果・制約 |
| --- | --- |
| `atc test abc081/abc081_b` | 選択問題の選択 variant の解答を実行系に合わせて用意し全ケースを実行（Rust はビルド、Python/PyPy は構文確認のうえその runtime の interpreter の個別プロセス）。失敗の入出力と再実行コマンド（`@<runtime>` 付き）を表示し、結果を TUI と共有する。 |
| `atc test abc081/abc081_b@python` / `atc test abc081/abc081_b --runtime python` | Python variant（CPython）だけを対象にする。`@pypy` / `--runtime pypy` なら PyPy。単一問題への明示選択は `selections.json` に記録される。 |
| `atc test --runtime pypy` | 引数なし・複数問題の実行をその variant に絞る。variant を持たない問題はスキップ。保存済みの選択は書き換えない。 |
| `atc test abc081/abc081_b --case 2` | ファイル名順の 2 番目だけを実行し、成功時も入出力と標準エラーを表示。番号は 1 から始まる。 |
| `atc test abc081/abc081_b --verbose` | 全ケースの入力・期待出力・標準出力・標準エラーを表示。`--case` と併用できるが、`--list` とは併用できない。 |
| `atc test abc081/abc081_b --list` | ビルドも実行もせず、入力と期待出力を一覧。`--case 2` を足すとその 1 件だけ表示。結果は更新しない。 |
| `atc test abc081/abc081_b --timeout 5` | 1 ケースの制限の基準を 5 秒にする。既定 30 秒、指定は 1 以上の整数。実際の制限はこの秒数 × [設定の `timeout_scale`](settings.md)。公式問題の制限時間とは別。`--list` と一緒に指定しても実行はしない。 |
| `atc --json test abc081/abc081_b --case 1` | 診断を機械で読むときや、端末表示で省略された入出力を確認するときに使う。`--list --json` で入出力一覧も JSON にできる。 |

`.in` と同じベース名の `.out` を、問題の `cases/<ラベル>/` に置きます。名前の数字は数値順で、`sample_2.in` は `sample_10.in` より先。ケースを追加・削除すると、公式サンプルを含めて番号が動くことがあります。`--list` で番号を確認してから `--case` を使ってください。[自作ケースの例](practice.md)

複数の問題が対象の場合、`--case N` は全問題を通じた通し番号ではなく、**各問題の N 番目**です。その番号がない問題などはスキップされることがあります。全体の終了状態だけでなく、表示のスキップ理由や JSON の `skipped` も確認してください。Rust と Python のソースが同居して variant が決まらない問題も、引数なしの一括 `test` では理由つきでスキップされます。

| 実行場所・指定 | 依存取得とコンパイル | サンプル |
| --- | --- | --- |
| 作業場直下、問題なし：`atc test --prepare --dependencies-only` | `join` 前でも、作業場の Rust 設定とビルドプロファイルで依存を取得・コンパイル。出力先が一時パッケージ内にしか確保できない設定では取得のみ。 | 実行しない |
| コンテスト内か `cases/b/` 内、問題なし：`atc test --prepare --dependencies-only` | そのコンテストの lock に従って取得のみ。コンパイルしない。 | 実行しない |
| どの範囲でも 1 問を指定：`atc test abc081/abc081_b --prepare --dependencies-only` | 選んだ問題が属するコンテストの依存を取得するだけ。 | 実行しない |
| どの範囲でも 1 問を指定、または省略して 1 問に決まる：`atc test abc081/abc081_b --prepare` | テストと同じ設定で必要な依存と選択 variant の解答をビルド。 | 実行しない |

Python/PyPy の variant では `--prepare` は選択ソースの構文確認だけを行い、解答本体は実行しません。`--dependencies-only` は Cargo の機能なので Rust variant のみ意味を持ち、Python では明示的に適用外（エラー）です。interpreter の解決に失敗した場合は環境エラーとして区別されます。同じ run 内で同じ runtime の interpreter は共有して解決します。

`--dependencies-only` は `--prepare` が必要で、Rust variant に対してのみ意味を持ちます。`--prepare` は `--case`、`--timeout`、`--list`、`--verbose` と併用できません。TUI の `prepare dependencies` も、複数コンテストを置く作業場では依存をコンパイルし、コンテストを単独の作業場として開いている場合は取得だけ行います（Python/PyPy variant では適用外）。

## 拡張・認証・提出

**練習には以下のログインや提出は不要です。CLI の `submit` は通常、確認なしで進みます。** 実際に送る前に、対象・保存した解答・公式言語を確認してください。唯一の例外は、ブラウザーの公式フォームに保存済みソースと異なる下書きがある場合で、ブラウザーのページ内確認で「残す / 置き換える / キャンセル」を選びます（詳細は [browser.md](browser.md)）。送信結果が不明な場合は再実行せず公式の提出一覧を確認します。[取消可能な段階と復旧](browser.md)

| コマンド | 効果・制約 |
| --- | --- |
| `atc extension` | `.atc/browser-extension/` に同梱拡張を書き出す。ログイン不要。 |
| `atc login` | ブラウザーで認証し、その作業場にセッションを保存する。既定では秘密の URL を表示しない。 |
| `atc login --show-pairing-url` | ブラウザーが開かない場合に、秘密の URL を自分で開くための対話用オプション。`--json` とは併用不可。 |
| `atc logout` | その作業場で atc が保存したセッションを破棄する。ブラウザーのサインアウトとは別。 |
| `atc submit [問題] [--language パターン] [--runtime rust\|python\|pypy]` | 省略時は範囲内で 1 問の場合のみ。送るのは問題の選択 variant の解答で、variant が ambiguous・未解決なら推測せず失敗する。`--runtime` はこの提出の variant を明示し、問題を 1 つだけ指定した場合は `selections.json` に記録される。`--language` の既定は `config.json` の `language` で、未設定なら選択 variant の runtime 由来です（`rust`→Rust、`python`→CPython、`pypy`→PyPy）。たとえば B の Rust variant を送るなら構文は `atc submit abc081/abc081_b@rust` または `atc submit abc081/abc081_b --runtime rust` です。`--language` には runtime キーワードか公式フォームの版付き表示名を指定でき、variant の runtime と別の実装（例: PyPy variant で CPython）を指す指定はエラーになります。保存済み解答を送信し、判定を待つ。公式フォームがブラウザー認証を求める場合は直接送らず、拡張が公式フォームを記入した状態（`prepared`・未送信）まで進める。フォームに別の下書きがあるときは何も変更せず、ブラウザーのページ内確認で残す / 置き換える / キャンセルを選ぶ。認証と Submit はブラウザーで自分で行う。[詳細](browser.md) |

提出の排他ロックは `(contest, task, runtime)` 単位なので、同じ問題の別 variant の提出を互いに妨げません。提出履歴にも runtime が記録されます。

## 全体オプションと終了状態

- `atc` は標準入力・標準出力が端末なら [TUI](tui.md) を起動します。端末でない場合や `atc --json` だけの場合は使い方を表示します。
- `--json` は各コマンドで使えます。通常の結果の代わりに JSON を標準出力へ出しますが、エラーや警告は標準エラーにテキストで出ることがあり、失敗時に JSON が出るとは限りません。テストで WA が出たときは結果を出したうえで失敗終了します。
- `-h` / `--help` は全体または各コマンドの補足、`-V` / `--version` は本体の版を表示します。
- 終了状態 `0` はコマンドの成功。提出は判定情報を取得できれば AC 以外でも `0` になり得るので `verdict` を見ます。`1` はサンプル不合格、対象の曖昧さ、診断の `FAIL` など利用者が直せる失敗。`2` はネットワーク・入出力の異常やコマンドラインの構文エラーなどです。macOS / Linux では `$?`、PowerShell では `$LASTEXITCODE` で確認します。
