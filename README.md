# Hyperliquid Terminal 2.10.29

Hyperliquid 多圖牆桌面終端（Rust egui + wgpu，單一 exe，Windows 11 x64）。
雙擊 `HyperliquidTerminal.exe` 就開，唔使安裝 runtime。未簽名，SmartScreen 彈提示時撳「其他資訊 → 仍要執行」。

## 今版更新（2.10.29）

- **Footprint 格子嚴格對齊**（修 Yip pin 圖「重疊了？／不對應的格子？」）：每格 rect 只由（蠟燭欄，絕對價格桶 idx）經 `model::FpGrid` 反推，格間固定 2px/1px gap，格唔疊格；蠟燭影線/實體脊改畫喺格底層，唔再穿 delta 文字；POC 框貼格內、hover 欄框貼欄內、文字量字 auto-fit 縮字唔截斷唔溢出。空桶留空唔移位，價格範圍變唔令格跳行（桶 idx 絕對對齊，`idx` 永遠代表 `[idx×桶寬, (idx+1)×桶寬)`）。
- **格子對應讀數**：右側價軸標籤＝桶下界、置中對行、刻度線對行界；欄底 Volume/Delta/CVD 同欄中心對齊（等寬字 auto-fit）；hover 邊欄邊行出讀數卡：蠟燭時間＋桶價範圍＋Δ＋量＋POC，空桶明示無成交。新增單測驗格 rect 唔重疊、桶 idx 對價、欄中心對齊、hover 反推。
- **紫色大單聚集塊**：單格成交總名義值（買＋賣）≥ 可見窗中位數 8 倍嘅格改紫色塊＋標金額（如 11M），同紅綠 delta 格分開；圖例喺 Footprint 標題行＋控制行（「紫=大單聚集 ≥8×中位（未校準）」）。門檻係自適應未校準啟發式，只標大額成交聚集，唔做 spoof/iceberg 判定。Heatmap 大額成交氣泡加紫邊、DOM 大檔（≥中位 3 倍）加紫色刻度。
- **cryexc 視覺語言自寫**（唔抄 code/資產，見 NOTICE）：Footprint/Heatmap 暗模式深黑面板底、等寬數字、紅綠格 log 亮度分級、POC 框＋VAH/VAL 邊刻度（70% 成交量價值區，由格數據計）、imbalance 格邊標記（買/賣 ≥3 倍）。Heatmap 黑底窄帶：色塊 alpha 硬上限（≤128）＋log 亮度、欄切片精確唔過繪、氣泡半透明填＋來源色邊、當前價虛線＋標籤 pill、右側量 profile，唔再糊成實心牆遮價線。DOM 深度條收窄喺價欄同量欄之間，唔疊數字。
- Single/Wall/List 行為不變；多源混合、紅綠透明度、Dock 滾輪、光效清幀照 2.10.28。

## 功能

- **Wall 多圖牆**：Top24 排名（24h 交易量，固定 24 格，唔顯示格數掣），折線 + 紅綠量柱；主百分比係窗口升跌（標籤點數×TF），24h% 次要，格底開始／中間／now 三個時間對位。hover 邊格頂部抬頭刷新嗰隻幣，十字虛線＋時間價 pill 同步去其他圖表。Wall 滾輪折點上 −10 下 +10（60–180），`+`/`-` 鍵同一步長。
- **List 列表**：頂部左上角多圖牆返回掣；全市場約 393 幣，1/2/3/4 filter（HL/Crypto/xyz/自選），搜尋、每欄升降序、星號自選、迷你線 + 窗口%。
- **Single 單圖**：純蠟燭（2.10.28 還原 2.10.26）；頂部價/24h%/高低/量/窗口%/資金費率/未平倉；滾輪縮放蠟燭 60–180，根數切幣切 TF 保留；Wall 入 Single 蠟燭支數跟 Wall 折點、Single 返 Wall 折點跟蠟燭支數，雙向同一數值；右鍵選單、自選星號，hover pill 時間同步其他圖表；頂部左上角多圖牆圖標＋字掣返 Wall（List 同樣位置，全站返回掣同一圖標同按鈕面）。
- **數據 Data**：Footprint（欄=蠟燭、行=絕對價格桶嚴格 grid 對齊、格=主動買−賣 delta 名義值、紫色大單聚集塊標金額、POC 框/VAH/VAL 刻度、hover 讀數卡對應時間+桶價、底 Volume/Delta/CVD 對欄中心）＋右上 DOM ladder（深度條唔疊數字、spread、bid imbalance）＋右下 Live Heatmap（黑底窄帶、alpha 上限唔糊牆、100ms/列採樣、半透明成交氣泡紫邊大單）；多源 BN/OKX/LIT/HYPE 自選混合，紅綠透明度拉桿。冇成交數據嘅舊欄留空唔扮，live 累積填滿。
- **通用頂部**：一功能一掣（市場/TF/折點），掣面即當前值，撳出 list 選、hover 滾輪轉動；所有滾輪有盡頭（Tab、T、幣名掣全排名 loop 例外）。跑馬燈 Top48（capsule 量字反推闊度，價／24h% 永不重疊），hover 暫停、滾輪捲、撳入單圖。
- **鍵盤**：Tab 切頁循環（Wall／List／Single／數據／設定）、F5 入數據（F4 設定）、Ctrl+Esc 入設定、長按 Tab cheatsheet、T TF、L Wall↔List、方向鍵選格 Enter 入單圖、打字開搜尋、Esc 逐步退/長按入設定（Ctrl+Esc 亦可）、長按空格 Dock/Dashboard。底部一條底欄：左快捷鍵鍵帽、右狀態／時鐘同一行。
- **Dock**：動畫縮放切換，長按空格／長按短 toggle 切換，10 秒輪播所選市場 Top48、滾輪換幣；右上角 Market／TF／Points／Grid 1/4/8／輪播開始停止五掣常駐；成窗 660×515（整體 1.28:1）：頂部資訊一行含窗口%（折點×TF）、全闊圖表拉高填滿（ticker 上下空擋各 2.6px）、圖下五格 ticker 扁平橫排單行（-1／showing 永遠第二格、左到右發光填滿表示進度、冇底邊進度條／+1／+2／+3，幣名自動縮字唔截斷）、底部 mode 格（同 ticker 第一格同闊）+ 「長按空格」提示 + 右下時鐘；設定揀螢幕 1／2／3 加右上／右下位置，物理像素反推 clamp 入 work area，每次入 Dock 驗證落位；返 Dashboard 喺 Dock 嗰個螢幕最大化。
- **設定**：四種控件（拉桿／下拉選單／toggle／hold to confirm），設定格唔用滾輪調整（撳／拖／下拉，滾輪捲頁）、toggle 擺最右、冇底部返回／復原／確認掣；Tab/F1–F4/側欄直接切頁離開，唔彈窗。語言中英、亮（Morandi 瓷磚＋白輔助）/暗（香港霓虹）/跟系統、色相拉桿自訂色（選色全站主色）、文字大小自動 toggle、右下角時鐘（開關／時區下拉選單，大小跟文字大小），改動即時套用兼保存。
- **視窗**：app 風格自訂標題列（拖動移窗、雙擊最大化/還原、最小化/最大化/關閉掣跟 app 配色）。限制：最大化掣冇 Win11 snap layout 彈出、視窗角係直角、縮放用視窗邊緣拖曳。
- **數據**：SQLite 緩存（保留 30/90/180/無限，顯示用量），預載全市場 × 全部 TF、當前頁附近優先、增量攞最後幾支、weight 預算用到 99%（1188/分鐘）節流避 429、渲染優先後台靜默補；載入格排隊頭。狀態即時/舊數據分明。
- **按版本號更新**：側欄版本號檢查 GitHub Release（`Kailamgor/Hyperliquid-Terminal`），有新版撳下載、再撳重啟自我替換。Release 資產要附裸 `HyperliquidTerminal.exe` + Win11 zip。
- 啟動 log 喺 exe 旁邊 `hyperliquid-terminal.log`；無 log 多數係 SmartScreen/防毒攔截。

## 自己編譯

需要 rustup + MSVC Build Tools。雙擊 `build.bat`（CRLF + 純 ASCII），或 `cargo build --release`，產物喺 `target\release\`。
