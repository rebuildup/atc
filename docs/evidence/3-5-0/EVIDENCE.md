# release-3-5-0 実機検証証跡

#945 Python/PyPy 正式対応 + #963 launch-identity 是正の freeze 検証。
frozen binary `target/release/atc`（`atc 3.5.0`、freeze SHA
`fec938e30b0ce423e1883c98354256f69439ddbf`）を macOS / Linux /
Windows の実 workspace・実 CPython・実 PyPy・実 TUI pty・実
Chrome for Testing・実 AtCoder アカウントで検証した。

## 環境

- macOS (Apple Silicon): workspace `.tmp/verify-350f/ws`（CPython）
  と `.tmp/verify-350f/ws-pypy`（PyPy）、`.tmp/verify-350`（login
  済み submit 経路）。interpreter は `.atc/python.toml` で明示。
- PyPy: `pypy3.11-v7.3.20-macos_arm64.tar.bz2`（downloads.python.org
  公式配布、PyPy 7.3.20 / Python 3.11.13）を `.tmp/pypy-official/`
  に展開して使用。公式参照版と一致。
- Linux: `device-hoody`（x86_64、rustup 1.100.0、CPython 3.13.5、
  `~/pypy-official/` に同じ公式 PyPy 7.3.20 linux64 を展開）。
  `git clone --depth 1 --branch release-3-5-0` → `cargo build
  --release`。
- Windows: `device-windows`（Windows 11、mise rust 1.100.0、
  CPython 3.14.11）。同様に clone → `cargo build --release`。
  PyPy は `pypy3.11-v7.3.20-win64.zip`（downloads.python.org 公式
  配布）を `C:\Users\rebui\pypy-official\` に展開し、
  `.atc/python.toml` の `interpreter` で `pypy3.exe` を明示。
- TUI runtime 切替・PyPy handoff 用の macOS 補助:
  `.tmp/verify-350/pypy-shim/`（`pypy3`/`pypy` のみを公式 PyPy に
  symlink。`python`/`python3` は従来どおり mise CPython に解決）と
  `.tmp/verify-350/open-shim/open`（`open -a` で専用 Chrome for
  Testing に handoff URL を開く shim。`browser::open_url` の既定
  ブラウザ起動を検証用ブラウザへ限定するためのもの）を PATH 先頭に
  置いて frozen `atc` を起動した。
- TUI: macOS は python `pty.fork` + CPR 応答シム（`\x1b[6n` に
  `\x1b[40;120R` で応答する最小端末相当。atc 側は raw mode +
  alternate screen で実描画）、Linux は同シムを hoody 上で実行、
  Windows は `pywinpty`（ConPTY）で実行。いずれも実 pty 上で
  TUI を起動し画面テキストを採取。
- browser: Chrome for Testing 159.0.8154.112、専用プロファイル
  `.tmp/verify-350/chrome-profile`、`--remote-debugging-port=9333`、
  `atc extension` export の v3.5.0 拡張を load unpacked。
  `atc login` の session は前回検証時のものが生存（doctor
  `session live`）。

## #963 で変わった契約（今回の freeze で実機確認）

- provenance が「実際に launch した interpreter」の on-disk
  identity（path+mtime+size+probe 版）を記録する。
- interpreter 差し替え・python.toml/PATH 変更後は保存済み PASS が
  `STALE` になり、再 test で新 identity の PASS に更新される。

## 実施項目と結果（freeze SHA `fec938e`）

### macOS — CPython（`.tmp/verify-350f/ws`）

| 項目 | 結果 |
|---|---|
| `atc init --language python` | `.atc/template.py` + `runtime=python` 生成、Cargo なし |
| `atc doctor` | CPython 3.14.11 検出、cargo/rustc N/A、公式参照版差分 warn。全必須通過 |
| `atc join abc350_a` | `abc350/src/a.py` + `cases/a/` のみ生成 |
| `atc test` | 実 CPython で 3/3 PASS、provenance 記録 |
| `atc test --prepare` / `--dependencies-only` | 構文確認のみ成功 / usage エラーで拒否 |
| `atc extension` | v3.5.0 拡張 export |
| `atc submit`（未ログイン） | `not sent: not logged in` で拒否 + 手動フォールバック |
| interpreter 差替 → TUI | `.atc/python.toml` を別コピーの python に変更後、TUI が `a STALE` を表示（`tui-stale.txt`）。再 `atc test` で `a PASS ███ 3/3`（`tui-pass.txt`）|

### macOS — PyPy 実 interpreter（`.tmp/verify-350f/ws-pypy`）

| 項目 | 結果 |
|---|---|
| `atc init --language pypy` | `runtime=pypy` 生成 |
| `atc doctor` | `PyPy 3.11.13 via .../pypy3 … PyPy 7.3.20 (official 7.3.20)` を ok 表示（実測 pypy_version 一致） |
| `atc join abc350_a` + `atc test` | 実 PyPy 7.3.20 で 3/3 PASS（case ~15ms、build 22ms） |

### Linux（device-hoody、`~/verify-350f`）

| 項目 | 結果 |
|---|---|
| `atc --version` / `init --language python` / `doctor` | `atc 3.5.0`、CPython 3.13.5 検出、cargo/rustc N/A、全必須通過 |
| `join` + `test` | 実 CPython で 3/3 PASS |
| `--prepare` / `--dependencies-only` / `extension` / `submit` 未ログイン | 構文確認成功 / 拒否 / v3.5.0 export / ログイン拒否 + フォールバック |
| PyPy（`~/verify-350f-pypy`、公式 7.3.20 linux64） | doctor `PyPy 7.3.20 (official 7.3.20)` ok、`atc test` 実 PyPy で 3/3 PASS |
| TUI | 実 pty で `a PASS ███ 3/3`（`tui-linux-pass.txt`）。interpreter パス差替後 `a STALE`（`tui-linux-stale.txt`）|

### Windows（device-windows、`%USERPROFILE%\verify-350f`）

| 項目 | 結果 |
|---|---|
| `atc --version` / `init --language python` / `doctor` | `atc 3.5.0`、CPython 3.14.11（mise shim 経由）検出、全必須通過 |
| `join` + `test` | 実 CPython で 3/3 PASS（process spawn ~850ms） |
| `--prepare` / `--dependencies-only` / `extension` / `submit` 未ログイン | 構文確認成功 / 拒否 / v3.5.0 export / ログイン拒否 + フォールバック |
| TUI（ConPTY） | `a PASS ███ 3/3`（`tui-windows-pass.txt`）|
| PATH 由来の interpreter 差（#963 実例） | `atc test` を cmd 直下で実行すると `shims\python.exe` を記録。python shim 配下で起動した TUI は `installs\python\3.14.11\python.exe` を解決し `a STALE` を表示（`tui-windows-stale.txt`）。同一 env で再 test すると PASS に復帰。PATH 順の違いが別 on-disk file として検出され stale 化する #963 の意図どおりの fail-closed 挙動 |
| **PyPy 実 interpreter**（`%USERPROFILE%\verify-350f-pypy`、公式 `pypy3.11-v7.3.20-win64`） | `init --language pypy` → `join abc350_a` → `.atc/python.toml` で `pypy3.exe` pin → doctor `PyPy 3.11.13 via …/pypy3.exe … PyPy 7.3.20 (official 7.3.20)` ok → `atc test` 実 PyPy で **3/3 PASS**（`windows-pypy.txt`）。provenance fingerprint 記録済み |

### TUI からの CPython/PyPy 切替・テスト・提出（macOS、`.tmp/verify-350`）

実 pty（pty.fork + CPR 応答シム）上で frozen `atc` の TUI を起動し、
キーストロークで設定・テスト・提出を実行した（`tui-drive.py` /
`tui-drive2.py`、画面は pyte でテキスト採取）。

| 項目 | 結果 |
|---|---|
| settings で runtime 切替（python→pypy） | `,` → `runtime ‹ pypy ›` に cycle。`language` override が `auto` に atomic クリアされることを画面で確認（`tui-settings-runtime-pypy.txt`、#956 の契約）|
| TUI `t` test（runtime=pypy） | `a PASS ███ 3/3`（`tui-pypy-pass.txt`）。provenance fingerprint が pypy 実行分に更新（`full_pass_at_ms` 変化を results json で確認）|
| TUI `s` submit → confirm | plan が実フォームの `Python (PyPy 3.11-v7.3.20) (ID 6083)` を一意解決、`all cases passed` で handoff 経路へ（`tui-submit-confirm-pypy.txt`）|
| TUI `y` → browser handoff | `not sent — prepared in browser: abc350/abc350_a as Python (PyPy 3.11-v7.3.20)` を TUI が表示（`tui-submit-feedback-pypy.txt`）。**Submit 未押下** |
| settings で runtime 切替（pypy→python） | `runtime ‹ python ›` に cycle 後、保存済み結果が `a STALE` 表示に変化（`tui-switch-back-stale.txt`、#963 の鮮度契約）|
| TUI `t` test（runtime=python 復帰後） | `a PASS ███ 3/3`（`tui-cpython-pass.txt`）|

### 公式フォーム handoff（新 freeze SHA、ログイン済み ws `.tmp/verify-350`）

| 項目 | 結果 |
|---|---|
| `atc test`（新 provenance 形式で再記録） | 実 CPython 3/3 PASS |
| `atc submit abc350/abc350_a` | plan が実フォームの `Python (CPython 3.13.7)`（ID 6082）を一意解決。Turnstile 検出で browser handoff 経路へ |
| handoff 実行 | 専用 Chrome の公式 submit ページで task=`A - Past ABCs`、言語=`Python (CPython 3.13.7)`、source 記入済みを CDP で確認（`submit-form-350f.webp`）。**Submit は未押下** |
| **PyPy handoff（TUI 経由、runtime=pypy）** | TUI の `s`→`y` で `Python (PyPy 3.11-v7.3.20)`（ID 6083）を一意解決し handoff。専用 Chrome の実公式 submit ページで task=`abc350_a`、言語=`Python (PyPy 3.11-v7.3.20)`（`data.LanguageId`=6083）、source 186 bytes 記入済みを CDP で確認（`submit-form-pypy.webp`）。**Submit は未押下** |

## ファイル

- `tui-stale.txt` / `tui-pass.txt` — macOS TUI の STALE→PASS 遷移
- `tui-linux-stale.txt` / `tui-linux-pass.txt` — Linux 同上
- `tui-windows-stale.txt` / `tui-windows-pass.txt` — Windows 同上
  （stale 側は PATH 由来の interpreter 解決差による実例）
- `windows-pypy.txt` — Windows 実 PyPy 7.3.20 の doctor/test 出力
- `tui-settings-runtime-pypy.txt` — TUI settings の
  `runtime ‹ pypy ›` + `language ‹ auto ›`（override 解除）
- `tui-pypy-pass.txt` — TUI `t` による PyPy 3/3 PASS
- `tui-submit-confirm-pypy.txt` / `tui-submit-feedback-pypy.txt` —
  TUI `s`/`y` の submit confirm（PyPy ID 6083）と handoff 結果
- `tui-switch-back-stale.txt` / `tui-cpython-pass.txt` —
  pypy→python 切替で STALE 化 → 再 test で CPython PASS 復帰
- `submit-form-pypy.webp` — PyPy handoff 記入後の実公式 submit
  フォーム（Submit 未押下）
- `review-964.md` — PR #964（#963 是正）の独立レビュー記録
- `submit-form-350f.webp` — handoff 記入後の公式 submit フォーム
  （新 freeze SHA、Submit 未押下）
- `taskpage-python-chip.webp` — 公開タスクページの atc チップ
  （前回 freeze `8ce2a3a` で取得。拡張の `test.status` 表示経路は
  #963 で非変更のためそのまま有効）

## 未実施事項

- 実提出・公式判定（#597 人間受入 NOT_RUN 継続。Submit ボタンは
  人間の承認境界として未押下のまま）
- TUI の対話操作は settings runtime 切替・test・submit confirm・
  handoff feedback までを実 pty で確認。他画面の網羅的操作は
  unit test で担保

## 前回 freeze（`8ce2a3a`）からの差分メモ

- #963 により Python provenance の env identity が
  `path|mtime|size|probe` 形式に強化。旧形式で記録された結果は
  一度だけ stale 判定になる（意図した無効化）。
- `tests/test_python.rs` の prepare profile 期待値を runtime
  一致に修正（PyPy 実機導入で顕在化した test 側の潜在 bug）。
