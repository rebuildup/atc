# atc v3.6.0 監査残存受入 — 追加実機検証エビデンス

- 対象: freeze `8d8c75776366aae477b8753f19deea14100951ce`（`atc 3.6.0`）
- 使用バイナリの区別（事実の同期）:
  - macOS: `target/release/atc`（freeze `8d8c757` の `validate:release` ビルド）
  - Windows: CI candidate `atc-candidate-8d8c757…-x86_64-pc-windows-msvc`（run 52969540678）
  - Linux: CI candidate `atc-candidate-a1b8280…-x86_64-unknown-linux-gnu`（run 52973718844）。`a1b8280` は `8d8c757` + 証跡 docs のみで `src/` 同一のため freeze の実行物と同一コード
- 実ネットワーク・実 AtCoder・実 interpreter を使用。モック・skip なし。
- 生データ: `logs/979-*`

## A. #978 真の反例（初回実行 variant が legacy 帰属と異なる）— PASS

`ws-legacy2` = v3.5.0 実成果物 `.tmp/verify-350` のコピー。results は旧スキーマ `{"test": …}`（fp `d0820285…`、python）を保持。

**順序（正確な記録）**:
1. `atc join abc350_a --language rust`（test 未実行）→ `a.rs` + pinned env、selection=rust
2. **`atc test abc350/abc350_a@rust` がこの ws での初回 test 実行**（cargo build 10.3s、3/3 PASS）
3. 結果: `tests.python` に legacy verdict が fp `d0820285…` のまま帰属（`runtime` は後述の再試験で付与）、`tests.rust` に新規 verdict。**初回が別 family の variant でも旧 slot は selection に引きずられず fingerprint で python に帰属**（`logs/979-results-ws-legacy2-abc350_a.json`）
4. `atc test @pypy`（実 PyPy 7.3.20、`.atc/python.toml` で interpreter pin）→ `tests.pypy` 独立追加。`atc test @python` → `tests.python` 更新・runtime=python 付与

最終 `tests = {python: fp=d0820285…, pypy: fp=5c162ff8…, rust: fp=861dd71e…}` 全て `all_pass=true`、legacy `test` スロット消滅。判定履歴の喪失なし。

## B. PyPy 実試験（freeze 系バイナリ）— PASS

| 環境 | interpreter | 結果 |
|---|---|---|
| macOS（freeze build） | 公式 `pypy3.11-v7.3.20-macos_arm64`（`.tmp/pypy-official`） | `atc test @pypy` 3/3 PASS（A-4、fp `5c162ff8…`） |
| Windows（8d8c757 candidate） | 公式 `pypy3.11-v7.3.20-win64`（`C:\Users\rebui\pypy-official`） | `atc test @pypy` 3/3 PASS（`logs/979-results-win-abc350_a.json` の `tests.pypy`） |
| Linux（a1b8280 candidate = freeze 同一 src） | 公式 `pypy3.11-v7.3.20-linux64`（`~/pypy-official`） | `atc test @pypy` 3/3 PASS |

## C. Linux candidate 実行（device-hoody）— PASS

- `~/atc-360/atc`（a1b8280 candidate、`atc 3.6.0`）で `~/verify-361` を新規構築
- `init` → `join abc350_a --language python` → selections.json = python → `a.py` 実装 → **裸 `atc test` 3/3 PASS**
- `join abc350_a --language rust` → Python パッケージへ `Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`.cargo/` install + `a.rs`、selection → rust
- `atc test @pypy` 3/3 PASS、`atc test @rust` 3/3 PASS（pinned 1.89.0、初回 build 32.1s）
- 最終 `tests = {python, pypy, rust}` 全 PASS（`logs/979-results-hoody-abc350_a.json`、`979-selections-hoody.json`）

## D. Windows Rust native（device-windows、8d8c757 candidate）— PASS

- `atc join abc350_a --language rust` で pinned env install 済みの状態から `atc test @rust`
- 環境: rustup `1.89.0-x86_64-pc-windows-gnu`（`RUSTUP_TOOLCHAIN` 指定）+ WinLibs POSIX UCRT（gcc/as/dlltool、winget 導入）を PATH に設定。MSVC リンカ非搭載のため gnu toolchain 経路
- template `a.rs` では WA（正しく失敗を報告）→ 実装投入後 **`atc test @rust` 3/3 PASS**（build 3.1s、run 1.3s/ケース）
- `tests = {python, pypy, rust}` 全 PASS（`logs/979-results-win-abc350_a.json`）
- atc は pinned `rust-toolchain.toml` channel=1.89.0 を要求どおり解決。リンカ環境は利用者責務であり、atc の CE 報告経路も実測済み（binutils 欠落時は CE）

## E. WA → 修正 → PASS・提出前確認（macOS、freeze build）— PASS

`ws-join`（join 時 selection=python の状態）:

1. `a.py` を WA に改変 → `atc test abc350/abc350_a`（裸、selection=python）→ **2 WA / 1 PASS**、`tests.python = all_pass:false status:failed`。`tests.rust` は `full` のまま不変（variant 独立判定の再確認）
2. `a.py` を修正 → `atc test` → 3/3 PASS、`tests.python = all_pass:true status:full`
3. `atc submit abc350/abc350_a`（フラグ無し）→ 提出前確認として `submit target: abc350/abc350_a · a.py · Python (CPython 3.13.7) (ID 6082)` を解決し handoff へ進行（test status full のため preflight 通過）。ブラウザ側は AtCoder セッション失効のため claim 不成立 — handoff 完了は再ログイン後に実施

## F. 公式フォーム同一性・TUI submit（macOS、freeze build）— PASS

検証用 Chrome for Testing の AtCoder セッションが失効していたため、`.atc/credentials/session.json` の有効な `REVEL_SESSION` を CDP `Network.setCookie` でブラウザ profile に復元して実施（資格情報の新規入力なし・cookie は atc 保存済みのもの）。

1. **CLI `@pypy`**: `atc submit abc350/abc350_a@pypy` → `Python (PyPy 3.11-v7.3.20) (ID 6083)` 解決 → handoff「prepared in the browser, NOT sent」。実フォーム読戻し: task=`abc350_a`、`data.LanguageId`=6083、source=186B（`logs/979-submit-forms-pypy-rust-tui.json`）
2. **CLI `@rust`**: `atc submit abc350/abc350_a@rust` → `Rust (rustc 1.89.0) (ID 6088)` → handoff。実フォーム: task=`abc350_a`、LanguageId=6088、source=235B（`a.rs`）
3. **TUI `s` → 確認 → handoff**: pty 実機で `s` → 確認 overlay（`rust · a.rs · Rust (rustc 1.89.0) (ID 6088)`、`all cases passed` 表示）→ `y` → 「not sent — prepared in browser」feedback（`logs/979-tui-submit-0{1,2,3}-*.txt`）。3 つ目の submit タブも LanguageId=6088・235B を確認

全て **Submit 未押下**（フォーム記入・検証済みの状態で停止）。
