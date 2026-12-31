# ワークスペース設定

`.atc/config.json` は同じ作業場の CLI と TUI に共通です。手で編集する場合、省略したキーは既定値になります。コメントや末尾のカンマは入れないでください。JSON が壊れている、オブジェクトでない、`runtime` が文字列でない・未知の値の場合、runtime を必要とする操作は推測で進めず、修正案内つきで拒否されます。壊れたファイルを TUI の設定保存で上書きすることもありません。

| キー | 既定値 | JSON での値・効果 |
| --- | --- | --- |
| `runtime` | `"rust"` | 文字列。`rust` / `python` / `pypy`。**新しく `join` する解答の既定 runtime**で、`atc init --language` が保存します。`python` は CPython、`pypy` は PyPy を意味し、どちらも `.py` 解答を共有します。既存問題の variant はこの値に影響されず、問題ごとの切替はセレクタの `@<runtime>`・`test` / `submit --runtime`・TUI の variant 選択（`v`）で行います（[CLI](cli.md)・[設計 §0](v2-design.md)）。`.py` のみの問題では Python 系の既定としても使われます。壊れた config や未知の値は Rust へ暗黙に戻らず、エラーになります。 |
| `language` | 未設定 | 文字列。`atc submit --language` が優先し、未設定なら問題の選択 variant の runtime から導出します（`rust`→Rust、`python`→CPython、`pypy`→PyPy）。variant の runtime と矛盾する指定はエラーです。TUI では `auto` がこの未設定状態です。 |
| `build_profile` | `"debug"` | `"debug"` / `"release"`。Rust のテストと準備の Cargo プロファイル。`debug` は Cargo の `dev`。未知の文字列も `dev` 扱い。Python/PyPy では適用外です。 |
| `test_parallelism` | `4` | 非負の整数。ケースの同時実行数。実行時は少なくとも 1、ケースの総数を上限とする。TUI では 1〜32 を 1 ずつ変更。 |
| `timeout_scale` | `1.0` | 数値。ケースの制限秒数に掛け、実行時の倍率は 0.1〜100.0 に収める。TUI は 0.5 ずつ変更し同じ範囲に収める。 |
| `auto_follow` | `true` | `true` / `false`。自動追従を許可する設定。`true` かつ画面が `AUTO` のときだけ追従。`a` は `AUTO` / `PIN` の切替で、`false` の設定は上書きしない。 |
| `auto_test_on_save` | `false` | `true` / `false`。保存時の自動処理を許可した TUI で、ビルドだけかテストまで行うか。許可そのものはセッションごと。 |
| `submit_require_pass` | `true` | `true` / `false`。`true` は全件合格が確認できない解答の提出前に警告する。送信を一律に禁止する設定ではない。 |
| `theme` | `"dark"` | `"dark"` / `"high_contrast"` / `"minimal"`。TUI の配色。 |
| `density` | `"auto"` | `"auto"` / `"compact"` / `"wide"`。TUI の表示密度。自動なら端末幅に合わせる。 |

TUI の設定画面（`,`）では、すべての作業場に `runtime` の切替行が出て、`rust` / `python` / `pypy` を選べます。これは新規解答の既定を変えるだけで、既存問題の variant は変わりません。runtime を変えると `language` の指定は同時に解除され、新しい runtime の既定へ戻ります。`language` 欄には `auto` と、選択中の問題の variant が実際に送れる選択肢だけが並び、他言語や別の Python 実装は表示されません。Rust 系の作業場では `build_profile` も表示されます。

## 見た目と同時実行数だけ変える

新しい練習用の作業場なら `.atc/config.json` を次の内容にできます。すでに使っている作業場では、必要なキーだけを変更して他の設定を残します。

```json
{
  "theme": "high_contrast",
  "test_parallelism": 2
}
```

CLI のテスト・準備・提出は次の実行で設定を読みます。TUI の `,` で変更すると、その場で設定ファイルに保存します。外部エディターで保存した変更も TUI が読み直します。配色や密度は次の描画、実行設定は次の処理に反映されます。すでに実行中のテストを変更するものではありません。追従しない場合は、設定の `auto_follow` が `true` で、画面表示が `AUTO` か確認します。

## 雛形と言語別の設定は別ファイル

`.atc/template.rs` / `.atc/template.py` は新しく作る解答にだけ使います（`join --language` や既定 `runtime` が対応する方）。変えた雛形を既存の解答へ反映したい場合は、解答側で必要な部分を自分で編集します。`join` し直しても上書きされません。

`.atc/rust.toml` は Rust の新規コンテストの公式情報、ツールチェーン、edition、依存選択に使います。[Rust 環境](rust-environment.md) で新規作成と既存設定の変更を分けて説明しています。`.atc/python.toml` は Python 系 variant の interpreter を runtime 別に指定します。

```toml
[interpreter]
python = "python3.13"   # CPython variant が使う実行ファイル名またはパス
pypy = "pypy3"          # PyPy variant が使う実行ファイル名またはパス
```

どちらのキーも省略できます。未指定の runtime は PATH から探します（CPython は `python` → `python3`、PyPy は `pypy3` → `pypy` の順）。旧形式のトップレベル `interpreter = "..."` も互換のため残っており、実行ファイルを probe して implementation が一致する runtime の設定として解釈します。probe できない旧設定は `[interpreter]` 表への分割を案内するエラーになります。秘密の URL やセッション情報はこれらの設定ファイルに書かないでください。
