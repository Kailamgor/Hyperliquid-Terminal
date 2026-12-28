# Hyperliquid Terminal 2.10.42

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.42）

- **聰明錢追蹤（新 tab，F6）**：側欄「聰明錢 / Smart Money」新頁（Tab 循環 Wall→List→Single→數據→聰明錢→設定，底欄/cheatsheet 同步）。自己加公開 Hyperliquid 地址（0x+40 hex，可加標籤，入 DB 持久，最多 20 個，長按刪除）；公開免 key API 輪詢 `userFills`/`clearinghouseState`（約每 20 秒/地址，多地址錯開最少 3 秒一請求，跟全局 429 冷卻，冇追蹤地址就唔輪詢）。有新成交/開平倉/大額（≥$50k）出通知：app 內 toast（右下，撳入聰明錢頁）＋側欄未讀 badge＋通知紀錄，Windows toast best-effort（WinRT 經 PowerShell，冇新依賴，真機未驗）。首次載入歷史成交只做基準唔通知，避免洗版。頁面睇戶口價值/持倉（方向/入場/價值/PnL/槓桿/強平）同最近成交。誠實標示：地址用戶自填、身份未驗證、標籤只係備註、輪詢通知遲過鏈上、唔係投資建議；預設空清單，冇內置/捏造地址；唔使、亦唔好俾私鑰。
- **拆 `model.rs`**：5,874 行拆做 `src/model/`（market 排名/範圍、candles 蠟燭/預算、orderflow_parse BN/OKX/Lighter 解析、data_cards、dock_geometry、input_gesture 鍵盤手勢、anim_math 動畫曲線、smart_money），測試跟返各自模組；`model.rs` 只剩 facade re-export，舊路徑不變，行為不變。
- **拆 `frame.rs`**：1,997 行單一 `update` 拆做 `src/frame/`（prelude、input 鍵盤、shell 動畫/Dock、chrome 標題列/跑馬燈/表頭/底欄/中央分頁、sidebar 側欄）；`update` 只負責順序叫各塊，行為不變。
- **自我更新核對 digest**：GitHub 資產有 `sha256:` digest 就下載期間串流計 SHA-256（自寫，冇新依賴），對唔上刪檔唔替換；冇 digest 就唔自我替換，改為下載 zip（或裸 exe）到 exe 旁邊並開資料夾手動安裝。exe 未簽名擋唔到所有攻擊，但擋下載損壞/資產被換。
- **K 線表預留 venue**：`candles` 主鍵加 `venue`（venue, coin, interval, ts），舊資料自動遷移標 `hl`（交易內重建表，冪等）；新 `*_venue` DB 方法俾 BN/OKX/Lighter 等同名幣分開存，舊方法等同 venue=`hl`，行為不變。
- **GitHub Actions**：`.github/workflows/ci.yml` 每次 push/PR 喺 Ubuntu + Windows 跑 `cargo test --locked`。
- **WebSocket 隨機 mask**：每幀新鮮不可預測 mask（OS-seeded RandomState，冇換 tungstenite、冇新依賴），握手 key 同步隨機。

## 功能

- **Wall 多圖牆**：24 格一頁翻全市場排名（24h 交易量序，唔顯示格數掣；底欄上一頁／下一頁掣＋第X/Y頁·#範圍，`PgUp`/`PgDn` 翻頁，格上 #N 係全市場合併真名次唔重編），折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，價行 24h% 右邊同一行「量 $金額 · 佔比%」（佔全市場 Crypto+xyz 24h 總量，窄格收緊湊 tier），格底開始／中間／now 三個時間對位。右上角 24h 排行變化泡泡（領獎台三角＋24h＋位數 vs 約1分鐘前，懸浮／選定或變動後 15 分鐘先出，--無變／—未有基準）。鼠標懸浮純預覽：懸浮格表面升一級、十字虛線＋時間價 pill 同步去其他圖表，唔選定、抬頭幣唔跟懸浮轉，選定框停喺已選定格。**單擊格選定、雙擊入 K 線（Single）**，右鍵選單第 3 項開數據頁。1m 異動（|1m|≥0.30%）出 1m% 文字＋發光警告框。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：頂部左上角多圖牆返回掣；全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%；每行「24h順位」`#N` 係全市場合併 24h 量真名次（全市場顯示、排序/篩選/搜尋/自選唔重編號），旁邊「1m順位」欄顯示頭 48 同約 1 分鐘前比嘅排名變動（升綠跌紅、|變動|≥3 強調、--無變、—未有基準、#49 以下唔顯示）。**單擊行選定、雙擊入 K 線**，右鍵第 3 項開數據頁（picker 行同一規矩）。
- **Single 單圖**：純蠟燭；頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；Wall 入 Single 蠟燭支數跟 Wall 折點、Single 返 Wall 折點跟蠟燭支數，雙向同一數值；右鍵選單、自選星號，hover pill 時間同步其他圖表；頂部左上角多圖牆圖標＋字掣返 Wall（List 同樣位置，全站返回掣同一圖標同按鈕面）。
- **聰明錢 Smart Money（F6）**：追蹤自填公開地址（標籤可選，DB 持久，長按刪除），戶口/持倉/最近成交一頁睇晒；新成交/開平/大額出 toast＋未讀 badge＋Windows toast（best-effort）；身份未驗證、輪詢延遲、唔係投資建議，預設空清單。
- **數據 Data**：Footprint（欄=蠟燭、行=絕對價格桶嚴格 grid 對齊、格=主動買−賣 delta 名義值、紫色大單聚集塊標金額、POC 框/VAH/VAL 刻度、hover 讀數卡對應時間+桶價、底 Volume/Delta/CVD 對欄中心）＋右下 DOM ladder（深度條唔疊數字、spread、bid imbalance）＋右上 Live Heatmap（黑底窄帶、alpha 上限唔糊牆、100ms/列採樣、半透明成交氣泡紫邊大單）；多源 BN/OKX/LIT/HYPE 自選混合，紅綠透明度拉桿。冇成交數據嘅舊欄留空唔扮，live 累積填滿。**卡片懸浮**：三件套全高；底部六格 strip（爆倉 BN forceOrder 真源／CVD／OI session 採樣／成交大單／篩選異動／資金費），鼠標懸浮邊格嗰張卡喺 strip 上方浮出，卡頭 ‹ › 調序入 DB 保存。
- **通用頂部**：一功能一掣（市場/TF/折點），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48（capsule 量字反推闊度，價／24h% 永不重疊），hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環（Wall／List／Single／數據／聰明錢／設定）、F5 入數據、F6 入聰明錢（F4 設定）、Ctrl+Esc 入設定、長按 Tab cheatsheet、T TF、L Wall↔List、方向鍵選格（跨頁跟住）PgUp/PgDn 翻頁 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定（Ctrl+Esc 亦可）、長按空格 Dock/Dashboard。底部一條底欄：左快捷鍵鍵帽、右狀態／時鐘同一行。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 Market／TF／Points／Grid 1/4/8／輪播開始停止五掣常駐；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊圖表拉高填滿（ticker 上下空擋各 2.6px）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 mode 格（同 ticker 第一格同闊）+ 「長按空格」提示 + 右下時鐘；設定揀螢幕 1／2／3 加右上／右下位置，物理像素反推 clamp 入 work area，每次入 Dock 驗證落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、冇底部返回／復原／確認掣；Tab/F1–F4/側欄直接切頁離開，唔彈窗。語言中英、亮（Morandi 瓷磚＋白輔助）/暗（香港霓虹）/跟系統、色相拉桿自訂色（選色全站主色）、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時套用兼保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：WS trunk 即時推送渲染、後續存 DB；SQLite 緩存（candles 以 venue+coin+interval+ts 為主鍵，舊資料標 hl；保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`）。資產有 sha256 digest 先會自我替換（下載時核對，對唔上唔裝）；冇 digest 下載到 exe 旁邊開資料夾手動裝。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
