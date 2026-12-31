# ABC081 B の編集と判断

時刻は各端末の記録開始からの経過秒。各節は凍結版 B → 一時統合版 A の順。表示内容は端末出力を復元し、アカウント・端末名を匿名化したもの。

## 保存直後

Brail +7.35 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      PASS  ███ 3/3   -- ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  PASS   1128ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in)  PASS   1152ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  PASS   1165ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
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
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +11.71 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      STALE     --       ││                                                │
│                            ││── sample cases ──                              │
│                            ││saved tests are stale (source or cases changed) │
│                            ││Previous run only - t: retest all               │
│                            ││  case 1 (sample_1.in) was PASS  1065ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in) was PASS  1059ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in) was PASS  1059ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## 再起動して B に戻る

Brail +22.34 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      PASS  ███ 3/3   -- ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  PASS   1128ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in)  PASS   1152ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  PASS   1165ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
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
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +19.82 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      STALE     --       ││                                                │
│                            ││── sample cases ──                              │
│                            ││saved tests are stale (source or cases changed) │
│                            ││Previous run only - t: retest all               │
│                            ││  case 1 (sample_1.in) was PASS  1065ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in) was PASS  1059ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in) was PASS  1059ms         │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## WA・PASS・WA

Brail +30.40 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      WA  █░░ 1/3   --   ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  WA    964ms             │
│                            ││    █████░░░░░ 964/2000ms                       │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││    stdout: 1                                   │
│                            ││    stderr: [src\b.rs:12:5] min_v2 = 2          │
│                            ││    full output: atc test abc081/abc081_b --case│
│                            ││1 --json                                        │
│                            ││  case 2 (sample_2.in)  PASS    970ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  WA    968ms             │
│                            ││    █████░░░░░ 968/2000ms                       │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +26.00 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      WA  █░░ 1/3   --   ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  WA    801ms             │
│                            ││    ████░░░░░░ 801/2000ms                       │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││    stdout: 1                                   │
│                            ││    stderr: [src\b.rs:12:5] min_v2 = 2          │
│                            ││    full output: atc test abc081/abc081_b --case│
│                            ││1 --json                                        │
│                            ││  case 2 (sample_2.in)  PASS    807ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  WA    800ms             │
│                            ││    ████░░░░░░ 800/2000ms                       │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││Ctrl+D/U more | 3 run fail:1,3                  │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## Ctrl+D を1回

Brail +31.41 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││    stderr: [src\b.rs:12:5] min_v2 = 2          │
│  a      --        --       ││    full output: atc test abc081/abc081_b --case│
│▎ b      WA  █░░ 1/3   --   ││1 --json                                        │
│                            ││  case 2 (sample_2.in)  PASS    970ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  WA    968ms             │
│                            ││    █████░░░░░ 968/2000ms                       │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││    stdout: 7                                   │
│                            ││    stderr: [src\b.rs:12:5] min_v2 = 8          │
│                            ││    full output: atc test abc081/abc081_b --case│
│                            ││3 --json                                        │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +27.10 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││        8 12 40                                 │
│  a      WA  ░░ 0/2   --    ││    expected: 2                                 │
│▎ b      WA  █░░ 1/3   --   ││    stdout: 1                                   │
│                            ││    stderr: [src\b.rs:12:5] min_v2 = 2          │
│                            ││    full output: atc test abc081/abc081_b --case│
│                            ││1 --json                                        │
│                            ││  case 2 (sample_2.in)  PASS    807ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  WA    800ms             │
│                            ││    ████░░░░░░ 800/2000ms                       │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││    stdout: 7                                   │
│                            ││    stderr: [src\b.rs:12:5] min_v2 = 8          │
│                            ││    full output: atc test abc081/abc081_b --case│
│                            ││3 --json                                        │
│                            ││                                                │
│                            ││Ctrl+D/U end | 3 run fail:1,3                   │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## 両失敗と成功時の stderr 案内

Bdebug +45.51 秒

```text
  input:
    3
    8 12 40
  expected: 2
  stdout: 1
  stderr: [src\b.rs:12:5] min_v2 = 2
  rerun: atc test abc081/abc081_b --case 1
  full output: atc test abc081/abc081_b --case 1 --json

abc081/b case 3 (sample_3.in)
  WA: output differs from expected
  input:
    6
    382253568 723152896 37802240 379425024 404894720 471526144
  expected: 8
  stdout: 7
  stderr: [src\b.rs:12:5] min_v2 = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
1 passing case(s) wrote stderr. Use --case N or --verbose to see it.
1 passed, 2 failed
build 4264 ms · run 992 ms · total 5497 ms
error: some cases failed
UX>
```

Adebug +43.20 秒

```text
  input:
    3
    8 12 40
  expected: 2
  stdout: 1
  stderr: [src\b.rs:12:5] min_v2 = 2
  rerun: atc test abc081/abc081_b --case 1
  full output: atc test abc081/abc081_b --case 1 --json

abc081/abc081_b case 3 (sample_3.in)
  WA: output differs from expected
  input:
    6
    382253568 723152896 37802240 379425024 404894720 471526144
  expected: 8
  stdout: 7
  stderr: [src\b.rs:12:5] min_v2 = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
PASS with stderr: atc test abc081/abc081_b --case 2
1 passed, 2 failed
build 2655 ms · run 825 ms · total 3666 ms
error: some cases failed
UX>
```

## 単体の dbg!

Bdebug +52.05 秒

```text
  expected: 8
  stdout: 7
  stderr: [src\b.rs:12:5] min_v2 = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
1 passing case(s) wrote stderr. Use --case N or --verbose to see it.
1 passed, 2 failed
build 4264 ms · run 992 ms · total 5497 ms
error: some cases failed
UX> atc test abc081/abc081_b --case 2
PASS abc081/b  case 2 (sample_2.in)  43ms

abc081/b case 2 (sample_2.in)
  input:
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src\b.rs:12:5] min_v2 = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1514 ms · run 54 ms · total 1835 ms
UX>
```

Adebug +49.43 秒

```text
  expected: 8
  stdout: 7
  stderr: [src\b.rs:12:5] min_v2 = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
PASS with stderr: atc test abc081/abc081_b --case 2
1 passed, 2 failed
build 2655 ms · run 825 ms · total 3666 ms
error: some cases failed
UX> atc test abc081/abc081_b --case 2
PASS abc081/abc081_b  case 2 (sample_2.in)  69ms

abc081/abc081_b case 2 (sample_2.in)
  input:
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src\b.rs:12:5] min_v2 = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1701 ms · run 87 ms · total 2012 ms
UX>
```

## 単体合格の表示

Brail +36.95 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      1/1  █ 1/1   --    ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 2 (sample_2.in)  PASS     43ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││── other case files ──                          │
│                            ││  case 1 (sample_1.in)  unrun                   │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││  case 3 (sample_3.in)  unrun                   │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +32.62 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      PARTIAL  █ 1/1   --││                                                │
│                            ││── sample cases ──                              │
│                            ││partial test pass only                          │
│                            ││  case 2 (sample_2.in)  PASS     69ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││── other case files ──                          │
│                            ││  case 1 (sample_1.in)  unrun                   │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││  case 3 (sample_3.in)  unrun                   │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## CE の場所

Bdebug +60.99 秒

```text
  stderr: [src\b.rs:12:5] min_v2 = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1514 ms · run 54 ms · total 1835 ms
UX> nvim -u NONE -i NONE -n abc081/src/b.rs
UX> atc test abc081/abc081_b
error: CE: cargo build failed for b; cases were not run
error[E0277]: cannot add `&str` to `u32`
  --> src\b.rs:14:29
   |
14 |     writeln!(out, "{}", ans + "oops").unwrap();
   |                             ^ no implementation for `u32 + &str`
   |
   = help: the trait `Add<&str>` is not implemented for `u32`
   = help: the following other types implement trait `Add<Rhs>`:
             `&u32` implements `Add<u32>`
             `&u32` implements `Add`
             `u32` implements `Add<&u32>`
             `u32` implements `Add`

For more information about this error, try `rustc --explain E0277`.
error: could not compile `abc081` (bin "b") due to 1 previous error
UX>
```

Adebug +56.85 秒

```text
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1701 ms · run 87 ms · total 2012 ms
UX> nvim -u NONE -i NONE -n abc081/src/b.rs
UX> atc test abc081/abc081_b
error: abc081/abc081_b (abc081\src\b.rs): CE: cargo build failed for b; cases we
re not run
error[E0277]: cannot add `&str` to `u32`
  --> src\b.rs:14:29
   |
14 |     writeln!(out, "{}", ans + "oops").unwrap();
   |                             ^ no implementation for `u32 + &str`
   |
   = help: the trait `Add<&str>` is not implemented for `u32`
   = help: the following other types implement trait `Add<Rhs>`:
             `&u32` implements `Add<u32>`
             `&u32` implements `Add`
             `u32` implements `Add<&u32>`
             `u32` implements `Add`

For more information about this error, try `rustc --explain E0277`.
error: could not compile `abc081` (bin "b") due to 1 previous error
UX>
```

## CE 時のレール

Brail +46.05 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      0/0   0/0   --     ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  unrun                   │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││  case 2 (sample_2.in)  unrun                   │
│                            ││    input: 4                                    │
│                            ││        5 6 8 10                                │
│                            ││    expected: 0                                 │
│                            ││  case 3 (sample_3.in)  unrun                   │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +39.95 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      UNRUN     --       ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  unrun                   │
│                            ││    input: 3                                    │
│                            ││        8 12 40                                 │
│                            ││    expected: 2                                 │
│                            ││  case 2 (sample_2.in)  unrun                   │
│                            ││    input: 4                                    │
│                            ││        5 6 8 10                                │
│                            ││    expected: 0                                 │
│                            ││  case 3 (sample_3.in)  unrun                   │
│                            ││    input: 6                                    │
│                            ││        382253568 723152896 37802240 379425024  │
│                            ││404894720 471526144                             │
│                            ││    expected: 8                                 │
│                            ││                                                │
│                            ││                                                │
│                            ││                                                │
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## 全件再試験

Brail +61.23 秒

```text
 atc  uxB  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      --        --       ││ML 256 MiB  3 cases  -12                        │
│▎ b      PASS  ███ 3/3   -- ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  PASS    809ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in)  PASS    817ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  PASS    825ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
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
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

Arail +47.54 秒

```text
 atc  uxA  2 [all ▾]                                               PIN  ○ guest
╭────────────────────────────╮╭────────────────────────────────────────────────╮
│ label  test     submit   sr││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  │
│  a      WA  ░░ 0/2   --    ││ML 256 MiB  3 cases  -12                        │
│▎ b      PASS  ███ 3/3   -- ││                                                │
│                            ││── sample cases ──                              │
│                            ││  case 1 (sample_1.in)  PASS    955ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 2 (sample_2.in)  PASS    963ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
│                            ││  case 3 (sample_3.in)  PASS    956ms           │
│                            ││    stderr captured · enter/space: expand i/o   │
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
╰────────────────────────────╯╰────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  …  [q] quit
```

## A・B 一括

Bdebug +87.11 秒

```text
PASS abc081/b  case 1 (sample_1.in)  79ms
PASS abc081/b  case 2 (sample_2.in)  69ms
PASS abc081/b  case 3 (sample_3.in)  66ms

abc081/a case 1 (sample_1.in)
  WA: output differs from expected
  input: 101
  expected: 2
  stdout: (empty)
  rerun: atc test abc081/abc081_a --case 1
  full output: atc test abc081/abc081_a --case 1 --json

abc081/a case 2 (sample_2.in)
  WA: output differs from expected
  input: 000
  expected: 0
  stdout: (empty)
  rerun: atc test abc081/abc081_a --case 2
  full output: atc test abc081/abc081_a --case 2 --json
3 passing case(s) wrote stderr. Use --case N or --verbose to see it.
3 passed, 2 failed
build 6128 ms · run 1160 ms · total 7755 ms
error: some cases failed
UX>
```

Adebug +68.59 秒

```text
PASS abc081/abc081_b  case 3 (sample_3.in)  26ms

abc081/abc081_a case 1 (sample_1.in)
  WA: output differs from expected
  input: 101
  expected: 2
  stdout: (empty)
  rerun: atc test abc081/abc081_a --case 1
  full output: atc test abc081/abc081_a --case 1 --json

abc081/abc081_a case 2 (sample_2.in)
  WA: output differs from expected
  input: 000
  expected: 0
  stdout: (empty)
  rerun: atc test abc081/abc081_a --case 2
  full output: atc test abc081/abc081_a --case 2 --json
PASS with stderr: atc test abc081/abc081_b --case 1
PASS with stderr: atc test abc081/abc081_b --case 2
PASS with stderr: atc test abc081/abc081_b --case 3
3 passed, 2 failed
build 497 ms · run 95 ms · total 962 ms
error: some cases failed
UX>
```

## 自動ビルド許可・連続保存後

Bwide +31.06 秒

```text
 atc  uxB  2 [all ▾]                                                                                       PIN  ○ guest
╭─────────────────────────────────────────╮╭───────────────────────────────────────────────────────────────────────────╮
│ label  test     submit   src   live     ││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  ML 256 MiB  3 cases  -12   │
│  a      WA  ░░ 0/2   --         7m     -││                                                                           │
│▎ b      PASS  ███ 3/3   --         11s  ││── sample cases ──                                                         │
│                                         ││  case 1 (sample_1.in)  PASS     79ms                                      │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││  case 2 (sample_2.in)  PASS     69ms                                      │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││  case 3 (sample_3.in)  PASS     66ms                                      │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
╰─────────────────────────────────────────╯╰───────────────────────────────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  [c] contests  [,] settings  [a] follow  [q] quit
```

Awide +32.85 秒

```text
 atc  uxA  2 [all ▾]                                                                                       PIN  ○ guest
╭─────────────────────────────────────────╮╭───────────────────────────────────────────────────────────────────────────╮
│ label  test     submit   src   live     ││ abc081_b (abc081/b) abc081/src/b.rs  TL 2 sec  ML 256 MiB  3 cases  -12   │
│  a      WA  ░░ 0/2   --         4m     -││                                                                           │
│▎ b      STALE     --         12s    -- -││── sample cases ──                                                         │
│                                         ││saved tests are stale (source or cases changed)                            │
│                                         ││Previous run only - t: retest all                                          │
│                                         ││  case 1 (sample_1.in) was PASS    53ms                                    │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││  case 2 (sample_2.in) was PASS    60ms                                    │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││  case 3 (sample_3.in) was PASS    52ms                                    │
│                                         ││    stderr captured · enter/space: expand i/o                              │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
│                                         ││                                                                           │
╰─────────────────────────────────────────╯╰───────────────────────────────────────────────────────────────────────────╯
[^P] palette  [t] test  [s] submit  [r] get  [o] open  [J] join  [c] contests  [,] settings  [a] follow  [q] quit
```

## 実行ファイルの更新時刻

Bedits +28.57 秒

```text
120,32
UX> Get-Item .atc/cache/dependency-target/debug/b.exe | Select LastWriteTime

LastWriteTime
-------------
2026/12/27 12:16:25


UX> nvim -u NONE -n -i NONE abc081/src/b.rs
UX> Get-Item .atc/cache/dependency-target/debug/b.exe | Select LastWriteTime

LastWriteTime
-------------
2026/12/27 12:18:42


UX>
```

Aedits +29.08 秒

```text
120,32
UX> Get-Item .atc/cache/dependency-target/debug/b.exe | Select LastWriteTime

LastWriteTime
-------------
2026/12/27 12:17:09


UX> nvim -u NONE -n -i NONE abc081/src/b.rs
UX> Get-Item .atc/cache/dependency-target/debug/b.exe | Select LastWriteTime

LastWriteTime
-------------
2026/12/27 12:19:32


UX>
```

## 追加ケース

Bedits +47.13 秒

```text
UX> atc test abc081/abc081_b --case 2
PASS abc081/b  case 2 (sample_2.in)  1426ms

abc081/b case 2 (sample_2.in)
  input:
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src\b.rs:12:5] min_v2 = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1926 ms · run 1446 ms · total 3587 ms
UX> atc test abc081/abc081_b
PASS abc081/b  case 1 (sample_1.in)  54ms
PASS abc081/b  case 2 (sample_2.in)  57ms
PASS abc081/b  case 3 (sample_3.in)  65ms
3 passing case(s) wrote stderr. Use --case N or --verbose to see it.
3 passed, 0 failed
build 1684 ms · run 87 ms · total 1965 ms
UX> "2`n16 8" | Set-Content abc081/cases/b/custom.in -Encoding Ascii
UX> "3" | Set-Content abc081/cases/b/custom.out -Encoding Ascii
UX> atc test abc081/abc081_b
PASS abc081/b  case 1 (custom.in)  85ms
PASS abc081/b  case 2 (sample_1.in)  127ms
PASS abc081/b  case 3 (sample_2.in)  127ms
PASS abc081/b  case 4 (sample_3.in)  102ms
4 passing case(s) wrote stderr. Use --case N or --verbose to see it.
4 passed, 0 failed
build 1619 ms · run 158 ms · total 2230 ms
UX>
```

Aedits +45.31 秒

```text
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src\b.rs:12:5] min_v2 = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 1448 ms · run 827 ms · total 2444 ms
UX> atc test abc081/abc081_b
PASS abc081/abc081_b  case 1 (sample_1.in)  46ms
PASS abc081/abc081_b  case 2 (sample_2.in)  48ms
PASS abc081/abc081_b  case 3 (sample_3.in)  49ms
PASS with stderr: atc test abc081/abc081_b --case 1
PASS with stderr: atc test abc081/abc081_b --case 2
PASS with stderr: atc test abc081/abc081_b --case 3
3 passed, 0 failed
build 1330 ms · run 82 ms · total 1577 ms
UX> "2`n16 8" | Set-Content abc081/cases/b/custom.in -Encoding Ascii
UX> "3" | Set-Content abc081/cases/b/custom.out -Encoding Ascii
UX> atc test abc081/abc081_b
PASS abc081/abc081_b  case 1 (custom.in)  56ms
PASS abc081/abc081_b  case 2 (sample_1.in)  49ms
PASS abc081/abc081_b  case 3 (sample_2.in)  51ms
PASS abc081/abc081_b  case 4 (sample_3.in)  51ms
PASS with stderr: atc test abc081/abc081_b --case 1
PASS with stderr: atc test abc081/abc081_b --case 2
PASS with stderr: atc test abc081/abc081_b --case 3
PASS with stderr: atc test abc081/abc081_b --case 4
4 passed, 0 failed
build 1350 ms · run 89 ms · total 1835 ms
UX>
```
