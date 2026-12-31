# atc v3.6.0 監査是正（#978 / #979）実機受け入れ検証エビデンス

- 対象: `release-3-6-0` freeze SHA `8d8c75776366aae477b8753f19deea14100951ce`（`atc 3.6.0`）
- 凍結検証: `scripts/validate-release.sh` 全緑（fmt/clippy/cargo test 464+4+6/拡張 JS 116/release build）
- macOS バイナリ: `target/release/atc`（freeze ビルド）
- Windows バイナリ: CI candidate `atc-candidate-8d8c757…-x86_64-pc-windows-msvc`（run 52969540678、release lane 3 OS + candidate 4 target 全緑）を device-windows に転送して実行
- 実ネットワーク・実 AtCoder・専用 Chrome for Testing（CDP :9333、`.tmp/verify-350/chrome-profile`、atc 拡張 3.6.0）を使用。モックなし。
- 作業場: `.tmp/verify-361/ws-legacy`（v3.5.0 実成果物のコピー）、`.tmp/verify-361/ws-join`（新規）、device-windows `verify-361`
- 生データ: `logs/979-*`（JSON・画面キャプチャともに `979-` prefix）

## A. #978 旧版判定履歴の保全 — PASS

`ws-legacy` は v3.5.0 で実際に `atc test` した `.tmp/verify-350` のコピーで、
`.atc/results/abc350/abc350_a.json` は旧スキーマ `{"test": {...}}`（単一スロット、
provenance fingerprint `d08202854fd2…`、python interpreter identity 入り）を保持していた。

1. `atc test`（variant は python のみ）→ legacy スロットが `tests.python` に移行。**fingerprint `d0820285…` は移行前と同一**で `runtime: "python"` が付与。`test` スロットは消滅（`logs/979-results-ws-legacy-abc350_a.json`）。
   - 注意: この手順では python が最初の test 実行だったため「初回が別 variant」の反例にはならない。真の反例（legacy=python に対し `@rust` を ws 初回 test として実行）は `EVIDENCE-ADDENDUM.md` A（`ws-legacy2`）で実施・PASS。
2. `atc join abc350_a --language rust` → Python パッケージに `Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`.cargo/config.toml` が **pinned env として追加**され `src/a.rs` が作成（下記 B の是正を兼ねる）。この時点の selection は `rust`。
3. `atc test abc350/abc350_a@rust` → rust verdict が記録されても legacy python 判定は `tests.python` に正しく帰属・保全。
4. `atc test abc350/abc350_a@python` → `tests.python` が更新。最終 JSON: `tests = {python: all_pass=true fp=d0820285…, rust: all_pass=true fp=861dd71e…}`、`test` スロットなし。判定履歴の喪失なし。

## B. #979 join 時言語選択 → 編集・テスト・提出 — PASS

### B-1 CLI（macOS、`ws-join`）

1. `atc init`（既定 rust）→ `atc join abc350_a --language python` → **`.atc/selections.json` に `"abc350/abc350_a": "python"` が join 時点で永続化**（`logs/979-selections-ws-join.json`）。パッケージは `src/a.py` + `cases/a/` のみで Cargo ファイルなし。
2. `a.py` 実装 → **`atc test`（フラグ無し）→ 3/3 PASS**、結果は `tests.python`。
3. **`atc submit abc350/abc350_a`（フラグ無し）→ `Python (CPython 3.13.7) (ID 6082)` を一意解決** → 専用ブラウザで公式フォームに task=`abc350_a`・言語=6082・source=186 bytes を記入・検証（`logs/979-submit-form-cdp.json`）。**Submit 未押下・POST 0**。
4. `atc join abc350_a --language rust` → selection が `rust` に更新、`a.rs` + pinned env 追加。裸 `atc test` → **rust variant で cargo build・3/3 PASS**。`@python` → python variant 独立 PASS。`tests = {python, rust}`。
5. `atc join abc350_b`（`--language` 無し）→ `b.rs` 追加のみ、**selections.json に新規エントリなし**（単一問題・明示言語のみ記録の契約どおり）。

### B-2 TUI 実エディター（macOS、実 nvim）

`EDITOR=nvim` で frozen `atc` を実 pty 起動（`.tmp/verify-361/tui-edit2.py`）:

- `e` → **実 nvim が `abc350/src/a.py`（選択済み python variant）を開く**（`logs/979-mac-nvim-a-py.txt`、nvim statusline `abc350/src/a.py python utf-8`）。
- 実編集 `# edited in nvim via TUI` 挿入 → `:wq` 保存 → ダッシュボード復帰（suspend/resume 動作）。
- `t` → **python variant 3/3 PASS**（`logs/979-mac-tui-test-pass.txt`、rail `a python PASS ███ 3/3`、inspector は `abc350/src/a.py`）。
- variant ピッカー（`v`）: rust-only の `abc350_b` で行 `[rust(current), python(new — enter fetches), pypy(new — enter fetches)]` を確認し、**`pypy` 行を選択 → join がキューされ `b.py` 生成 + selection `pypy` 記録**（`logs/979-mac-variant-picker.txt` / `979-mac-picker-joined.txt`。ピッカー行の `(new — enter fetches)` → 実際に fetch される一連の流れを実機確認）。

### B-3 Windows 実機（device-windows、candidate msvc バイナリ）

- `atc init` → `atc join abc350_a --language python` → `selections.json` = python、`src/a.py` のみ（Cargo 無し）。
- `a.py` 実装 → **裸 `atc test` → CPython で 3/3 PASS**。
- `atc join abc350_a --language rust` → **Python パッケージへ pinned env（`Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`.cargo/`）が install され `a.rs` 追加**、selection → rust（review 指摘の env 欠落 bug が Windows でも是正済みであることを確認）。
- `atc test @python` → selection が python に戻り 3/3 PASS。
- **TUI 実エディター**: `ssh -tt`（ConPTY）+ `$EDITOR=nvim` で `e` → nvim が `a.py` を開き、`# edited in nvim on Windows` を実挿入・`:wq`（`logs/979-win-a-py-edited.txt` でファイル内容を確認）。編集後ダッシュボードは `a python STALE` を表示（`logs/979-win-tui-stale.txt`）→ `t` で再試験 → **`a python PASS ███ 3/3`**（`logs/979-win-tui-pass.txt`）。STALE→PASS の遷移を実機採取。
- `atc test @rust`（binutils 未整備の初回環境）: MSVC リンカ無し・GNU toolchain も `as.exe` 欠落で dlltool が import library を作れず **CE を正しく報告**。その後 WinLibs 導入 + gnu toolchain で **3/3 PASS を達成**（`EVIDENCE-ADDENDUM.md` D）。

## C. v3.5.0 → v3.6.0 操作比較（#979 観点）

v3.5.0 では言語は ws 単位で、variant 追加には collection 作り直しが必要だった。v3.6.0 では `join --language` の言語選択がそのまま selections.json に残り、以後の `test`/`submit`/TUI の `e`/`v` が再指定なしでその variant を駆動する。実測で `join --language python` → 裸 `test` → 裸 `submit`（CPython 6082 解決）→ TUI `e`（a.py）→ `t`（PASS）まで一度も `--language`/`@runtime` を再入力していない。

## 未実施・制約

- 実提出・公式判定（#597 人間受入 NOT_RUN 継続。handoff は Submit 手前まで）
- ブラウザセッション失効に伴う `@pypy`/`@rust` handoff 読戻し・TUI submit は `EVIDENCE-ADDENDUM.md` F で追跡
- 追加検証（真の反例・PyPy 3 OS・Linux candidate・Windows Rust native・WA→修正→PASS）は `EVIDENCE-ADDENDUM.md` に集約
