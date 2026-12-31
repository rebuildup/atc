# release-3-5-0 実機検証証跡

#945 Python/PyPy 正式対応の freeze 検証。frozen binary
`target/release/atc`（`atc 3.5.0`、freeze SHA `06cebaf`）を
macOS（Apple Silicon）上の実 workspace・実 CPython・実 Chrome
for Testing・実 AtCoder アカウントで検証した。

## 環境

- workspace: `.tmp/verify-350`（agent 管理・検証後に破棄可）
- interpreter: `python` → mise CPython 3.14.11（公式参照版
  CPython 3.13.7 との差分は doctor が warn 表示、提出は妨げない）
- PyPy: 本機に未導入のため実 interpreter 検証は CPython のみ。
  PyPy 経路は `tests/test_python.rs` の installed() skip 機構と
  unit test で担保（実機 PyPy は未実施事項）
- browser: Chrome for Testing 159.0.8154.112、専用プロファイル
  `.tmp/verify-350/chrome-profile`（operator のブラウザ・
  資格情報とは分離）、`--remote-debugging-port=9333`、
  `atc extension` が export した v3.5.0 拡張を load unpacked
- `atc login` / `atc submit` の browser auto-open は PATH shadow
  の `open` stub で無効化し、ペアリング URL は CDP 経由で
  専用 Chrome にのみ開いた（operator のブラウザは不介入）

## 実施項目と結果

| 項目 | 結果 |
|---|---|
| `atc init --language python` | `.atc/template.py` + `config.json runtime=python` 生成。Cargo 系ファイルなし |
| `atc doctor` | CPython 3.14.11 を実測検出、cargo/rustc は N/A、公式参照版との差分を warn 表示。全必須チェック通過 |
| `atc join abc350_a` | `abc350/src/a.py` + `cases/a/` 生成（Rust パッケージ構成を生成しない） |
| `atc test abc350/abc350_a` | 実 CPython で 3/3 PASS。`.atc/results` に provenance（fingerprint, full_pass_at）記録 |
| `atc test --prepare` | 構文確認のみで成功（実行なし） |
| `atc test --dependencies-only` | Python family では usage エラーで拒否 |
| `atc submit`（未ログイン） | `not sent: not logged in` で拒否、手動フォールバック URL を表示 |
| `atc extension` | v3.5.0 拡張を export、専用 Chrome に load |
| 実 AtCoder 公開タスクページ + state ペアリング | 拡張チップ `atc サンプル全通過（3/3）` + case 別 PASS を実表示（`taskpage-python-chip.webp`） |
| `atc login` → 実 AtCoder ログイン | 専用プロファイルでログイン完了、拡張経由で session 取込、`logged in as rebuild` |
| `atc submit abc350/abc350_a`（ログイン済み） | plan が実フォームの `Python (CPython 3.13.7)`（ID 6082）を一意解決。Turnstile 検出で browser handoff 経路へ |
| handoff 実行 | 専用 Chrome の公式 submit ページで task=`abc350_a`、言語=`Python (CPython 3.13.7)`、source=a.py 全文（Ace + `sourceCode` 欄 186 bytes）が記入・検証済み。**Submit は未押下**（`submit-form-filled.webp`） |
| 提出非発生の確認 | `submissions/me` に新規 Python 提出なし（最新は 2026-12-20 の既存 Rust 提出のみ） |

## ファイル

- `taskpage-python-chip.webp` — 公開タスクページの atc チップ
  （Python workspace の実 `atc test` 結果を state projection
  経由で表示。v3.5.0 で追加された `test.status` 経路を含む）
- `submit-form-filled.webp` — handoff 記入後の公式 submit
  フォーム（言語 CPython 3.13.7 選択・ソース記入済み、
  Submit 未押下）

## 未実施事項

- PyPy interpreter の実機検証（本機未導入。選択・provenance・
  fingerprint の PyPy 分岐は unit/integration test で担保）
- Windows / Linux 実機での同等操作（CI integration lane の
  3 OS テストで代替。OS 固有差分のある変更なし）
- TUI の実機起動（この環境の pty が cursor position query
  `ESC[6n` に応答せず `terminal clear failed`。公開版 3.4.2 でも
  同一失敗のため環境起因であり v3.5.0 の退行ではない。
  TUI の runtime 解決・settings 切替は unit test 411 件で担保）
- 実提出（Submit ボタン押下）は契約上 agent の範囲外。
  フォームは記入済みのまま残してあり、ユーザー判断で提出可能
