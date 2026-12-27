# ワークスペース設定

`.atc/config.json` は同じ作業場の CLI と TUI に共通です。手で編集する場合、省略したキーは既定値になります。JSON が壊れている、または値の型が違うと、ファイル全体が既定値で読み込まれます。コメントや末尾のカンマは入れないでください。

| キー | 既定値 | JSON での値・効果 |
| --- | --- | --- |
| `language` | `"rust"` | 文字列。提出時の言語指定。実際に送れる解答は `.rs` のみで、`rust` または公式フォームの `Rust (1.89.0)` のような正確な表示名を使う。CLI の `--language` が優先。 |
| `build_profile` | `"debug"` | `"debug"` / `"release"`。テストと準備の Cargo プロファイル。`debug` は Cargo の `dev`。未知の文字列も `dev` 扱い。 |
| `test_parallelism` | `4` | 非負の整数。ケースの同時実行数。実行時は少なくとも 1、ケースの総数を上限とする。TUI では 1〜32 を 1 ずつ変更。 |
| `timeout_scale` | `1.0` | 数値。ケースの制限秒数に掛け、実行時の倍率は 0.1〜100.0 に収める。TUI は 0.5 ずつ変更し同じ範囲に収める。 |
| `auto_follow` | `true` | `true` / `false`。自動追従を許可する設定。`true` かつ画面が `AUTO` のときだけ追従。`a` は `AUTO` / `PIN` の切替で、`false` の設定は上書きしない。 |
| `auto_test_on_save` | `false` | `true` / `false`。保存時の自動処理を許可した TUI で、ビルドだけかテストまで行うか。許可そのものはセッションごと。 |
| `submit_require_pass` | `true` | `true` / `false`。`true` は全件合格が確認できない解答の提出前に警告する。送信を一律に禁止する設定ではない。 |
| `theme` | `"dark"` | `"dark"` / `"high_contrast"` / `"minimal"`。TUI の配色。 |
| `density` | `"auto"` | `"auto"` / `"compact"` / `"wide"`。TUI の表示密度。自動なら端末幅に合わせる。 |

TUI の言語欄には `rust`、`cpp`、`python`、`pypy`、`go`、`javascript`、`typescript`、`ruby`、`java`、`kotlin`、`scala`、`haskell`、`ocaml`、`nim`、`crystal`、`d`、`lua`、`perl`、`php`、`c`、`csharp`、`objective-c`、`fortran`、`julia`、`common-lisp`、`text` が並びます。欄に表示されることと、非 Rust のソースを提出できることは別です。この版で提出するなら `rust` を選びます。

## 見た目と同時実行数だけ変える

新しい練習用の作業場なら `.atc/config.json` を次の内容にできます。すでに使っている作業場では、必要なキーだけを変更して他の設定を残します。

```json
{
  "theme": "high_contrast",
  "test_parallelism": 2
}
```

CLI のテスト・準備・提出は次の実行で設定を読みます。TUI の `,` で変更すると、その場で設定ファイルに保存します。外部エディターで保存した変更も TUI が読み直します。配色や密度は次の描画、実行設定は次の処理に反映されます。すでに実行中のテストを変更するものではありません。追従しない場合は、設定の `auto_follow` が `true` で、画面表示が `AUTO` か確認します。

## 雛形と Rust の設定は別ファイル

`.atc/template.rs` は新しく作る解答にだけ使います。変えた雛形を既存の解答へ反映したい場合は、解答側で必要な部分を自分で編集します。`join` し直しても上書きされません。

`.atc/rust.toml` は新規コンテストの公式情報、ツールチェーン、edition、依存選択に使います。[Rust 環境](rust-environment.md) で新規作成と既存設定の変更を分けて説明しています。秘密の URL やセッション情報はこれらの設定ファイルに書かないでください。
