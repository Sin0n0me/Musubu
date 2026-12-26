# Musubu ネイティブ版のリファクタリング

改訂版の開始点は cb34e6b。前回以降、テスト整理で通常テストは644件。ブランチ codex_improve_runtime_and_ffi、期限なし。

| ID | 優先 | 依存 | 状態 | 対象と検証 |
|---|---|---|---|---|
| N0 | 高 | なし | COMPLETED | 基準ビルドと9操作のFFI測定。release DLL 2153984バイト。直前の644テストと静的解析も利用。 |
| N1 | 高 | N0 | COMPLETED | 8f88e87。releaseで493+57件成功。parser/packrat の選択肢と型ノードの不要な確保を除く。構文と診断を検証。 |
| N2 | 高 | N0 | COMPLETED | b31ced8。release 493件成功。musubu の診断バッファ貸出を共通化。null、長さ、借用期間を検証。 |
| N3 | 高 | N0 | COMPLETED | 5533f04。493件成功、4×4の確保1→0。行列のバッファ変換を整理。列優先と失敗時の出力保持を検証。 |
| DRIVER | 高 | N0 | COMPLETED | 96780c8。release全644件成功。コンパイル失敗の伝播と成功時の置き換えを分離し、診断と既存プログラム保持を確認。 |
| N4 | 高 | N1–N3, DRIVER | COMPLETED | 操作別の測定、全体検証、成果物削除と改訂版20条件の照合。 |

### 改訂版の照合

- 第11節1～6。全20クレートについて cargo metadata --locked --offline --no-deps --format-version 1 と src の参照を照合した。57件の依存宣言の各識別子に参照があり、Cargoの依存解決に成功。旧記録の機能別配置を引き継ぎ、今回の変更はパーサ、ドライバ、FFIに限定した。Cargo.toml、Cargo.lock、CI、Cヘッダー、実行環境の構成は基準版と一致する。
- 7～10。parser/packrat の選択肢17か所を固定長の関数ポインタ配列に変更し、型解析では既存のRcを再利用。選択順と失敗時の巻き戻しを保持。driver は構築中のエンジンを関数内に閉じ、成功時だけ呼び出し元のプログラムを交換する。各段階の位置情報の扱いを維持した。engine_ffi/diagnostic.rs はコンパイル・実行時の診断取得を集約し、公開関数名、UTF-8のバイト長、空の場合のnull、借用期間を維持。composite_ffi/matrix_buffer.rs は列優先での検証と変換を一巡で行い、全成分の検査後に一括コピーする。既存のf32/f64テストを拡張し、16成分を超える5列4行でバッファ前後も照合。
- 14。cargo test -p musubu --release --offline --locked --quiet ffi_performance -- --ignored --nocapture --test-threads=1 で各2000回を測定。基準版cb34e6bと96780c8で、4×4コピーは1729→715 ns、割り当て1→0回。名前/IDの順で空関数1714/1230→2346/1603、スカラー3832/2547→2612/1843、行列18630/17238→17670/14625、入れ子26869/39987→22857/23478 ns。8操作の割り当て数は同一。単発計測であり速度差は参考値。release DLLは2153984→2152448バイト。ピークメモリと起動時間は専用の計測がなく未測定。
- 15～17。製品ソースとテストの差分は16ファイル、158行追加、184行削除。上記の4コミットに分割。使用方法の変更はない。既存の推論・組み込み処理等の未実装箇所は下記の履歴に記載。旧版のWasm検証は今回の対象外。今回はネイティブのみ。

- 11～13。Windows x64、Rust 1.88.0。cargo test --workspace --locked --offline --quiet と同コマンドの --release が各644件成功。cargo build --workspace --locked --offline は両プロファイルで成功。cargo check --workspace --all-targets --offline --locked、cargo clippy --workspace --all-targets --offline --locked -- -D warnings、cargo fmt --all -- --check、git diff cb34e6b HEAD --check 成功。開発中に配列の型推論とテストのimportを修正済み。PowerShellは署名制限により scripts/test-ffi.ps1 を読み込めず。MSVCで cl /std:c++17 /EHsc /W4 /WX により tests/ffi_smoke.cpp を直接コンパイル・リンクし、debug/release双方で FFI smoke checks passed。Linux CIはこのWindows環境では未実行。依存とライセンス設定は前回の検査から変更なし。
- 18～20。全20条件を実装、テスト、公開API、制約と照合。cargo clean で1742ファイル、487.0 MiBを削除し、target消去を確認。進捗分類 PROGRESS、停滞0回。実行中処理、残作業なし。

## 旧要件での記録（8f31cbf から c6c6852 まで）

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
