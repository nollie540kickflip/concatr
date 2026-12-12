# アーキテクチャと設計判断（Explanation）

このドキュメントでは、`concatr` のコードベース構造と、その背後にある設計判断（「なぜこの構造を選んだか」）を解説します。

---

## 1. 全体アーキテクチャ

`concatr` は **TUI 非依存のドメイン層（`src/core/`）** と **TEA（The Elm Architecture）ベースの UI 層（`src/app.rs`, `src/event.rs`, `src/ui/`）** に明確に分離しています。

```mermaid
flowchart LR
    CLI["main.rs (clap + ratatui::run)"] --> Loop["Event Loop"]
    Loop --> Event["event.rs (KeyEvent / mpsc poll)"]
    Event --> Update["app.rs (Model & Update)"]
    Update --> Core["core/ (encoding, scanner, preview, merger)"]
    Core -->|"mpsc::Sender<MergeEvent>"| Event
    Update --> View["ui/ (4-Pane + Popup View)"]
    Theme["theme.rs (Tokyo Night)"] --> View
```

### なぜ `core/` と `ui/` を分離しているか
- **テスト容易性**: `core/` は `ratatui` や `crossterm` に一切依存しないため、文字コード判定・BOM 除去・ヘッダスキップ・キャンセル時のクリーンアップなどを純粋な単体テスト（`cargo test`）で高速に検証できます。
- **再利用性**: 将来的にヘッドレス CLI モード（非対話実行）や別フロントエンドを追加する場合でも、`core/` の API をそのまま呼び出せます。

---

## 2. モジュールマップ

```text
src/
├── main.rs            # CLI 引数パース (clap)、color-eyre 初期化、ratatui::run() 起動
├── theme.rs           # Penpot Tokyo Night カラートークン・Block/Style ヘルパー
├── app.rs             # App 状態 (Model)、FocusPane、PopupState、各操作の Update ロジック
├── event.rs           # crossterm キーイベント処理、バックグラウンド進捗のポーリング
├── core/
│   ├── mod.rs         # CoreError (thiserror)、format_bytes()
│   ├── encoding.rs    # 文字コード型定義、64KB サンプリング判定、ストリーミング Decoder/Encoder
│   ├── scanner.rs     # 拡張子フィルタ、ディレクトリ一覧取得、walkdir 再帰収集
│   ├── preview.rs     # 先頭 100 行プレビュー生成、先頭 N 行のみのヘッダ不一致検査
│   └── merger.rs      # ストリーミング結合本体、CountingReader、一時ファイル経由リネーム
└── ui/
    ├── mod.rs         # Header / 4ペイン / Footer / Popup の全体レイアウト組み立て
    ├── header.rs      # 上部ステータスバー（現在パス、不一致数、キュー合計サイズ）
    ├── browser.rs     # ペイン 1: File Browser
    ├── queue.rs       # ペイン 2: Merge Queue
    ├── settings.rs    # ペイン 3: Settings（インライン編集含む）
    ├── preview.rs     # ペイン 4: Preview（警告バナー＋行番号付き先頭表示）
    ├── footer.rs      # フォーカス中のペインに応じた動的キーヒント
    └── popup.rs       # 上書き確認・Gauge プログレス・完了・エラー・ヘルプモーダル
```

---

## 3. 主要な設計判断

### 3.1 `tokio` ではなく `std::thread` + `mpsc` を選んだ理由
`concatr` はローカルファイル I/O のみを扱い、ネットワーク通信や多数の並行コネクションを必要としません。
- バックグラウンド結合に `std::thread::spawn` + `std::sync::mpsc`、キャンセル通知に `Arc<AtomicBool>` を使うことで、非同期ランタイムの依存を省き、**ビルド時間とバイナリサイズを小さく保ちながら** UI を一切ブロックしない進捗表示とキャンセルを実現しています。
- UI 側は `crossterm::event::poll(50ms)` のタイミングで `mpsc::Receiver::try_recv()` をドレインするため、プログレスバーも滑らかに更新されます。

### 3.2 大容量ファイル対応のストリーミング設計
数百 MB〜数 GB 級の CSV でも省メモリかつ高速に動作させるため、以下の仕組みを採用しています。

1. **軽量プレビューと判定**:
   - 文字コード判定は先頭 64 KB のみ読込（`detect_encoding`）。
   - プレビュー生成は最大 100 行に達した時点で即座に読込を打ち切り、ヘッダ不一致チェックも各ファイルの先頭 `header_rows` 行だけを読み取ります。
2. **行バッファの再利用とストリーミング変換**:
   - `merger.rs` では `encoding_rs_io::DecodeReaderBytes`（64 KB `BufReader`）と 64 KB `BufWriter` を組み合わせ、`line_buf: String` を `clear()` で再利用しながら 1 行ずつ変換・書き出しを行います。
   - UTF-8 出力時は `encode_str` が `Cow::Borrowed` を返すため、余計なメモリコピーが発生しません。
3. **正確なバイト進捗計測 (`CountingReader`)**:
   - `File` を `Rc<Cell<u64>>` を持つ薄い `CountingReader` でラップしてから `DecodeReaderBytes` に渡すことで、デコード前の実ファイルバイト数を正確にカウントし、`total_bytes` に対する正確な進捗率（`%`）を算出しています。進捗イベント送信は 50ms 間隔に間引き、チャネル飽和を防ぎます。

### 3.3 アトミック置換による出力安全性
結合結果は直接出力ファイルへ上書きせず、まず出力先と同じディレクトリに `.concatr_tmp_<pid>_<nanos>` を作成して書き込みます。
- 同じディレクトリ内に一時ファイルを作ることで、同一ファイルシステム上での `fs::rename`（アトミック置換）を保証しています。
- エラー発生時やユーザーによるキャンセル時は一時ファイルを削除するため、既存の出力ファイルが中途半端な状態で壊れることはありません。

### 3.4 端末状態の安全な復元
`main.rs` では `color_eyre::install()` を先に呼び出したうえで、`ratatui::run(|terminal| ...)` を使用しています。これにより、正常終了時はもちろん、万一パニックが発生した場合でも端末の Raw Mode・Alternate Screen が自動的に復元された後にエラーレポートが表示されます。

---

## 4. 開発・検証コマンド

```bash
# 全単体テスト実行（core/ の文字コード・スキャナ・プレビュー・結合テスト）
cargo test

# フォーマット確認 / 自動整形
cargo fmt --check
cargo fmt

# 静的解析（警告をエラーとして扱う）
cargo clippy --all-targets --all-features -- -D warnings

# 最適化リリースビルド（LTO / strip 有効）
cargo build --release
```
