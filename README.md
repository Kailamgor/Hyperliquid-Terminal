# Hyperliquid Terminal 2.10.49

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.49）

- **修「重開會失去回應」**（2.10.48 push/release 後用戶回報）：VM 用暖 DB（細 DB 同 1.71M 行/194MB 大 DB、離線同 live）連續重開重現唔到卡死（frame 約 1.4–1.8ms），所以唔扮搵到單一真兇；但查證到一組重開路徑真缺陷，全部修好：(1) **SQLite busy_timeout 從來冇 set（預設 0）**——prune 每次開機用全表 ROW_NUMBER window scan（大 DB 實測 1m scan 0.26 秒、全表 scan 1.84 秒，仲要一次過刪最多約 1.5M 行，寫鎖持足全程），期間 writer 寫蠟燭、layout/settings/markets/rank 保存全部靜默失敗；重開撞正寫鎖連 `Db::open` 嘅 DDL 都失敗，app 跌去 temp DB、writer 線程成個 session 死咗。修法：每條連線 set busy_timeout（UI 250ms 上限、背景 writer/prune 10 秒排隊唔丟寫入）、暖 DB 撞鎖 open 照成功（schema 已存在就唔當失敗）、prune 改逐 series index 探針＋5,000 行分批刪（批與批之間放鎖）、延遲 15 秒先行兼每日最多一次（`last_prune_ms` gate，多數重開完全唔 prune）；(2) **UI 線程唔再 inline 寫 DB**：layout 保存、markets snapshot、rank snapshot/trigger 全部搬去背景 writer 線程（同蠟燭 upsert 一條 trunk），poll 訊息每幀預算改時間制（>6ms 即讓幀，唔再等夠 4 條訊息）；(3) **降級出畫面**：renderer pending-marker——上次運行未出到第一幀就死/被殺（wgpu/driver 初始化卡死正係咁嘅樣），今次自動改用另一 renderer（wgpu↔glow）開，唔重複卡同一處；layout 還原加 NaN 守衛；(4) **分段 startup log＋watchdog**：log 每行帶 +elapsed ms，逐段記錄 layout/App::new/cache/rank history/first frame/first meta/backfill/prune/writer，watchdog 喺 20 秒冇第一幀或幀停滯 >10 秒時寫入 log——下次真機再卡，一睇 log 就知卡喺邊段。行為不變：數據、排隊 16 weight/秒、WS 訂閱照舊。
- **冷機啟動最快**（「一開始冷機啓動如何最快」＋「冷機啟動，失去回應最常見」）：分段 log 量度（VM、fresh DB、非 Win11 真機）顯示冷啟動最慢係網絡段——meta 落地約 0.7–1.4 秒、24 格歷史蠟燭 504 weight 兩波 RTT——本地段（DB 建立/設定/緩存）只係毫秒級，字體約 10–100ms，wgpu 初始化 0.15–0.69 秒。壓縮方法唔借爆發、唔破 16 weight/秒同預留 240/分鐘：(1) 第一 meta 請求同 WS trunk 連線喺開窗前已經 spawn，同 wgpu 初始化平行（同一請求、同一 weight，只係早啲開始）；(2) 可見格併發 12→24，一波 RTT 填滿第一頁（504 weight 不變，初始 token bucket 520 本來就夠，唔使等 refill）；(3) rank history（暖 DB 約 123k 行、UI 線程約 112ms）搬背景載入；(4) main 開嘅 DB 連線直接交俾 App 重用，唔再關閉觸發 WAL checkpoint 卡住開窗前 UI 線程（大 DB 實測約 130ms）；(5) 更新檢查延遲 15 秒、prune 延遲兼每日一次，冷啟動唔同第一頁爭資源。VM 實測冷啟動（fresh DB 到第一頁 24 格齊＋截圖就緒）：2.10.48 約 5.0–9.2 秒、2.10.49 約 3.2–3.4 秒；暖大 DB（194MB）第一幀約 238ms、緩存即出齊 24 格。硬下限：meta 一次 RTT＋歷史窗口 REST 504 weight 一波 RTT（WS 只推當前 bar，歷史俾唔到），呢段快慢由網絡決定，唔靠借 weight 壓縮。
- **Wall 格唔再顯示「載入緊…」**（「不想看見」）：未有蠟燭嘅格只出靜默骨架——抬頭照出真幣名/價（meta 或緩存），圖表區淡色格線空框，唔出文字、唔閃爍、唔用假數據；有緩存即出緩存圖，數據到即刻換上。**未驗證**：Win11 真機重開要用戶實測；如果再出現失去回應，請保留 exe 旁邊 `hyperliquid-terminal.log` 最後幾行俾我哋定位。

## 功能

- **Wall 多圖牆**：24 格一頁翻全市場排名（24h 交易量序，唔顯示格數掣；底欄上一頁／下一頁掣＋第X/Y頁·#範圍，`PgUp`/`PgDn` 翻頁，格上 #N 係全市場合併真名次唔重編），折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，價行 24h% 右邊同一行「量 $金額 · 佔比%」（佔全市場 Crypto+xyz 24h 總量，窄格收緊湊 tier），格底開始／中間／now 三個時間對位。右上角排行變化泡泡（領獎台三角＋窗口標籤＋位數 vs 24 小時前排名快照，全名次；未夠 24h 歷史標籤顯示真年齡，懸浮／選定或真變動後 15 分鐘先出，--無變／—基準建立中）。鼠標懸浮純預覽：懸浮格表面升一級、十字虛線＋時間價 pill 同步去其他圖表，唔選定、抬頭幣唔跟懸浮轉，選定框停喺已選定格。**單擊格選定、雙擊入 K 線（Single）**，右鍵選單第 3 項開數據頁。1m 異動（|1m|≥0.30%）出 1m% 文字＋發光警告框。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：頂部左上角多圖牆返回掣；全市場約 393 幣，抬頭市場選擇排（1 HL／2 Crypto／3 xyz／4 自選，連數量，撳／滾輪／1/2/3/4 鍵，選幣列表抬頭同一排），搜尋、每欄升降序、星號自選、迷你線 + 窗口%；每行「24h順位」`#N` 係全市場合併 24h 量真名次（全市場顯示、排序/篩選/搜尋/自選唔重編號），旁邊「1m順位」欄顯示頭 48 同約 1 分鐘前比嘅排名變動（升綠跌紅、|變動|≥3 強調、--無變、—未有基準、#49 以下唔顯示）。**單擊行選定、雙擊入 K 線**，右鍵第 3 項開數據頁（picker 行同一規矩）。
- **Single 單圖**：純蠟燭；頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；Wall 入 Single 蠟燭支數跟 Wall 折點、Single 返 Wall 折點跟蠟燭支數，雙向同一數值；右鍵選單、自選星號，hover pill 時間同步其他圖表；頂部左上角多圖牆圖標＋字掣返 Wall（List 同樣位置，全站返回掣同一圖標同按鈕面）。
- **聰明錢 Smart Money（F6）**：追蹤自填公開地址（標籤可選，DB 持久，長按刪除），戶口/持倉/最近成交一頁睇晒；新成交/開平/大額出 toast＋未讀 badge＋Windows toast（best-effort）；身份未驗證、輪詢延遲、唔係投資建議，預設空清單＋智能推薦面板（2026-12-28 官方榜快照，撳先加）。
- **數據 Data**：Footprint（欄=蠟燭、行=絕對價格桶嚴格 grid 對齊、格=主動買−賣 delta 名義值、紫色大單聚集塊標金額、POC 框/VAH/VAL 刻度、hover 讀數卡對應時間+桶價、底 Volume/Delta/CVD 對欄中心）＋右下 DOM ladder（深度條唔疊數字、spread、bid imbalance）＋右上 Live Heatmap（黑底窄帶、alpha 上限唔糊牆、100ms/列採樣、半透明成交氣泡紫邊大單）；多源 BN/OKX/LIT/HYPE 自選混合，紅綠透明度拉桿。冇成交數據嘅舊欄留空唔扮，live 累積填滿。**卡片懸浮**：三件套全高；底部六格 strip（爆倉 BN forceOrder 真源／CVD／OI session 採樣／成交大單／篩選異動／資金費），鼠標懸浮邊格嗰張卡喺 strip 上方浮出，卡頭 ‹ › 調序入 DB 保存。
- **通用頂部**：一功能一掣（市場/TF/折點），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48（capsule 量字反推闊度，價／24h% 永不重疊），hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環（Wall／List／Single／數據／聰明錢／設定）、F5 入數據、F6 入聰明錢（F4 設定）、Ctrl+Esc 入設定、長按 Tab cheatsheet、T TF、L Wall↔List、方向鍵選格（跨頁跟住）PgUp/PgDn 翻頁 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定（Ctrl+Esc 亦可）、長按空格 Dock/Dashboard。底部一條底欄：左快捷鍵鍵帽、右狀態／時鐘同一行。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 Market／TF／Points／Grid 1/4/8／輪播開始停止五掣常駐；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊圖表拉高填滿（ticker 上下空擋各 2.6px）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 mode 格（同 ticker 第一格同闊）+ 「長按空格」提示 + 右下時鐘；設定揀螢幕 1／2／3 加右上／右下位置，物理像素反推 clamp 入 work area，每次入 Dock 驗證落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、冇底部返回／復原／確認掣；Tab/F1–F4/側欄直接切頁離開，唔彈窗。語言中英、亮（Morandi 瓷磚＋白輔助）/暗（香港霓虹）/跟系統、色相拉桿自訂色（選色全站主色）、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時套用兼保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：WS trunk 即時推送渲染（allMids＋可見 24 格 activeAssetCtx＋candle 跟翻頁/TF，REST 只補歷史窗口同 10 分鐘修復）、後續存 DB（1m 同 5m 起先存）；SQLite 緩存（candles 以 venue+coin+interval+ts 為主鍵，舊資料標 hl；保留 30/90/180/無限，顯示用量），背景收集分層（合併 24h 量排名）：頭48 未畫面都收 1m（180 支、30 分鐘一輪增量、入 DB 留最新 24 小時）、頭100 收 5m、自選跟頭48 同級，#101 之後背景唔收、睇到（翻頁/列表可見行/焦點/Dock）先觸發補且唔入背景隊，升入排名自動加入、跌出停增量保留已存數據；其他 TF 睇到先攞先存，3m 只放記憶體，增量攞最後幾支、所有 REST 排隊鎖 16 weight/秒（960/分鐘）預留 240/分鐘俾同機 HL 網頁/app，優先次序畫面絕對優先（畫面排隊時背景唔派工、背景只用 336 reserve 以上盈餘，reserve+透支=一整頁 burst）→背景 1m 頭48→背景 5m 頭100→其他背景；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`）。資產有 sha256 digest 先會自我替換（下載時核對，對唔上唔裝）；冇 digest 下載到 exe 旁邊開資料夾手動裝。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
