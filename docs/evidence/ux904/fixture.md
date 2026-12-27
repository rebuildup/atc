# 送信境界の検証

実アカウント・公式提出先は使用していない。実機の操作記録とは別に、以下は Windows テストプロセスの出力。確認は実際の TUI 描画関数を 80×24 の TestBackend に出力。公式フォームと判定履歴は模擬であり、認証・公式サイトでの結果照合を証明しない。

## 保存前

```text
 atc  ws  1 [abc351 ▾]                                            AUTO  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc351_b (abc351/b) abc351/src/b.rs            │
│▎ b      PASS  █ 1/1   --   ││                                                │
│                            ││── sample cases ──                              │
│   ╭ submit ──────────────────────────────────────────────────────────────╮   │
│   │abc351/abc351_b                                                       │   │
│   │C:\Users\guest\AppData\Local\Temp\.tmpANexBw\abc351\src\b.rs          │   │
│   │Rust (1.89.0) (ID 6900)                                               │   │
│   │Local compiler parity with AtCoder is unverified                      │   │
│   │all cases passed for this source and case set                         │   │
│   │Previous run: 1/1 passed                                              │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │              Enter/y: submit to AtCoder · Esc/n: cancel              │   │
│   ╰──────────────────────────────────────────────────────────────────────╯   │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[Enter] submit  [Esc] cancel
```

## 確認中に外部保存

```text

 atc  ws  1 [abc351 ▾]                                            AUTO  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc351_b (abc351/b) abc351/src/b.rs            │
│▎ b      STALE     --       ││                                                │
│                            ││── sample cases ──                              │
│   ╭ submit ──────────────────────────────────────────────────────────────╮d) │
│   │abc351/abc351_b                                                       │   │
│   │C:\Users\guest\AppData\Local\Temp\.tmpANexBw\abc351\src\b.rs          │   │
│   │Rust (1.89.0) (ID 6900)                                               │   │
│   │Local compiler parity with AtCoder is unverified                      │   │
│   │UNVERIFIED: source or tests changed. Esc: reopen submit.              │   │
│   │Previous run: 1/1 passed                                              │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │                                                                      │   │
│   │              Enter/y: submit to AtCoder · Esc/n: cancel              │   │
│   ╰──────────────────────────────────────────────────────────────────────╯   │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
```

## 編集前に始めたテストの遅延完了

```text
[Enter] submit  [Esc] cancel

 atc  ws  1 [abc351 ▾]                                            AUTO  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc351_b (abc351/b) abc351/src/b.rs            │
│▎ b      STALE     --       ││                                                │
│                            ││── sample cases ──                              │
│                            ││saved tests are stale (source or cases changed) │
│                            ││Previous run only - t: retest all               │
│                            ││  case 1 (sample_1.in) was PASS    12ms         │
│                            ││    enter/space: expand i/o                     │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
```

## 未送信と結果不明

認証要求のローカル HTML は送信前に拒否。応答断・宛先違いは 127.0.0.1 の一回限りのテストサーバーに空のフィールドを送った結果。各試行で2件目の接続がないことも検査した。結果不明時には再試行せず本人の提出一覧を先に確認する。

```text
not sent: the official form requires browser authentication (Turnstile)
Open the official form for abc350/abc350_a. Complete authentication, select Rust (browser selection unverified), then paste and verify the contents of C:\Users\guest\AppData\Local\Temp\.tmpiKahKy\abc350\src\a.rs before clicking Submit yourself.
https://atcoder.jp/contests/abc350/tasks/abc350_a
submit outcome unknown (redirect without submissions/me target (http 302)); check your submissions before retrying
https://atcoder.jp/contests/abc350/submissions/me
submit outcome unknown (no classifiable POST response); check your submissions before retrying
https://atcoder.jp/contests/abc350/submissions/me
```
