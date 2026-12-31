# PR #964（#963 是正）独立レビュー記録

対象: `release-3-5-0` への統合 PR
[#964](https://github.com/rebuildup/atc/pull/964)（merge commit
`b0edccb`）。実装 commit: `e042e17`（本体）、`b014a35`（Windows CI
修正）。

## レビュー実施形態

実装者とは別コンテキストの独立レビューとして、PR 差分全体と #963
の受入条件を照合する read-only レビューを実施した。レビューアは
コードを変更せず、指摘と判定のみを返した。

## 照合した受入条件

- provenance が「実際に launch した interpreter」の identity を
  記録すること（`Interpreter::launch_identity` = disk identity
  （path+mtime+size）+ probe fingerprint、`python::fingerprint()`
  がこれを返す）。
- interpreter を run 開始時に一度だけ解決し、全 Python ターゲットで
  共有すること（`engine` が `prepare_launch` 経由で共有
  `interpreter` を保持）。
- run 中の `python.toml` / PATH / runtime 変更が後続ターゲットへ
  silent 適用されず、finish 時の再解決 divergence で Stale 化する
  こと。
- 同パス同版のファイル置換・消失が fail-closed（`disk_identity`
  が `None`）であること。

## 結果

**Approve。** 受入条件の未達・見落としは認められなかった。

確認された副作用（意図どおりとして記録）:

- #963 以前の旧形式 fingerprint で記録された Python 結果は、一度
  だけ Stale 判定になる。契約変更として意図された無効化であり、
  `EVIDENCE.md`「#963 で変わった契約」にも記載済み。
- Windows CI で `src/workspace/python/tests.rs` が unix 専用 API
  （`PermissionsExt` 等）を無条件 import して失敗。`b014a35` で
  `#[cfg(all(test, unix))]` ゲートを付与して修正済み。
- fake shell interpreter を使う
  `engine/tests.rs::python_targets_bind_launch_identity` が、run 中の
  config 変更が新 identity を bind しないことを直接検証している。

## 後続の実機確認

レビュー後の freeze `fec938e` での実機検証（本ディレクトリの
`EVIDENCE.md`）において、interpreter 差替→`STALE`→再 test→`PASS`
の遷移を macOS / Linux / Windows の TUI 実 pty で確認済み。
Windows では PATH 由来の shim/実体解決差が #963 の意図どおり
Stale 化する実例を採取した（`tui-windows-stale.txt`）。
