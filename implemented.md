# Amber — 実装済み機能まとめ

このファイルは現時点（2025-08-29）でリポジトリに実装済みの機能・検証手順・未解決事項・次の作業候補をまとめたものです。

## 概要

プロジェクト「Amber」は小さなコンパイラ/実験言語で、フロントエンド（字句・構文・意味解析）と 2 種類のバックエンド（簡易内部コード生成 + LLVM(IR)）の一部が実装されています。

## 実装済みコンポーネント

- 字句解析 (lexer)

  - `src/lexer.rs` に字句解析器が実装されています。
  - 基本的なトークン（識別子、数値、文字列、記号、予約語など）に対応。

- 構文解析 (parser)

  - `src/parser.rs` に再帰下降パーサが実装されています。
  - 関数定義、ブロック、文（変数宣言、return、if、for、free、式文）や配列リテラル、関数呼び出し、アドレス/デリファレンス等を解析可能。
  - 単体テストが含まれ、基本的な文法パターンをカバーしています。

- 意味解析 (semantic)

  - `src/semantic.rs` に簡易セマンティックアナライザを実装。
  - スコープ管理、変数/関数シグネチャの登録、型チェック（i64, string, bool, 配列, ポインタ）を実施。
  - for ループの式が配列であること等のチェックを実装。

- 簡易コード生成 (IR-like internal)

  - `src/codegen.rs` にスタックベースの簡易命令列を生成する実装。
  - 命令列を文字列化する `into_strings()` を持ち、`main`（feature なし）実行時に表示できます。
  - 単体テストで生成命令の一部を検証。

- LLVM バックエンド（部分実装）

  - `src/codegen_llvm.rs` に LLVM(IR) を生成するバックエンドを実装（feature `llvm` により有効化）。
  - 実装済みの機能（主な点）:
    - 数値リテラルの i64 定数生成
    - 文字列リテラルをモジュールスコープの null 終端 const array として生成（キャッシュあり）
    - 配列リテラル: スタック上に `alloca` し、各要素を `store` で初期化
    - ポインタ操作: `AddressOf` はローカルの alloca ポインタを返し、`Pointer`（デリファレンス）は `load` を行う
    - 基本的な式（四則演算、比較、論理）と制御構造（if）を IR に lowering
  - `examples/emit_llvm_example.rs` のサンプルが存在。`--features llvm` でビルド/実行し、IR を出力可能。

- CLI ラッパー
  - `src/main.rs` を完成させ、次のパイプラインを実行:
    1. ファイル読み込み
    2. lexer
    3. parser
    4. semantic
    5. backend: `--features llvm` 時は `codegen_llvm::emit_llvm` を呼び出して LLVM IR を標準出力に出力。feature 無効時は簡易コード生成の文字列を出力。

## 検証手順（再現済み）

- LLVM IR を生成して llc でアセンブルする一連の手順（ローカルで実行済み）:

```sh
# ビルド（LLVM backend を使う場合）
cargo build --features llvm

# コンパイラで .amb をコンパイルして LLVM IR を標準出力に出力
./target/debug/amber main.amb > main.ll

# llc でアセンブル
llc main.ll -o main.s

# （任意）clang でリンクして実行可能バイナリを作る
clang main.s -o main
./main
```

注意: `amber` 実行時にデバッグログやビルド出力が stderr に流れるように整理済み（IR 出力は純粋な IR のみを stdout に出力するよう変更）。

## テスト状況

- `src/parser.rs` / `src/codegen.rs` / `src/semantic.rs` にいくつかユニットテストが存在し、プロジェクト内で実行可能です。
- `cargo test --features llvm` を実行して一部のテストを通せます（LLVM feature は inkwell/LLVM 環境に依存）。

## 既知の制約・警告

- inkwell と LLVM バージョン依存性:

  - このバックエンドは inkwell 0.4（LLVM15）を前提に実装されています。環境に llvm15 のランタイムが必要です（例: llvm15-libs 等）。
  - inkwell の API (Builder::build\_\*) の多くが Result を返すため、現実装では `.expect(...)` で簡易的にアンラップしています。より丁寧なエラーハンドリングが望ましい。

- 警告:

  - `src/codegen_llvm.rs` に未使用のインポート（`BasicTypeEnum`）が残っています。ビルドは通りますが警告が出ます。

- 未実装/改善余地:
  - for ループの完全な lowering（配列長・反復処理）
  - メモリ管理（malloc/free）やランタイムライブラリ
  - LLVM backend の単体テスト（IR の出力が期待どおりであることを検証するテスト）
  - `build_*` の Result を unwrap する代わりに、明示的なエラー戻しや診断を行う

## 主要な変更・生成されたファイル

- 主要実装ファイル
  - `src/lexer.rs` — 字句解析
  - `src/parser.rs` — 構文解析（デバッグ出力は log::debug に変更）
  - `src/semantic.rs` — 意味解析
  - `src/codegen.rs` — 簡易内部コード生成
  - `src/codegen_llvm.rs` — LLVM backend（feature-gated）
  - `src/main.rs` — CLI: lex->parse->semantic->backend のパイプライン
  - `examples/emit_llvm_example.rs` — LLVM backend の簡単な実行例

## 今後の推奨タスク (優先順)

1. LLVM 出力のユニットテストを追加して、生成される IR の要所（関数定義、文字列グローバル、配列初期化、ポインタ操作）が正しいことを自動検証する。
2. `codegen_llvm.rs` の未使用インポートを削除し、`cargo fix` を掛けて警告を解消する。
3. `build_*` 系の Result をより穏当なエラー処理に置き換える（panic/.expect の削減）。
4. for ループと配列ランタイムの完全化、または簡易ランタイムの導入。
5. CI（例: GitHub Actions）で `cargo test` と、可能なら LLVM を使ったビルド/llc/clang のワークフローを自動化する。
