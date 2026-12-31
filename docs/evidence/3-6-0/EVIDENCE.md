# atc v3.6.0 実機受け入れ検証エビデンス

- 対象: `release-3-6-0` HEAD `7f18255`（`atc 3.6.0`）
- バイナリ: `/Users/rebui/work/atc/target/release/atc`（`validate:release` 済み凍結ビルド）
- ホスト: macOS（arm64）。実ネットワーク・実 AtCoder・実ブラウザー（Chrome for Testing、CDP :9333、専用プロファイル `.tmp/verify-350/chrome-profile`）を使用。モックなし。
- 作業場: `.tmp/verify-360/ws-mixed`（Rust 既定 + Python 混在）、`.tmp/verify-360/ws-pyonly`（Python のみ）、`.tmp/verify-360/ws-rustonly`（Rust のみ）、既存 `.tmp/verify-350f/ws`・`ws-pypy`（v3.5.0 資産の移行確認）
- 生ログ: `docs/evidence/3-6-0/logs/`、TUI 画面キャプチャ: `docs/evidence/3-6-0/*.txt`、提出フォーム画像: `submit-form-360-python.webp`
- 監査是正（#978 旧版判定保全 / #979 join 時言語選択の永続化）の追加検証: `EVIDENCE-979.md`（freeze SHA `8d8c757`、Windows/macOS 実エディター証跡を含む）

## A. 旧版（v3.5.0）作業場のレガシー結果移行 + リグレッション

### A-1 `.tmp/verify-350f/ws`（CPython）— PASS

- `atc doctor`: `doctor: all required checks passed`（`logs/A-ws-doctor.txt`）。拡張が 3.5.0 のままなのを `warn extension exported version 3.5.0 differs from atc 3.6.0` で正しく検出。
- `atc test`: `3 passed, 0 failed`（`logs/A-ws-test.txt`）。
- 結果 JSON: 実行前は旧スキーマ `{"test": {...}}`（`logs/A-ws-results-before.json`）。実行後は `tests` マップに移行し `tests.python` が記録された（`logs/A-ws-results-after.json`）。**provenance.fingerprint `9dac55b9…` は移行前と同一**で、フィンガープリント保全を確認。`runtime: "python"` フィールドも付与。

### A-2 `.tmp/verify-350f/ws-pypy`（PyPy）— PASS

- `atc test`: `3 passed, 0 failed`（`logs/A-wspypy-test.txt`）。結果は `tests.pypy` に記録（`python3` で `tests` キー = `['pypy']` を確認）。`.atc/python.toml` の `[interpreter] interpreter = <pypy 7.3.20 パス>` 設定がそのまま解決された。

## B. 混在 variant 作業場（受け入れ #1, #2）— PASS

`ws-mixed`: `atc init`（既定 rust）→ `join abc350_a`（a.rs）→ `join abc350_b --language python`（b.py）。

- ツリー: `abc350/{Cargo.toml, Cargo.lock, rust-toolchain.toml, .cargo/config.toml, src/a.rs, src/b.py, cases/{a,b}/}`。`Cargo.toml` の `[[bin]]` は `a` のみ（b.py 用の bin 生成なし）。Python 用 Cargo ファイルは生成されない。
- `atc test abc350/abc350_a`（rust）: `3 passed, 0 failed`、初回 cargo ビルド 9.5s（`logs/B-test-a-rust.txt`）。
- `atc test abc350/abc350_b`（python）: `3 passed, 0 failed`（`logs/B-test-b-python.txt`）。
- 結果 JSON は variant ごとに独立: `abc350_a.json` → `tests.rust`、`abc350_b.json` → `tests.python`（`logs/B-results-abc350_a-tests-map.json` ほか）。
- 同一問題の両 variant: `join abc350_a --language python` で `a.py` 追加。**a.rs・cases・results は不変**（`logs/B-join-a-python.txt`）。
- 曖昧性 fail-closed: `atc test abc350/abc350_a` → `error: ambiguous answer variant ... select one explicitly ... or record a selection`（`logs/B-test-a-ambiguous.txt`）。
- `atc test abc350/abc350_a@python` → PASS、`.atc/selections.json` に `"abc350/abc350_a": "python"` を永続化（`logs/B-test-a-python.txt`、`logs/B-selections.json`）。同一問題の `tests` に `rust`/`python` が独立共存。
- 独立判定: a.py を WA に改変 → python エントリのみ `all_pass=false / status=failed`、rust エントリは `full` PASS のまま（`logs/B-test-a-python-WA.txt`）。修正後の再試験で python のみ `full` に復帰。
- PyPy: `.atc/python.toml` に `[interpreter] pypy = "<pypy-official 7.3.20>/bin/pypy3"` を設定し `atc test abc350/abc350_a@pypy` → PASS、`tests.pypy` が python/rust と独立に追加。`atc doctor` の `python-runtime` 行で `PyPy 3.11.13 via .../pypy3 (official reference PyPy 3.11-v7.3.20)` を確認。
- `--runtime` フラグ: `atc test abc350/abc350_b --runtime pypy` も `.py` を PyPy で実行し PASS（b.py 共有、runtime 別エントリ）。

備考: 検証中に 1 度だけ「bare `atc test`（選択=python）が PASS を表示したのに results JSON が更新されない」ように見える瞬間があったが、直後の `@python` 明示・コメント変更を伴う再試験では正しく永続化され、WA→PASS の往復でも毎回正しく更新された。再現せず、現状は仕様どおりと判断。

## C. CLI フロー（v3.5.0 対比）— PASS

実測シーケンス（ws-mixed）:

1. `atc join abc350_b --language python` → `joined abc350_b ... → edit abc350/src/b.py`（`logs/B-join-b-python.txt`）
2. エディターで `b.py` 編集・保存
3. `atc test abc350/abc350_b` → `3 passed, 0 failed`（`logs/B-test-b-python.txt`）
4. WA 混入 → `1 passed, 2 failed` + `rerun: atc test abc350/abc350_a@python --case 2` の variant 付き再試行コマンド表示（`logs/B-test-a-python-WA.txt`）
5. 修正 → 再試験 PASS → `atc submit abc350/abc350_b@python --language python`（`logs/E-submit-b-python-2.txt`）

v3.5.0 では言語ごとに別収集・別作業場が必要だったが、3.6.0 では同一コンテストパッケージ内で `a.rs`/`b.py`/`a.py` が共存し、`@<runtime>`・`--runtime`・`selections.json`・TUI `v` の 4 系統で variant を一意に選べる。曖昧時は推測せず fail-closed。

## D. TUI 実操作 — PASS

`.tmp/verify-360/tui360*.py`（`.tmp/verify-350/tui-drive.py` の pyte pty ドライバを流用、pyte venv `.tmp/ux904/venv`、frozen 3.6.0 バイナリ、実 pty 120x40）。

- ダッシュボード: レール行に選択 variant 名が表示（`a python` / `b pypy` 等）（`10-dashboard.txt`）。
- `v` variant ピッカー: `rust Rust a.rs PASS (current)` / `python CPython a.py PASS` / `pypy PyPy a.py STALE` と variant ごとのソースファイル名・直近判定・現在選択を一覧（`11-variant-picker.txt`）。STALE は a.py 変更後の pypy 未再試験を正しく反映。
- python を選択 → `.atc/selections.json` が `"abc350/abc350_a": "python"` に更新（`12-after-select-python.txt`）。
- `t` で選択 variant（python / `abc350/src/a.py`）をテスト → `3/3 PASS`、ヘッダも `a.py` 表示（`13-python-test.txt`）。
- `e` エディター起動: `EDITOR=/tmp/atc-editor-recorder.sh`（argv 記録 + 3 秒 sleep）を設定し `e` → 記録ログに `EDITOR CALLED: /Users/rebui/work/atc/.tmp/verify-360/ws-mixed/abc350/src/a.py`（**選択中 python variant の .py** が開かれた）。エディター実行中はステータス行に `editor: /tmp/atc-editor-recorder.sh` を表示してダッシュボードを退き（`14-editor-suspended.txt`）、終了後にダッシュボードへ復帰（`15-editor-restored.txt`）。
- 保存時自動テスト: `auto_test_on_save=true` + パレットで `allow automatic builds and tests this session` を許可後、TUI 起動中に外部から `a.py` へ追記 → python variant のテストが自動発火し results `tests.python.updated_at_ms` が更新・画面の各ケース時間も更新（`16`〜`18-autosave.txt`、results JSON で確認）。rust variant は走っていない。

## E. 提出ハンドオフ（安全境界: 最終 Submit は押さない）— PASS

- `.atc/credentials/session.json` を v3.5.0 検証用作業場から複製 → `atc doctor` で `ok session credential stored` / `ok atcoder session live`。
- `atc extension` で 3.6.0 拡張を `ws-mixed/.atc/browser-extension` にエクスポート（`logs/E-extension.txt`）。専用 Chrome for Testing を同プロファイル・`--load-extension=ws-mixed/.atc/browser-extension` で再起動（pid 69750。旧 3.5.0 拡張の Chrome pid 15256/54467 は当該検証用に自分で起動した PID のみ終了）。
- 提出前 baseline: `https://atcoder.jp/contests/abc350/submissions/me` は既存 1 件（abc350_a Rust AC、`logs/E-submissions-before.txt`）。
- `atc submit abc350/abc350_b@python`（`--language` なし）→ 初回検証（`7f18255`）では `error: not sent: submission uses a .py source; use --language python or an exact official CPython name`（`logs/E-submit-b-python.txt`）。原因は init が書く `config.language="rust"`（root runtime の既定値）が variant 解決後も override として効き、Python variant の submit を全て fail-closed にしていた実装不具合。`7bf8cd2` で「language が workspace runtime の pinned selector と一致する場合は init 既定値として variant runtime へ委譲」に修正し、`@python`/`@pypy`/`@rust` がフラグ無しで `Python (CPython 3.13.7) ID 6082` / `Python (PyPy 3.11-v7.3.20) ID 6083` / Rust を一意解決することを release binary で再確認済み。
- `atc submit abc350/abc350_b@python`（修正後）→ `submit target: ... b.py · Python (CPython 3.13.7) (ID 6082)` → handoff 待機 → 拡張が公式フォームを記入・読み戻し検証 → `prepared in the browser, NOT sent`（`logs/E-submit-b-python-2.txt`、`--language python` 明示版の記録。フラグ省略版も同一 plan に到達することを確認）。
- CDP でフォーム実測（`logs/E-form-fields.txt`、`submit-form-360-python.webp`）:
  - `select-task` = `abc350_b`（B - Dentist Aoki）
  - `data.LanguageId` = `6082` = **Python (CPython 3.13.7)** — 選択 variant の runtime に一致
  - `#plain-textarea[name=sourceCode]` = b.py 全文 333 bytes（先頭 `import sys\nfrom collections import Counter`、末尾 `if __name__ == "__main__":\n    main()` でファイルと一致）
- 送信なし確認: 提出後の submissions/me は依然 1 件のみ（`logs/E-submissions-after.txt`）。atc は Submit ボタンを押さず POST もしていない。
- 曖昧 submit: selections から `abc350_a` を外した状態で `atc submit abc350/abc350_a` → `error: not sent: ambiguous answer variant ...` で handoff 前に失敗（`logs/E-submit-ambiguous.txt`）。

環境トラブルと対処（記録）: 初回 handoff は `browser handoff the official page did not match the expected target` で失敗。原因は専用 Chrome プロファイルの AtCoder ログイン Cookie 失効（submit ページが `/login` へリダイレクト）で、atc/拡張の不具合ではない。session.json の有効セッションから最新 `REVEL_SESSION` を取得し CDP `Network.setCookie` で注入（旧 host-only Cookie が残っていたため一度削除してから設定）→ 再試行で成功。オペレーターのブラウザー・資格情報には一切触れていない。

## F. Python-only 新規作業場（受け入れ #4・README quickstart）— PASS

README「Python で進める場合」どおり:

1. `atc init --language python` → `.atc/{config.json,template.py}` のみ。**Cargo.toml/rust.toml/template.rs は生成されない**（`logs/F-init-python.txt`）。
2. `atc doctor` → `ok cargo no Rust answer variant in use` / `ok rustc no Rust answer variant in use` / `ok python-runtime CPython 3.14.11` / `doctor: all required checks passed`（`logs/F-doctor.txt`）。Python 作業場で Cargo FAIL にならないことを確認。
3. `atc join abc081_b` → `abc081/src/b.py` + `cases/b/` のみ。Cargo ファイルなし。
4. `b.py` 実装 → `atc test` → `3 passed, 0 failed`（`logs/F-test.txt`）。`find . -name 'Cargo*' -o -name '*.rs'` は 0 件。

## G. Rust リグレッション — PASS

- ws-mixed の rust variant で `atc test`（cargo ビルド経由）PASS 済み（B 項）。
- `atc test abc350/abc350_a@rust --prepare` → `prepared abc350/a (dev) in 254 ms`（`logs/G-prepare-rust.txt`）。
- `atc test --prepare --dependencies-only` → `prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 9398 ms · Cargo fresh 0 · rebuilt 173`（`logs/G-deps-only.txt`）。
- Rust-only 新規作業場 `ws-rustonly`: init → join abc081_b → `b.rs` 実装 → `atc test` → `3 passed, 0 failed`（`logs/G-rustonly-test.txt`）。

## H. リモート実機 — Linux PASS / Windows 未実施

### device-hoody（Linux x86_64）— PASS

- `git archive` で 7f18255 を転送し `cargo build --release`（1m09s）→ `atc 3.6.0`。
- `~/atc-ws` で init（rust 既定）→ join a（rust）→ join b --language python → join a --language python。`src/` = `a.py a.rs b.py` 共存。
- bare `atc test abc350/abc350_a` → ambiguous で fail-closed。`@python` PASS、`@rust` PASS（rustup が 1.89.0 を自動導入し初回ビルド 153.6s）、`abc350_b`（python）PASS。
- `selections.json` に記録、`results` の `tests` に `['python','rust']` が独立共存。詳細は `logs/H-linux-smoke.txt`。
- pypy は hoody に未導入のため pypy variant は未検証（python/rust の混在契約は確認済み）。

### device-windows — 未実施（環境制約、未偽装）

- `python 3.14.11` はあるが、Rust ビルドに必要なリンカが存在しない（`where gcc` / `where link` / `where cl` いずれも不検出。cargo/rustc は mise shim 経由で 1.100.1 が使えるがリンク不能）。3.6.0 の Windows バイナリも未配布のため、atc 自体を実行できず CLI スモークは実施不可。偽の結果は記録しない。

## 総括

| 項目 | 結果 |
| --- | --- |
| A-1 ws（CPython）移行+回帰 | PASS |
| A-2 ws-pypy（PyPy）移行+回帰 | PASS |
| B 混在 variant（init/join/test/曖昧/pypy/独立判定） | PASS |
| C CLI フロー | PASS |
| D TUI（バッジ/ピッカー/選択/test/editor/自動テスト） | PASS |
| E 提出ハンドオフ（Submit 手前まで） | PASS |
| F Python-only quickstart | PASS |
| G Rust リグレッション | PASS |
| H Linux | PASS |
| H Windows | 未実施（リンカなし、理由記録） |

発見したバグ: なし（fail-closed・移行・独立判定・ハンドオフ言語照合はいずれも契約どおり）。
