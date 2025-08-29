# Amber 言語仕様書 (Draft)

## 1. 概要

Amber は静的型付け・手続き型のコンパイル言語である。  
コンパイルは LLVM をバックエンドに用いる。  
メモリ管理は **手動** を基本とし、`alloc` と `free` によって制御する。

本仕様では、最小限の言語機能を定義する。  
（演算子や関数・型の多くは標準ライブラリで提供される想定）

---

## 2. 字句構造

### 2.1 識別子

Identifier ::= Letter { Letter | Digit | "\_" }

- 先頭は英字でなければならない。
- 予約語は識別子として使用できない。

### 2.2 予約語

以下の語は予約語である。
import, func, return, for, while, if, else, case, match, async, await, alloc, free

### 2.3 コメント

- `//` から行末までがコメント。

### 2.4 リテラル

- 数値リテラル: `0`, `1`, `42`, ...
- 文字列リテラル: `"hello"`
- 配列リテラル: `[1, 2, 3]`

---

## 3. 型

### 3.1 基本

- 組み込み型は存在しない。
- `i64`, `f64` などは標準ライブラリで定義される。

### 3.2 配列型

- `T[]` の形で配列型を表す。
  - 例: `i64[]` は整数型 `i64` の配列。

### 3.3 ポインタ型

- `*T` の形でポインタ型を表す。
  - 例: `*i64` は `i64` へのポインタ。

---

## 4. 関数

### 4.1 定義

```
func FunctionName(ParamList) -> ReturnType {
    Block
}
```

### 4.2 引数

- 各引数は `Type Identifier` の形式で記述する。
- 複数の引数は `,` で区切る。

### 4.3 戻り値

- `-> Type` によって明示的に記述する。

---

## 5. 文

### 5.1 変数宣言

```
Type Identifier = Expression;
```

例:

```
i64[] xs = [1,2,3,4];
```

### 5.2 return 文

```
return Expression;
```

### 5.3 if 文

```
if Expression {
    Block
} else {
    Block
}
```

### 5.4 for 文

```
for Identifier in Expression {
    Block
}
```

### 5.5 式文

```
Expression;
```

### 5.6 メモリ管理

```
ptr = alloc(Type, size);
free(ptr);
```

alloc は型とサイズを指定してメモリを割り当て、ポインタを返す。

free は alloc で確保した領域を解放する

## 6. 式

### 6.1 演算子

現状の仕様では、演算子は標準ライブラリで提供される。
構文上は以下を許可する：

- 二項演算子: `+` `-` `*` `/` `<` `>` `<=` `>=` `==` `!=`
- 論理演算子: `&&` `||`
- 単項演算子: `+` `-` `!` `++` `--`

### 6.2 ポインタ演算子

- &x : 変数 x のアドレスを取る
- \*p : ポインタ p が指す実体を参照（デリファレンス）

### 6.3 関数呼び出し

```
Identifier(Expression, ...)
```

例:

```
println(fib(x));
```

### 6.4 配列リテラル

```
[ Expression, ... ]
```

## 7. ブロック

```
{ Statement* }
```

## 8. サンプルコード

```
func fib(i64 n) -> i64 {
    if n < 2 {
        return n;
    } else {
        return fib(n-1) + fib(n-2);
    }
}

func main() -> i64 {
    i64[] xs = [1,2,3,4];
    for x in xs {
        println(fib(x));
    }
    return 0;
}
```

## 9. 今後の拡張予定

- 型推論 (let 構文)
- match/case 構文
- ジェネリクス（型クラス風）
- 所有権システム
- async/await による非同期処理
