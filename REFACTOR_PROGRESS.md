# Musubu リファクタリング検証記録

ブランチは `codex_improve_runtime_and_ffi`、比較元は `8f31cbf`。期限なし。プロジェクトの製品境界はRustのコンパイラ・VMとC ABI。入力のREFACTOR_GOAL.mdは依頼者のファイル。

| ID | 優先 | 依存 | 状態 | 変更と根拠 |
|---|---|---|---|---|
| BASE | 高 | なし | COMPLETED | 作業前のworkspaceビルド、679テスト、Clippyとfmt成功。最初のキャッシュ展開失敗はオフラインで復旧。 |
| NUM | 高 | BASE | COMPLETED | 7c112f3。primitive/lib.rs の整数・浮動小数点実装を numeric/{integer,float}.rs にまとめ、従来の公開型を再公開。クレートテスト15件成功。 |
| FFI | 高 | BASE | COMPLETED | d1291ea。musubu/lib.rs のエンジン操作とコンパイルを engine_ffi/{lifecycle,compilation}.rs に分け、ルートの公開パスを維持。496テスト・C++呼び出し成功。 |
| TYPE | 高 | NUM | COMPLETED | 64ab606。型検査の演算子規則とオペランド別規則を type_check/src/operators に配置。workspace型検査・496テスト成功。 |
| VM | 高 | NUM | COMPLETED | 83bbe0f。数値演算、比較、ベクトル・行列演算を vm/src/arithmetic に置き、整数の検査付き演算を共有。全679テスト成功。 |
| DEPS | 高 | BASE | COMPLETED | f316af6。全20クレートの使用箇所とmanifestを照合し、8クレートの未使用の直接依存14件を削除。全ターゲットのcargo check成功。 |
| CALLS | 高 | FFI | COMPLETED | 2b54630。composite_ffi/calls.rs に関数検索、トークン、呼び出しを分離。ハンドルの生成・参照と関数呼び出しの変更範囲を分けた。 |
| DIAG | 高 | BASE | COMPLETED | 6c48066。driver/engineが既存の基盤クレートspan/src/source.rsのUTF-8境界、行・列とタブ幅を利用。強調幅の計算時の一時文字列を削減。表示は各呼び出し元が担当。13件の診断テストを含む全体テスト成功。 |
| ABI | 高 | CALLS | COMPLETED | 基準版と2b54630のrelease DLLのエクスポート29件がdumpbinで一致。公開ヘッダの差分なし。最終版をMSVC x64のdebug/releaseから実行し両方成功。 |
| PERF | 通常 | CALLS | COMPLETED | 同一のホスト、releaseプロファイルと操作で変更前後を比較。各操作2000回、各版3反復の中央値を下表に記載。最終版でも全9操作の割り当て数が一致。 |
| WEB | 通常 | BASE | NOT_APPLICABLE | 比較元・最終版の追跡JS/TSはいずれも0ファイル・0行。ブラウザUI、JS製品ローダー、配布Wasm、移行対象の業務ロジックは存在しない。 |
| WASM | 通常 | DIAG | COMPLETED | インストール済みnightly 1.90.0で cargo +nightly build --workspace --target wasm32-unknown-unknown --offline --locked 成功。debug成果物4394592バイト。Node.jsでロード・初期化・コンパイル・6×7の符号付き戻り値42・診断取得・解放を確認。製品へのJS追加なし。 |
| ARCH | 高 | NUM, FFI, TYPE, VM, DEPS, DIAG | COMPLETED | 下記の全体構造照合を実施。 |
| VERIFY | 高 | ARCH, ABI, PERF, WASM | COMPLETED | 最終版のdebug/releaseビルド・テスト・Clippy・fmt・ネイティブFFI・Wasmが成功。CI指定のcargo-deny 0.19.0 --offline --locked check licenses は licenses ok。 |

## 全体構造と完了条件の照合

- 第11節の構造・責務・依存の6項目。全20クレートをCargo metadata、srcのモジュール宣言・利用先と対応づけた。lexer/parser/astは字句・構文、spanは位置、scope/name_space/resolve/type_check/infer/desugarは意味解析、hir/ir/ir_compilerは中間表現と命令生成、primitive/builtinは基本型と組み込み、cache/vm/engineは実行状態、driverはコンパイル手順、musubuはC ABIを担当する。既に機能で分離されたparser/packrat、resolver、IR検証、FFIテストは既存配置を維持。共有位置計算は上位層に依存しない。Cargoがworkspace全体の依存解決とコンパイルに成功。既存の循環の解消を要した箇所はない。
- 第11節のJS/TS移行とRust/Wasmの6項目。全アプリケーションロジックは既にRust。JS/TS実装、フロントエンド依存、移行元バイナリはない。Wasmは製品構成を変更せず既存のC ABIで動作確認した。固定Rust 1.88のインストール済みターゲットはWindowsのみ。ブラウザ固有処理やロード時間の比較は対象外。
- 第11節の検証・互換性・資源効率。既存テストの件数および期待値を維持。workspaceのdebug/release各679件と、別実行のFFI測定1件成功。compileエラーのUTF-8、EOF、複数行、CRLF、タブ、逆順範囲はdriverの既存テストで全文比較。FFIの失敗時の出力、トークン・ID、行列の列優先往復はRustとC++の既存テストを使用。ディレクトリ再配置に伴う参照は全ターゲットのClippyで検査した。外部パッケージのバージョン、取得元、チェックサムはCargo.lockで基準版と一致。新しいunsafe操作を要する実装や製品依存の追加はない。
- 第11節の文書・証拠・残存事項。公開Cヘッダー、READMEの使用例、CIのビルド対象に変更なし。追跡Rustソースは115→125ファイル、22952→22995行。既存の空の組み込み・推論処理、旧run_script、Value::to_typeの未対応分岐は開始時からの実装であり、機能追加は今回の範囲外。性能の時間値はホスト負荷に左右される。Linux上のCI結果は取得していない。
- 検証コマンドは cargo build/test --workspace --locked --offline（releaseも実行）、cargo +stable test --workspace --locked --offline、cargo clippy --workspace --all-targets --locked --offline -- -D warnings、cargo fmt --all -- --check。WindowsのC++は cl /std:c++17 /EHsc /W4 /WX で tests/ffi_smoke.cpp を対応するDLLにリンクし実行。Git差分に空白エラーなし。ストレージ確保のため検証後にtargetを削除する。

## 性能比較

| 操作 | 変更前 ns/call | 変更後 ns/call | allocations/call 前後共通 |
|---|---:|---:|---:|
| empty/name | 701 | 717 | 4 |
| empty/id | 384 | 544 | 3 |
| scalar/name | 1438 | 1760 | 6 |
| scalar/id | 1065 | 991 | 5 |
| matrix/name | 7351 | 8150 | 45 |
| matrix/id | 7075 | 6737 | 44 |
| nested/name | 13167 | 10675 | 110 |
| nested/id | 13490 | 12160 | 109 |
| matrix/copy | 794 | 669 | 1 |

計測は cargo test -p musubu --release --locked --offline ffi_performance -- --ignored --nocapture --test-threads=1。時間は全9項目で前後の観測範囲が重なり、割り当ては各回で一致。ピークメモリや一般のプログラムの実行時間は測定対象外。workspaceのビルド・テストは --workspace --locked --offline、型検査とClippyは --all-targets も指定。今回の検証後にcargo cleanで2349ファイル、645.5 MiBを削除し、targetの不在を確認。

最終照合は第11節の22条件を対象とした。上表の全作業を完了し、移行対象のないWEBのみ適用対象外。実装差分は34ファイル、7コミット。検証後にcargo cleanで4679ファイル（1.4 GiB）を削除し、targetの不在を確認。進捗分類はPROGRESS、停滞0回、実行中コマンドと残作業なし。
