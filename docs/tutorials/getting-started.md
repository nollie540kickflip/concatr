# はじめての CSV 結合（チュートリアル）

このチュートリアルでは、サンプルの CSV ファイルを 3 つ作成し、`concatr` を使って **ヘッダ行の重複を除去しながら 1 つのファイルに結合する** までの一連の流れを体験します。

所要時間: 約 5 分

---

## 1. サンプルデータを準備する

ターミナルで作業用ディレクトリと 3 つの CSV ファイルを作成します。

```bash
mkdir -p /tmp/concatr-demo

cat <<'EOF' > /tmp/concatr-demo/2026_01.csv
id,name,amount
1,apple,120
2,banana,250
EOF

cat <<'EOF' > /tmp/concatr-demo/2026_02.csv
id,name,amount
3,orange,180
4,grape,320
EOF

cat <<'EOF' > /tmp/concatr-demo/2026_03.csv
id,name,amount
5,melon,500
EOF
```

## 2. `concatr` を起動する

作成したディレクトリを引数に指定して `concatr` を起動します。

```bash
cargo run -- /tmp/concatr-demo
```

起動すると、画面は次の 4 つのペインに分かれています。

1. **File Browser（左）**: 現在のディレクトリ内のフォルダと、拡張子フィルタ（初期値は `csv`）に一致するファイルが表示されます。
2. **Merge Queue（中央上）**: 結合対象として選んだファイルが結合順に表示されます。
3. **Settings（右上）**: フィルタ、ヘッダ行数、文字コード、改行コード、出力先パスを設定します。
4. **Preview（右下）**: 結合結果の先頭プレビューと、ヘッダ不一致の警告が表示されます。

## 3. 結合するファイルを選択する

起動直後は **1. File Browser** にフォーカスが当たっています（青い枠線が目印です）。

1. `j` / `k`（または `↓` / `↑`）で `2026_01.csv` にカーソルを合わせます。
2. `Space`（または `Enter`）を押すと `[✓]` が付き、**2. Merge Queue** に追加されます。
3. 同様に `2026_02.csv` と `2026_03.csv` も `Space` で追加します。

ファイルを追加した時点で、右下の **4. Preview (Head)** に結合イメージがリアルタイム表示されます。`2026_02.csv` と `2026_03.csv` の先頭ヘッダ行（`id,name,amount`）が自動でスキップされていることを確認してください。

## 4. 結合順序を変更してみる

1. `2` キー（または `Tab`）を押して **2. Merge Queue** にフォーカスを移します。
2. `2026_03.csv` にカーソルを合わせ、`K`（大文字 K、または `Shift+↑`）を押して上に移動します。
3. プレビューの行順が即座に入れ替わることを確認したら、`J`（大文字 J、または `Shift+↓`）で元の順序に戻します。

## 5. 設定を確認して結合を実行する

1. `3` キーを押して **3. Settings** に移動します。
   - `Header Rows`: `1 row(s)`
   - `Input Enc`: `Auto (UTF-8)`
   - `Output Enc`: `Same (UTF-8)`
   - `Newline`: `LF (\n)`
   - `Output Path`: `/tmp/concatr-demo/merged.csv`
2. 問題なければ **`m`** キー（または `Ctrl+Enter`）を押します。
3. 結合が完了すると `✓ Merge Completed` モーダルが表示され、結合したファイル数・行数・サイズが表示されます。
4. `Enter`（または `Esc`）でモーダルを閉じ、`q` でアプリを終了します。

## 6. 出力結果を確認する

ターミナルで出力ファイルの中身を確認します。

```bash
cat /tmp/concatr-demo/merged.csv
```

期待される出力:

```csv
id,name,amount
1,apple,120
2,banana,250
3,orange,180
4,grape,320
5,melon,500
```

ヘッダが 1 行だけ残り、すべてのデータが順番どおりに結合されました。

---

## 次のステップ

- Shift_JIS から UTF-8 への変換や、サブディレクトリの再帰追加などの実践的な使い方は **[目的別ワークフロー集](../how-to/common-workflows.md)** をご覧ください。
- 全キーバインドと設定の詳細は **[CLI・キーバインド・仕様リファレンス](../reference/cli-and-keybindings.md)** を参照してください。
