# TUI：エディターの横で結果を読む

`.atc/` のある作業場で、端末から引数なしの `atc` を起動します。別の端末やペインで `nvim abc081/src/b.rs` を開けば、TUI を閉じずに編集できます。保存後に TUI の `t` で実行するか、別端末で `atc test abc081/abc081_b` を実行します。どちらの結果も同じ作業場で確認できます。問題行の脇にある小さな runtime 表示（`rust` / `python` / `pypy`）は、その問題で今選ばれている variant です。`src/` に `.rs` と `.py` が同居する問題では `v` で variant を選び直せ、`e` で選択中の variant の解答ファイルをエディターで開けます。

## B を選んで入出力を開く

[練習用の誤答](practice.md) と同じ判定になった別の解答の画面抜粋です。左で B が選ばれ、右にケースの詳細が出ています。所要時間は環境によって変わります。

```text
│▎ b      WA  █░░ 1/3   --   ││
│                            ││── sample cases ──
│                            ││  case 1 (sample_1.in)  WA    964ms
│                            ││    input: 3
│                            ││        8 12 40
│                            ││    expected: 2
│                            ││    stdout: 1
│                            ││  case 2 (sample_2.in)  PASS    970ms
│                            ││    stderr captured · enter/space: expand i/o
│                            ││  case 3 (sample_3.in)  WA    968ms
```

`Enter` / `Space` でケースの入出力をまとめて開閉します。右欄の下に `Ctrl+D/U more` が出たら、`Ctrl+D` で下へ、`Ctrl+U` で上へ。`end` は末尾です。成功したケースの `stderr` も開けます。長い値が省略されているときは、表示された `full output` の CLI コマンドで全文を読めます。

## メイン画面のキーとマウス

| キー | 操作 |
| --- | --- |
| `↑` / `↓`、`k` / `j` | 問題を選ぶ。手動選択すると `PIN` になり、別の問題の保存・実行に追従しない。 |
| `PageUp` / `PageDown`、`Home` / `End` | 問題一覧を 10 問ずつ移動、または先頭・末尾へ移動。 |
| `a` | `AUTO` と `PIN` を切り替える。新しい保存や実行への追従は `AUTO` かつ設定の `auto_follow` が `true` のときだけ。 |
| `Enter` / `Space`、`Ctrl+D` / `Ctrl+U` | ケースの開閉、右欄のスクロール。 |
| `t` / `r` | 選択問題をテスト / 問題データと公式サンプルを再取得。 |
| `v` | 選択問題の variant 選択を開く。その問題が持つ variant（`rust` / `python` / `pypy`）ごとに、対応するソースファイル名とその variant の直近のローカルテスト判定、現在の選択（`(current)`）を一覧する。まだソースのない言語の variant も `(new)` 付きで並び、選ぶと `join` と同じ経路でその variant のソースを取得してから `.atc/selections.json` に記録される — 既存問題への別言語の解答追加を TUI だけで完了できる。`↑↓` / `j` / `k` で移動し、`Enter` / `Space` で選ぶ。問題行の variant 表示をクリックしても開ける。 |
| `e` | 選択問題の選択 variant の解答ソースをエディターで開く。`$VISUAL` → `$EDITOR` → OS 既定（macOS は `open`、Windows は `start`、その他は `xdg-open`）の順で起動する。TUI は一時的にダッシュボードを退いてエディターに端末を譲り、終了後に復帰する（`vim`/`nvim` などの端末エディターもそのまま使える。GUI オープナーは即座に戻る）。variant を解決できない問題（両言語のソース同居など）では任意のファイルを開かず、variant 選択（`v`）を開いて選択を案内する。 |
| `o` / `O` | 問題文 / 選択コンテストの順位表をブラウザーで開く。 |
| `J` / `c` | コンテスト・問題を指定して取得 / コンテスト一覧を開く。`J` の入力中に `Tab` で取得言語（既定 / `rust` / `python` / `pypy`）を切り替えられる。1 問への言語指定つき取得は CLI の `join --language` と同じく `.atc/selections.json` に記録される。 |
| `u` | プロフィール・提出一覧・レート計算。 |
| `s` | 提出確認を開く。送信する意思がない場合は `Esc` または `n` で閉じる。 |
| `l` / `L`、`d` | ログイン / atc のログアウト / 診断。認証と提出は [ブラウザー連携と提出](browser.md) を参照。 |
| `Ctrl+P` / `:`、`,`、`?` | コマンドパレット、設定、キー一覧。 |
| `q` / `Ctrl+C` | メイン画面から終了。別の画面を開いているなら先に `Esc` で戻る。 |

マウスで左の問題行をクリックすると選択・固定できます。ホイールはポインターのある欄だけをスクロールします。上部のコンテスト名とアカウント表示、下部のショートカットもクリックできます。別の画面を開いている間は、背後の一覧を操作できません。コンテストのタブ・行はクリックで選択し、行の決定は `Enter`。プロフィールのタブもクリックで切り替えられます。

## パレットで名前から操作を探す

`Ctrl+P` または `:` を押し、操作名の一部を入力します。`Backspace` で文字を消し、上下キーで選択、`Enter` で実行、`Esc` で戻ります。対象により表示されない項目があります。

| 目的 | パレットに表示される名前 |
| --- | --- |
| 問題へ移動・テスト・更新 | `goto …`、`test selected problem`、`refresh cases (get)` |
| variant とエディター | `pick answer variant`（`v`）、`open source in editor`（`e`） |
| 実行せず準備・保存時の動作を許可 | `prepare selected solution`、`prepare dependencies`、`allow automatic builds and tests this session` / `disable automatic builds and tests this session` |
| 問題や記録をブラウザーで見る | `open problem in browser`、`open standings`、`open editorial`、`open my submissions` |
| 取得やコンテスト切替 | `join contest/problem`、`contests switcher` |
| アカウント・提出 | `profile & rating`、`login to atcoder`、`logout`、`submit selected problem` |
| 診断・設定 | `doctor diagnostics`、`sync Rust environment`、`inspect contest Rust update`、`settings`、`keybindings help`、`toggle auto-follow` |

`prepare selected solution` は選択解答のビルドまで。`prepare dependencies` は、複数コンテストを置く作業場では依存をコンパイルし、コンテストを単独の作業場として開いている場合は取得だけ行います。どちらもサンプルは走りません。[準備の違い](cli.md)

## 別画面で絞り込み・設定を変える

- **コンテスト（`c`）**：`Tab` / `Shift+Tab` または `→` / `←` で作業場・オンライン一覧・入力欄を切り替えます。一覧では上下キーか `j` / `k`、`Enter` で選択します。作業場の `all` で絞り込みを解除。オンライン一覧の `r` は再取得、`J` は直接取得、`w` は開始待ちの登録・解除です。未取得で開始前のコンテストは `Enter` でも開始待ちにできます。開始時刻に自動で `join` が走り、公式の参加登録が必要なら認証も必要です。自動取得させたくなければ開始前に `w` で取り消し、`watch cancelled` を確認します。入力欄かメイン画面の `J` では問題 ID・コンテスト ID・公式 URL を入力します。
- **プロフィール（`u`）**：`Tab` / `Shift+Tab` または `]` / `[` で `overview`・`submissions`・`calculator` を切り替えます。計算タブ以外では左右キー、`1` / `2` / `3` でも切替、上下キーか `j` / `k` で移動。提出一覧で `Enter` / `o` はブラウザーで詳細を開きます。`r` で表示中のデータを取得し直します。計算タブでは数値を入力し、`Backspace` で削除、上下で ±50、左右で ±100。計算は目安で、公式の確定値ではありません。
- **設定（`,`）**：`Tab` / `]` / `,` で次の区分、`[` で前の区分、上下で項目を選択。`→` / `Enter` / `Space` で次の値、`←` で前の値。既定の配色を変えるには、`,` → `Tab` 2 回 → `↓` 1 回（`auto_follow` から `theme` へ）→ `→` の順に押します。`dark` から `high_contrast` に変わったら `Esc` で戻ります。`l` / `L` / `d` から認証・診断も開けます。[設定値の一覧](settings.md)
  すべての作業場に `runtime` の切替行があり、`rust` / `python`（CPython）/ `pypy` を選べます。これは**新しく `join` する解答の既定 runtime**で、既存問題の variant は変わりません（問題ごとの切替は `v` の variant 選択）。runtime を変えると `language` の指定は自動で解除され、新しい runtime の既定に戻ります。Rust の作業場では代わりに `build_profile` も表示されます。
- **診断・キー一覧（`d` / `?`）**：`Esc` または `q` で閉じます。Rust 更新の差分画面は上下でスクロール、`a` が適用、`Esc` が閉じる操作です。
- **提出確認（`s`）**：準備中と確認画面では `Esc` / `n` で取消。確認画面の `Enter` / `y` は実際の提出を開始する操作です。送信後の案内でブラウザーを開ける場合は `o`、閉じるには `Esc`。公式フォームがブラウザー認証を求める場合は、拡張がフォームを記入した状態（未送信）まで進み、認証と Submit はブラウザーで自分で行います。フォームに保存済みソースと異なる下書きがあるときは、何も変更しないままブラウザーのページ内確認で「下書きを残す / 保存済みソースで置き換える / キャンセル」を選びます。TUI は結果の案内だけを表示し、再実行はしません。[送信前後の違い](browser.md)

各画面は `Esc` で戻れます。端末の幅が狭い場合は広げるか、[表示密度](settings.md) を変えて見比べてください。`sync Rust environment` / `inspect contest Rust update` は Rust の作業場向けで、Python/PyPy の作業場では適用外として案内されます。

## `PASS` が今の解答の結果か確かめる

判定は問題ごとの選択 variant に紐づきます。同じ問題に Rust と Python の解答があっても、variant ごとの結果は独立で、他の variant の `PASS` は現在の variant の根拠になりません。variant を切り替えたあとは、その variant で全件を実行し直してください。

| 表示 | 意味と次の一手 |
| --- | --- |
| `PASS` | 保存済みの解答とケースが全件合格時と一致。未保存の編集は含まれない。 |
| `PASS*` | 同じ解答・ケースで全件合格の履歴があり、最新は一部の再試験。最新の全件結果が欲しければ `t`。 |
| `PARTIAL` | 一部だけ実行し、今の内容での全件合格は確認できていない。`t` で全件実行。 |
| `STALE` / `was PASS` | 解答かケースが保存済み結果と異なる。`was PASS` は以前のケース結果で、今の合格ではない。保存して `t`。 |
| `UNVERIFIED` | 今の入力と照合できる記録がないか、表示されたばかりでまだ確認していない。選択して待つか `t`。 |
| `UNRUN` / ケースの `unrun` | `UNRUN` はビルド失敗などでケースが走らなかった記録。`unrun` は未実行のケース。原因を直して `t` で全件実行。 |

自動処理は、解答を実行してよいと判断した作業場でだけ許可します。パレットで `allow automatic builds and tests this session` を選ぶと、**その TUI を開いている間だけ**選択中の解答の保存をきっかけにビルドできます。`auto_test_on_save` が `false` ならビルドまで、`true` ならサンプル実行まで。設定を `true` にするだけでは許可になりません。短い間隔の保存はまとめ、手動テストを優先します。無効化は同じパレットの `disable …`、または終了です。
